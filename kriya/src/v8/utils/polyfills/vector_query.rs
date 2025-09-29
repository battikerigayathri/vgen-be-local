use once_cell::sync::Lazy;
use rusty_v8 as v8;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

// Global static storage for pending requests
static PENDING_REQUESTS: Lazy<Arc<Mutex<HashMap<String, oneshot::Sender<serde_json::Value>>>>> =
    Lazy::new(|| Arc::new(Mutex::new(HashMap::new())));

static RESPONSE_LISTENER_STARTED: Lazy<Arc<Mutex<bool>>> =
    Lazy::new(|| Arc::new(Mutex::new(false)));

pub fn setup_vector_query(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    println!("🔧 Setting up vector query polyfill...");
    tracing::debug!("Starting response listener");

    // Start the response listener synchronously to ensure it's ready
    let pending_requests_clone = PENDING_REQUESTS.clone();
    let listener_started = RESPONSE_LISTENER_STARTED.clone();

    // Check if listener is already started
    {
        let mut started = listener_started.lock().unwrap();
        if !*started {
            *started = true;

            // Start the response listener in a separate thread with its own runtime
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                rt.block_on(async move {
                    use redis_pubsub::{PubSubClient, RedisPubSubClient};
                    println!("📡 Starting Redis response listener...");
                    tracing::debug!("Starting response listener");

                    // Create Redis client for listening to responses
                    match RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client for response listener created successfully");
                            match client
                                .subscribe("kriya:tool:smriti:vector:query:response")
                                .await
                            {
                                Ok(mut receiver) => {
                                    println!("✅ Successfully subscribed to response channel");
                                    tracing::info!("Started listening for vector query responses");

                                    while let Some(message) = receiver.recv().await {
                                        if let Some(correlation_id) = message
                                            .payload
                                            .get("correlation_id")
                                            .and_then(|v| v.as_str())
                                        {
                                            tracing::info!(
                                                "Received response for correlation_id: {}",
                                                correlation_id
                                            );

                                            // Find and send to the waiting request
                                            let mut pending = pending_requests_clone.lock().unwrap();
                                            if let Some(sender) = pending.remove(correlation_id) {
                                                println!(
                                                    "🔄 Found pending request for correlation_id: {}",
                                                    correlation_id
                                                );

                                                // Extract the actual payload from the response
                                                let response_payload =
                                                    if let Some(payload) = message.payload.get("payload") {
                                                        payload.clone()
                                                    } else {
                                                        message.payload.clone()
                                                    };

                                                if let Err(_) = sender.send(response_payload) {
                                                    println!(
                                                        "❌ Failed to send response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                    tracing::warn!(
                                                        "Failed to send response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                } else {
                                                    println!(
                                                        "✅ Successfully delivered response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                    tracing::info!(
                                                        "Successfully delivered response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                }
                                            } else {
                                                println!(
                                                    "⚠️  No pending request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                                tracing::warn!(
                                                    "No pending request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    println!("❌ Failed to subscribe to response channel: {}", e);
                                    tracing::error!("Failed to subscribe to response channel: {}", e);
                                }
                            }
                        }
                        Err(e) => {
                            println!(
                                "❌ Failed to create Redis client for response listener: {}",
                                e
                            );
                            tracing::error!("Failed to create Redis client for response listener: {}", e)
                        }
                    }
                });
            });

            // Give the response listener time to start
            std::thread::sleep(std::time::Duration::from_millis(100));
        } else {
            println!("📡 Response listener already started, skipping...");
        }
    }

    // Create the queryVector function
    let query_vector_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            // Add console.log to see execution in tests
            let console_key = v8::String::new(scope, "console").unwrap();
            let console_obj = scope
                .get_current_context()
                .global(scope)
                .get(scope, console_key.into())
                .unwrap();
            if let Ok(console_obj) = v8::Local::<v8::Object>::try_from(console_obj) {
                let log_key = v8::String::new(scope, "log").unwrap();
                if let Ok(log_fn) = v8::Local::<v8::Function>::try_from(
                    console_obj.get(scope, log_key.into()).unwrap(),
                ) {
                    let message = v8::String::new(
                        scope,
                        "🚀 Vector query polyfill called - starting execution",
                    )
                    .unwrap();
                    let _ = log_fn.call(scope, console_obj.into(), &[message.into()]);
                }
            }

            // Parameter validation
            if args.length() < 2 {
                let error_msg = v8::String::new(
                    scope,
                    "queryVector requires 2 arguments: query and options with collectionName",
                )
                .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

            let query_arg = args.get(0);
            let query = if query_arg.is_string() {
                query_arg.to_rust_string_lossy(scope)
            } else {
                "".to_string() // Allow empty query if vector is provided
            };

            // Parse options (required second parameter)
            let options_arg = args.get(1);
            let options = if options_arg.is_object() {
                // Convert V8 object to JSON
                let json_str = v8::json::stringify(scope, options_arg).unwrap();
                let json_rust_str = json_str.to_rust_string_lossy(scope);
                match serde_json::from_str::<serde_json::Value>(&json_rust_str) {
                    Ok(parsed) => parsed,
                    Err(_) => {
                        let error_msg = v8::String::new(scope, "Invalid options object").unwrap();
                        let error = v8::Exception::type_error(scope, error_msg);
                        scope.throw_exception(error);
                        return;
                    }
                }
            } else {
                let error_msg = v8::String::new(
                    scope,
                    "Second argument 'options' must be an object with collectionName",
                )
                .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            };

            // Validate required collectionName
            let collection_name = if let Some(options_obj) = options.as_object() {
                if let Some(collection_value) = options_obj.get("collectionName") {
                    if let Some(collection_str) = collection_value.as_str() {
                        if collection_str.trim().is_empty() {
                            let error_msg =
                                v8::String::new(scope, "collectionName cannot be empty").unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                        collection_str.to_string()
                    } else {
                        let error_msg =
                            v8::String::new(scope, "collectionName must be a string").unwrap();
                        let error = v8::Exception::type_error(scope, error_msg);
                        scope.throw_exception(error);
                        return;
                    }
                } else {
                    let error_msg =
                        v8::String::new(scope, "options.collectionName is required").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
            } else {
                let error_msg = v8::String::new(scope, "options must be an object").unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            };

            // Extract and validate queryVector and topK
            let mut query_vector: Option<Vec<f32>> = None;
            let mut top_k = 10usize; // Default value

            if let Some(options_obj) = options.as_object() {
                // Check for queryVector field
                if let Some(vector_value) = options_obj.get("queryVector") {
                    if let Some(vector_array) = vector_value.as_array() {
                        let mut vec_floats = Vec::new();
                        for (i, element) in vector_array.iter().enumerate() {
                            if let Some(num) = element.as_f64() {
                                vec_floats.push(num as f32);
                            } else {
                                let error_msg = v8::String::new(
                                    scope,
                                    &format!("queryVector element at index {} must be a number", i),
                                )
                                .unwrap();
                                let error = v8::Exception::type_error(scope, error_msg);
                                scope.throw_exception(error);
                                return;
                            }
                        }
                        if vec_floats.is_empty() {
                            let error_msg =
                                v8::String::new(scope, "queryVector cannot be empty").unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                        query_vector = Some(vec_floats);
                    } else if !vector_value.is_null() {
                        let error_msg =
                            v8::String::new(scope, "queryVector must be an array of numbers")
                                .unwrap();
                        let error = v8::Exception::type_error(scope, error_msg);
                        scope.throw_exception(error);
                        return;
                    }
                }

                // Check for topK field
                if let Some(topk_value) = options_obj.get("topK") {
                    if let Some(topk_num) = topk_value.as_f64() {
                        if topk_num < 1.0 || topk_num > 1000.0 || topk_num.fract() != 0.0 {
                            let error_msg = v8::String::new(
                                scope,
                                "topK must be an integer between 1 and 1000",
                            )
                            .unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                        top_k = topk_num as usize;
                    } else if !topk_value.is_null() {
                        let error_msg = v8::String::new(scope, "topK must be a number").unwrap();
                        let error = v8::Exception::type_error(scope, error_msg);
                        scope.throw_exception(error);
                        return;
                    }
                }
            }

            // Require either query text or queryVector
            if query.trim().is_empty() && query_vector.is_none() {
                let error_msg =
                    v8::String::new(scope, "Either query text or queryVector must be provided")
                        .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

            // If query text is provided but no vector, we need to convert text to vector
            // For now, we'll require the vector to be provided
            let final_query_vector = if let Some(vec) = query_vector {
                vec
            } else {
                let error_msg = v8::String::new(
                    scope,
                    "queryVector is required. Text-to-vector conversion not yet implemented.",
                )
                .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            };

            // Generate unique correlation_id
            let correlation_id = uuid::Uuid::new_v4().to_string();

            // Create a Promise
            let promise_resolver = v8::PromiseResolver::new(scope).unwrap();
            let promise = promise_resolver.get_promise(scope);

            // Create oneshot channel for waiting for response
            let (response_sender, response_receiver) = oneshot::channel::<serde_json::Value>();

            // Store the sender for this correlation_id in global storage
            {
                let mut pending = PENDING_REQUESTS.lock().unwrap();
                pending.insert(correlation_id.clone(), response_sender);
            }

            // Create Smriti API-compliant request payload
            let smriti_payload = serde_json::json!({
                "collectionName": collection_name,
                "query_vector": final_query_vector,
                "top_k": top_k
            });

            let request_payload = serde_json::json!({
                "correlation_id": correlation_id,
                "query": query,
                "payload": smriti_payload,
                "timestamp": std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
            });

            // Use std::thread::spawn to handle Redis operations in separate thread
            println!(
                "📤 Publishing vector query request to Redis with correlation_id: {}",
                correlation_id
            );

            let correlation_id_clone = correlation_id.clone();
            let query_clone = query.clone();
            let collection_name_clone = collection_name.clone();

            // Use std::thread::spawn to create a blocking thread that can handle its own tokio runtime
            let result = std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                rt.block_on(async move {
                    use redis_pubsub::PubSubClient;

                    // Publish to Redis
                    match redis_pubsub::RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client created successfully");
                            let message = redis_pubsub::PubSubMessage::new(
                                "kriya:tool:smriti:vector:query:request".to_string(),
                                request_payload,
                            );

                            match client
                                .publish("kriya:tool:smriti:vector:query:request", &message)
                                .await
                            {
                                Ok(_) => {
                                    println!(
                                        "✅ Published vector query request with correlation_id: {}",
                                        correlation_id_clone
                                    );
                                }
                                Err(e) => {
                                    println!("❌ Failed to publish vector query request: {}", e);
                                    return Err(format!("Failed to publish request: {}", e));
                                }
                            }
                        }
                        Err(e) => {
                            println!("❌ Failed to create Redis client: {}", e);
                            return Err(format!("Failed to create Redis client: {}", e));
                        }
                    }

                    // Wait for response with timeout
                    println!("⏳ Waiting for Redis response...");
                    match tokio::time::timeout(
                        tokio::time::Duration::from_secs(30),
                        response_receiver,
                    )
                    .await
                    {
                        Ok(Ok(response_payload)) => {
                            println!(
                                "🎉 Received Redis response for correlation_id: {}",
                                correlation_id_clone
                            );
                            println!("📦 Response payload: {:?}", response_payload);
                            Ok(response_payload)
                        }
                        Ok(Err(_)) => {
                            println!("📪 Response channel closed");
                            Err("Response channel closed".to_string())
                        }
                        Err(_) => {
                            println!("⏰ Timeout waiting for response");
                            // Clean up pending request
                            let mut pending = PENDING_REQUESTS.lock().unwrap();
                            pending.remove(&correlation_id_clone);
                            Err("Timeout waiting for response".to_string())
                        }
                    }
                })
            })
            .join()
            .unwrap();

            // Resolve the promise with the result
            match result {
                Ok(response_payload) => {
                    println!("✅ Resolving promise with actual response payload");
                    let response_str =
                        v8::String::new(scope, &response_payload.to_string()).unwrap();
                    let response_obj = v8::json::parse(scope, response_str).unwrap();
                    promise_resolver.resolve(scope, response_obj);
                }
                Err(error_msg) => {
                    println!("❌ Resolving promise with error: {}", error_msg);
                    // Return error response
                    let error_response = serde_json::json!({
                        "error": error_msg,
                        "correlation_id": correlation_id,
                        "query": query_clone,
                        "collection_name": collection_name_clone,
                        "top_k": top_k
                    });
                    let error_str = v8::String::new(scope, &error_response.to_string()).unwrap();
                    let error_obj = v8::json::parse(scope, error_str).unwrap();
                    promise_resolver.resolve(scope, error_obj);
                }
            }

            retval.set(promise.into());
        },
    )
    .unwrap();

    // Add the function to global scope
    let query_vector_key = v8::String::new(scope, "queryVector").unwrap();
    global.set(scope, query_vector_key.into(), query_vector_fn.into());
}
