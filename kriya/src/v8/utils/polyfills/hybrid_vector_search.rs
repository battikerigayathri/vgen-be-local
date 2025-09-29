use once_cell::sync::Lazy;
use rusty_v8 as v8;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

// Global static storage for pending requests (shared with vector_query)
static PENDING_HYBRID_REQUESTS: Lazy<Arc<Mutex<HashMap<String, oneshot::Sender<serde_json::Value>>>>> =
    Lazy::new(|| Arc::new(Mutex::new(HashMap::new())));

static HYBRID_RESPONSE_LISTENER_STARTED: Lazy<Arc<Mutex<bool>>> =
    Lazy::new(|| Arc::new(Mutex::new(false)));

pub fn setup_hybrid_vector_search(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    println!("🔧 Setting up hybrid vector search polyfill...");
    tracing::debug!("Starting hybrid vector search response listener");

    // Start the response listener synchronously to ensure it's ready
    let pending_requests_clone = PENDING_HYBRID_REQUESTS.clone();
    let listener_started = HYBRID_RESPONSE_LISTENER_STARTED.clone();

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
                    println!("📡 Starting Redis hybrid response listener...");
                    tracing::debug!("Starting hybrid response listener");

                    // Create Redis client for listening to responses
                    match RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client for hybrid response listener created successfully");
                            match client
                                .subscribe("kriya:tool:smriti:hybrid:search:response")
                                .await
                            {
                                Ok(mut receiver) => {
                                    println!("✅ Successfully subscribed to hybrid response channel");
                                    tracing::info!("Started listening for hybrid vector search responses");

                                    while let Some(message) = receiver.recv().await {
                                        if let Some(correlation_id) = message
                                            .payload
                                            .get("correlation_id")
                                            .and_then(|v| v.as_str())
                                        {
                                            tracing::info!(
                                                "Received hybrid response for correlation_id: {}",
                                                correlation_id
                                            );

                                            // Find and send to the waiting request
                                            let mut pending = pending_requests_clone.lock().unwrap();
                                            if let Some(sender) = pending.remove(correlation_id) {
                                                println!(
                                                    "🔄 Found pending hybrid request for correlation_id: {}",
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
                                                        "❌ Failed to send hybrid response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                    tracing::warn!(
                                                        "Failed to send hybrid response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                } else {
                                                    println!(
                                                        "✅ Successfully delivered hybrid response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                    tracing::info!(
                                                        "Successfully delivered hybrid response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                }
                                            } else {
                                                println!(
                                                    "⚠️  No pending hybrid request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                                tracing::warn!(
                                                    "No pending hybrid request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    println!("❌ Failed to subscribe to hybrid response channel: {}", e);
                                    tracing::error!("Failed to subscribe to hybrid response channel: {}", e);
                                }
                            }
                        }
                        Err(e) => {
                            println!(
                                "❌ Failed to create Redis client for hybrid response listener: {}",
                                e
                            );
                            tracing::error!("Failed to create Redis client for hybrid response listener: {}", e)
                        }
                    }
                });
            });

            // Give the response listener time to start
            std::thread::sleep(std::time::Duration::from_millis(100));
        } else {
            println!("📡 Hybrid response listener already started, skipping...");
        }
    }

    // Create the hybridVectorSearch function
    let hybrid_vector_search_fn = v8::Function::new(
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
                        "🚀 Hybrid vector search polyfill called - starting execution",
                    )
                    .unwrap();
                    let _ = log_fn.call(scope, console_obj.into(), &[message.into()]);
                }
            }

            // Parameter validation - hybrid search requires all parameters in options object
            if args.length() < 1 {
                let error_msg = v8::String::new(
                    scope,
                    "hybridVectorSearch requires 1 argument: options object with all parameters",
                )
                .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

            // Parse options (required parameter)
            let options_arg = args.get(0);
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
                    "First argument 'options' must be an object with required hybrid search parameters",
                )
                .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            };

            // Extract required parameters from options
            let options_obj = match options.as_object() {
                Some(obj) => obj,
                None => {
                    let error_msg = v8::String::new(scope, "options must be an object").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
            };

            // 1. collectionName (required)
            let collection_name = match options_obj.get("collectionName") {
                Some(collection_value) => {
                    match collection_value.as_str() {
                        Some(collection_str) => {
                            if collection_str.trim().is_empty() {
                                let error_msg = v8::String::new(scope, "collectionName cannot be empty").unwrap();
                                let error = v8::Exception::type_error(scope, error_msg);
                                scope.throw_exception(error);
                                return;
                            }
                            collection_str.to_string()
                        }
                        None => {
                            let error_msg = v8::String::new(scope, "collectionName must be a string").unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                    }
                }
                None => {
                    let error_msg = v8::String::new(scope, "options.collectionName is required").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
            };

            // 2. queryVector (required, array of floats)
            let query_vector = match options_obj.get("queryVector") {
                Some(vector_value) => {
                    match vector_value.as_array() {
                        Some(vector_array) => {
                            let mut vec_floats = Vec::new();
                            for (i, element) in vector_array.iter().enumerate() {
                                match element.as_f64() {
                                    Some(num) => vec_floats.push(num as f32),
                                    None => {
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
                            }
                            if vec_floats.is_empty() {
                                let error_msg = v8::String::new(scope, "queryVector cannot be empty").unwrap();
                                let error = v8::Exception::type_error(scope, error_msg);
                                scope.throw_exception(error);
                                return;
                            }
                            vec_floats
                        }
                        None => {
                            let error_msg = v8::String::new(scope, "queryVector must be an array of numbers").unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                    }
                }
                None => {
                    let error_msg = v8::String::new(scope, "options.queryVector is required").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
            };

            // 3. vectorWeight (required, float)
            let vector_weight = match options_obj.get("vectorWeight") {
                Some(weight_value) => {
                    match weight_value.as_f64() {
                        Some(weight) => weight as f32,
                        None => {
                            let error_msg = v8::String::new(scope, "vectorWeight must be a number").unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                    }
                }
                None => {
                    let error_msg = v8::String::new(scope, "options.vectorWeight is required").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
            };

            // 4. metadataQuery (required, JSON object)
            let metadata_query = match options_obj.get("metadataQuery") {
                Some(query_value) => {
                    if query_value.is_null() {
                        serde_json::Value::Null
                    } else {
                        query_value.clone()
                    }
                }
                None => {
                    let error_msg = v8::String::new(scope, "options.metadataQuery is required").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
            };

            // 5. metadataWeight (required, float)
            let metadata_weight = match options_obj.get("metadataWeight") {
                Some(weight_value) => {
                    match weight_value.as_f64() {
                        Some(weight) => weight as f32,
                        None => {
                            let error_msg = v8::String::new(scope, "metadataWeight must be a number").unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                    }
                }
                None => {
                    let error_msg = v8::String::new(scope, "options.metadataWeight is required").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
            };

            // 6. topK (required, integer)
            let top_k = match options_obj.get("topK") {
                Some(topk_value) => {
                    match topk_value.as_f64() {
                        Some(topk_num) => {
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
                            topk_num as usize
                        }
                        None => {
                            let error_msg = v8::String::new(scope, "topK must be a number").unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                    }
                }
                None => {
                    let error_msg = v8::String::new(scope, "options.topK is required").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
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
                let mut pending = PENDING_HYBRID_REQUESTS.lock().unwrap();
                pending.insert(correlation_id.clone(), response_sender);
            }

            // Create Smriti API-compliant hybrid search request payload
            let smriti_payload = serde_json::json!({
                "collectionName": collection_name,
                "queryVector": query_vector,
                "vectorWeight": vector_weight,
                "metadataQuery": metadata_query,
                "metadataWeight": metadata_weight,
                "topK": top_k
            });

            let request_payload = serde_json::json!({
                "correlation_id": correlation_id,
                "payload": smriti_payload,
                "timestamp": std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
            });

            // Use std::thread::spawn to handle Redis operations in separate thread
            println!(
                "📤 Publishing hybrid vector search request to Redis with correlation_id: {}",
                correlation_id
            );

            let correlation_id_clone = correlation_id.clone();
            let collection_name_clone = collection_name.clone();

            // Use std::thread::spawn to create a blocking thread that can handle its own tokio runtime
            let result = std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                rt.block_on(async move {
                    use redis_pubsub::PubSubClient;

                    // Publish to Redis
                    match redis_pubsub::RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client created successfully for hybrid search");
                            let message = redis_pubsub::PubSubMessage::new(
                                "kriya:tool:smriti:hybrid:search:request".to_string(),
                                request_payload,
                            );

                            match client
                                .publish("kriya:tool:smriti:hybrid:search:request", &message)
                                .await
                            {
                                Ok(_) => {
                                    println!(
                                        "✅ Published hybrid vector search request with correlation_id: {}",
                                        correlation_id_clone
                                    );
                                }
                                Err(e) => {
                                    println!("❌ Failed to publish hybrid vector search request: {}", e);
                                    return Err(format!("Failed to publish hybrid request: {}", e));
                                }
                            }
                        }
                        Err(e) => {
                            println!("❌ Failed to create Redis client for hybrid search: {}", e);
                            return Err(format!("Failed to create Redis client: {}", e));
                        }
                    }

                    // Wait for response with timeout
                    println!("⏳ Waiting for hybrid Redis response...");
                    match tokio::time::timeout(
                        tokio::time::Duration::from_secs(30),
                        response_receiver,
                    )
                    .await
                    {
                        Ok(Ok(response_payload)) => {
                            println!(
                                "🎉 Received hybrid Redis response for correlation_id: {}",
                                correlation_id_clone
                            );
                            println!("📦 Hybrid response payload: {:?}", response_payload);
                            Ok(response_payload)
                        }
                        Ok(Err(_)) => {
                            println!("📪 Hybrid response channel closed");
                            Err("Hybrid response channel closed".to_string())
                        }
                        Err(_) => {
                            println!("⏰ Timeout waiting for hybrid response");
                            // Clean up pending request
                            let mut pending = PENDING_HYBRID_REQUESTS.lock().unwrap();
                            pending.remove(&correlation_id_clone);
                            Err("Timeout waiting for hybrid response".to_string())
                        }
                    }
                })
            })
            .join()
            .unwrap();

            // Resolve the promise with the result
            match result {
                Ok(response_payload) => {
                    println!("✅ Resolving hybrid promise with actual response payload");
                    let response_str =
                        v8::String::new(scope, &response_payload.to_string()).unwrap();
                    let response_obj = v8::json::parse(scope, response_str).unwrap();
                    promise_resolver.resolve(scope, response_obj);
                }
                Err(error_msg) => {
                    println!("❌ Resolving hybrid promise with error: {}", error_msg);
                    // Return error response
                    let error_response = serde_json::json!({
                        "error": error_msg,
                        "correlation_id": correlation_id,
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
    let hybrid_vector_search_key = v8::String::new(scope, "hybridVectorSearch").unwrap();
    global.set(scope, hybrid_vector_search_key.into(), hybrid_vector_search_fn.into());
}
