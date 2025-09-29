use once_cell::sync::Lazy;
use rusty_v8 as v8;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

// Global static storage for pending embedding requests
static PENDING_EMBEDDING_REQUESTS: Lazy<
    Arc<Mutex<HashMap<String, oneshot::Sender<serde_json::Value>>>>,
> = Lazy::new(|| Arc::new(Mutex::new(HashMap::new())));

static EMBEDDING_RESPONSE_LISTENER_STARTED: Lazy<Arc<Mutex<bool>>> =
    Lazy::new(|| Arc::new(Mutex::new(false)));

pub fn setup_generate_embedding(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    println!("🔧 Setting up generate embedding polyfill...");
    tracing::debug!("Starting embedding response listener");

    // Start the response listener synchronously to ensure it's ready
    let pending_requests_clone = PENDING_EMBEDDING_REQUESTS.clone();
    let listener_started = EMBEDDING_RESPONSE_LISTENER_STARTED.clone();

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
                    println!("📡 Starting Redis embedding response listener...");
                    tracing::debug!("Starting embedding response listener");

                    // Create Redis client for listening to responses
                    match RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client for embedding response listener created successfully");
                            match client
                                .subscribe("kriya:tool:prajna:generate:embedding:response")
                                .await
                            {
                                Ok(mut receiver) => {
                                    println!("✅ Successfully subscribed to embedding response channel");
                                    tracing::info!("Started listening for embedding responses");

                                    while let Some(message) = receiver.recv().await {
                                        if let Some(correlation_id) = message
                                            .payload
                                            .get("correlation_id")
                                            .and_then(|v| v.as_str())
                                        {
                                            tracing::info!(
                                                "Received embedding response for correlation_id: {}",
                                                correlation_id
                                            );

                                            // Find and send to the waiting request
                                            let mut pending = pending_requests_clone.lock().unwrap();
                                            if let Some(sender) = pending.remove(correlation_id) {
                                                println!(
                                                    "🔄 Found pending embedding request for correlation_id: {}",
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
                                                        "❌ Failed to send embedding response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                    tracing::warn!(
                                                        "Failed to send embedding response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                } else {
                                                    println!(
                                                        "✅ Successfully delivered embedding response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                    tracing::info!(
                                                        "Successfully delivered embedding response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                }
                                            } else {
                                                println!(
                                                    "⚠️  No pending embedding request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                                tracing::warn!(
                                                    "No pending embedding request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    println!("❌ Failed to subscribe to embedding response channel: {}", e);
                                    tracing::error!("Failed to subscribe to embedding response channel: {}", e);
                                }
                            }
                        }
                        Err(e) => {
                            println!(
                                "❌ Failed to create Redis client for embedding response listener: {}",
                                e
                            );
                            tracing::error!("Failed to create Redis client for embedding response listener: {}", e)
                        }
                    }
                });
            });

            // Give the response listener time to start
            std::thread::sleep(std::time::Duration::from_millis(100));
        } else {
            println!("📡 Embedding response listener already started, skipping...");
        }
    }

    // Create the generateEmbedding function
    let generate_embedding_fn = v8::Function::new(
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
                        "🚀 Generate embedding polyfill called - starting execution",
                    )
                    .unwrap();
                    let _ = log_fn.call(scope, console_obj.into(), &[message.into()]);
                }
            }

            // Parameter validation
            if args.length() < 2 {
                let error_msg = v8::String::new(
                    scope,
                    "generateEmbedding requires 2 arguments: content and options with collectionName",
                )
                .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

            let content_arg = args.get(0);
            let content = if content_arg.is_string() {
                content_arg.to_rust_string_lossy(scope)
            } else {
                let error_msg = v8::String::new(scope, "First argument 'content' must be a string").unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            };

            // Validate content is not empty
            if content.trim().is_empty() {
                let error_msg = v8::String::new(scope, "Content cannot be empty").unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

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

            // Extract optional parameters with defaults
            let mut chunk_size = 1000usize; // Default chunk size
            let mut overlap = 200usize; // Default overlap
            let mut metadata = serde_json::json!({}); // Default empty metadata

            if let Some(options_obj) = options.as_object() {
                // Check for chunkSize field
                if let Some(chunk_size_value) = options_obj.get("chunkSize") {
                    if let Some(chunk_size_num) = chunk_size_value.as_f64() {
                        if chunk_size_num < 1.0 || chunk_size_num > 10000.0 || chunk_size_num.fract() != 0.0 {
                            let error_msg = v8::String::new(
                                scope,
                                "chunkSize must be an integer between 1 and 10000",
                            )
                            .unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                        chunk_size = chunk_size_num as usize;
                    } else if !chunk_size_value.is_null() {
                        let error_msg = v8::String::new(scope, "chunkSize must be a number").unwrap();
                        let error = v8::Exception::type_error(scope, error_msg);
                        scope.throw_exception(error);
                        return;
                    }
                }

                // Check for overlap field
                if let Some(overlap_value) = options_obj.get("overlap") {
                    if let Some(overlap_num) = overlap_value.as_f64() {
                        if overlap_num < 0.0 || overlap_num > 5000.0 || overlap_num.fract() != 0.0 {
                            let error_msg = v8::String::new(
                                scope,
                                "overlap must be an integer between 0 and 5000",
                            )
                            .unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                        overlap = overlap_num as usize;
                    } else if !overlap_value.is_null() {
                        let error_msg = v8::String::new(scope, "overlap must be a number").unwrap();
                        let error = v8::Exception::type_error(scope, error_msg);
                        scope.throw_exception(error);
                        return;
                    }
                }

                // Check for metadata field
                if let Some(metadata_value) = options_obj.get("metadata") {
                    if metadata_value.is_object() || metadata_value.is_null() {
                        metadata = metadata_value.clone();
                    } else {
                        let error_msg = v8::String::new(scope, "metadata must be an object").unwrap();
                        let error = v8::Exception::type_error(scope, error_msg);
                        scope.throw_exception(error);
                        return;
                    }
                }
            }

            // Validate overlap is not larger than chunk_size
            if overlap >= chunk_size {
                let error_msg = v8::String::new(scope, "overlap must be smaller than chunkSize").unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

            // Generate unique correlation_id
            let correlation_id = uuid::Uuid::new_v4().to_string();

            // Create a Promise
            let promise_resolver = v8::PromiseResolver::new(scope).unwrap();
            let promise = promise_resolver.get_promise(scope);

            // Create oneshot channel for waiting for response
            let (response_sender, response_receiver) = oneshot::channel::<serde_json::Value>();

            // Store the sender for this correlation_id in global storage
            {
                let mut pending = PENDING_EMBEDDING_REQUESTS.lock().unwrap();
                pending.insert(correlation_id.clone(), response_sender);
            }

            // Create GetEmbeddingRequest payload
            let embedding_payload = serde_json::json!({
                "content": content,
                "collectionName": collection_name,
                "metadata": metadata,
                "chunkSize": chunk_size,
                "overlap": overlap
            });

            let request_payload = serde_json::json!({
                "correlation_id": correlation_id,
                "content": content,
                "payload": embedding_payload,
                "timestamp": std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
            });

            // Use std::thread::spawn to handle Redis operations in separate thread
            println!(
                "📤 Publishing embedding request to Redis with correlation_id: {}",
                correlation_id
            );

            let correlation_id_clone = correlation_id.clone();
            let content_clone = content.clone();
            let collection_name_clone = collection_name.clone();

            // Use std::thread::spawn to create a blocking thread that can handle its own tokio runtime
            let result = std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                rt.block_on(async move {
                    use redis_pubsub::PubSubClient;

                    // Publish to Redis
                    match redis_pubsub::RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client created successfully for embedding request");
                            let message = redis_pubsub::PubSubMessage::new(
                                "kriya:tool:prajna:generate:embedding:request".to_string(),
                                request_payload,
                            );

                            match client
                                .publish("kriya:tool:prajna:generate:embedding:request", &message)
                                .await
                            {
                                Ok(_) => {
                                    println!(
                                        "✅ Published embedding request with correlation_id: {}",
                                        correlation_id_clone
                                    );
                                }
                                Err(e) => {
                                    println!("❌ Failed to publish embedding request: {}", e);
                                    return Err(format!("Failed to publish request: {}", e));
                                }
                            }
                        }
                        Err(e) => {
                            println!("❌ Failed to create Redis client for embedding: {}", e);
                            return Err(format!("Failed to create Redis client: {}", e));
                        }
                    }

                    // Wait for response with timeout
                    println!("⏳ Waiting for embedding response...");
                    match tokio::time::timeout(
                        tokio::time::Duration::from_secs(60), // Longer timeout for embedding generation
                        response_receiver,
                    )
                    .await
                    {
                        Ok(Ok(response_payload)) => {
                            println!(
                                "🎉 Received embedding response for correlation_id: {}",
                                correlation_id_clone
                            );
                            println!("📦 Embedding response payload: {:?}", response_payload);
                            Ok(response_payload)
                        }
                        Ok(Err(_)) => {
                            println!("📪 Embedding response channel closed");
                            Err("Response channel closed".to_string())
                        }
                        Err(_) => {
                            println!("⏰ Timeout waiting for embedding response");
                            // Clean up pending request
                            let mut pending = PENDING_EMBEDDING_REQUESTS.lock().unwrap();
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
                    println!("✅ Resolving embedding promise with actual response payload");
                    let response_str =
                        v8::String::new(scope, &response_payload.to_string()).unwrap();
                    let response_obj = v8::json::parse(scope, response_str).unwrap();
                    promise_resolver.resolve(scope, response_obj);
                }
                Err(error_msg) => {
                    println!("❌ Resolving embedding promise with error: {}", error_msg);
                    // Return error response
                    let error_response = serde_json::json!({
                        "error": error_msg,
                        "correlation_id": correlation_id,
                        "content": content_clone,
                        "collection_name": collection_name_clone,
                        "chunk_size": chunk_size,
                        "overlap": overlap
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
    let generate_embedding_key = v8::String::new(scope, "generateEmbedding").unwrap();
    global.set(
        scope,
        generate_embedding_key.into(),
        generate_embedding_fn.into(),
    );
}
