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

pub fn setup_query_records(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    println!("🔧 Setting up query records polyfill...");
    tracing::debug!("Starting query records response listener");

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
                    println!("📡 Starting Redis response listener for query records...");
                    tracing::debug!("Starting query records response listener");

                    // Create Redis client for listening to responses
                    match RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client for query records response listener created successfully");
                            match client
                                .subscribe("kriya:tool:smriti:records:query:response")
                                .await
                            {
                                Ok(mut receiver) => {
                                    println!("✅ Successfully subscribed to query records response channel");
                                    tracing::info!("Started listening for query records responses");

                                    while let Some(message) = receiver.recv().await {
                                        if let Some(correlation_id) = message
                                            .payload
                                            .get("correlation_id")
                                            .and_then(|v| v.as_str())
                                        {
                                            tracing::info!(
                                                "Received query records response for correlation_id: {}",
                                                correlation_id
                                            );

                                            // Find and send to the waiting request
                                            let mut pending = pending_requests_clone.lock().unwrap();
                                            if let Some(sender) = pending.remove(correlation_id) {
                                                println!(
                                                    "🔄 Found pending query records request for correlation_id: {}",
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
                                                        "❌ Failed to send query records response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                    tracing::warn!(
                                                        "Failed to send query records response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                } else {
                                                    println!(
                                                        "✅ Successfully delivered query records response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                    tracing::info!(
                                                        "Successfully delivered query records response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                }
                                            } else {
                                                println!(
                                                    "⚠️  No pending query records request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                                tracing::warn!(
                                                    "No pending query records request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    println!("❌ Failed to subscribe to query records response channel: {}", e);
                                    tracing::error!("Failed to subscribe to query records response channel: {}", e);
                                }
                            }
                        }
                        Err(e) => {
                            println!(
                                "❌ Failed to create Redis client for query records response listener: {}",
                                e
                            );
                            tracing::error!("Failed to create Redis client for query records response listener: {}", e)
                        }
                    }
                });
            });

            // Give the response listener time to start
            std::thread::sleep(std::time::Duration::from_millis(100));
        } else {
            println!("📡 Query records response listener already started, skipping...");
        }
    }

    // Create the queryRecords function
    let query_records_fn = v8::Function::new(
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
                        "🚀 Query records polyfill called - starting execution",
                    )
                    .unwrap();
                    let _ = log_fn.call(scope, console_obj.into(), &[message.into()]);
                }
            }

            // Parameter validation - expect array of document queries
            if args.length() < 1 {
                let error_msg = v8::String::new(
                    scope,
                    "queryRecords requires 1 argument: array of document queries",
                )
                .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

            let queries_arg = args.get(0);
            if !queries_arg.is_array() {
                let error_msg = v8::String::new(
                    scope,
                    "First argument must be an array of document queries",
                )
                .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

            // Parse the array of queries
            let json_str = v8::json::stringify(scope, queries_arg).unwrap();
            let json_rust_str = json_str.to_rust_string_lossy(scope);
            let document_queries = match serde_json::from_str::<Vec<serde_json::Value>>(&json_rust_str) {
                Ok(parsed) => parsed,
                Err(_) => {
                    let error_msg = v8::String::new(scope, "Invalid document queries array").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
            };

            // Validate each query in the array
            if document_queries.is_empty() {
                let error_msg = v8::String::new(scope, "Document queries array cannot be empty").unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

            for (index, query_obj) in document_queries.iter().enumerate() {
                if !query_obj.is_object() {
                    let error_msg = v8::String::new(
                        scope,
                        &format!("Query at index {} must be an object", index),
                    )
                    .unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }

                let query_map = query_obj.as_object().unwrap();

                // Validate collectionName
                if let Some(collection_value) = query_map.get("collectionName") {
                    if let Some(collection_str) = collection_value.as_str() {
                        if collection_str.trim().is_empty() {
                            let error_msg = v8::String::new(
                                scope,
                                &format!("collectionName at index {} cannot be empty", index),
                            )
                            .unwrap();
                            let error = v8::Exception::type_error(scope, error_msg);
                            scope.throw_exception(error);
                            return;
                        }
                    } else {
                        let error_msg = v8::String::new(
                            scope,
                            &format!("collectionName at index {} must be a string", index),
                        )
                        .unwrap();
                        let error = v8::Exception::type_error(scope, error_msg);
                        scope.throw_exception(error);
                        return;
                    }
                } else {
                    let error_msg = v8::String::new(
                        scope,
                        &format!("collectionName is required at index {}", index),
                    )
                    .unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }

                // Validate query field exists
                if !query_map.contains_key("query") {
                    let error_msg = v8::String::new(
                        scope,
                        &format!("query field is required at index {}", index),
                    )
                    .unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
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
                let mut pending = PENDING_REQUESTS.lock().unwrap();
                pending.insert(correlation_id.clone(), response_sender);
            }

            let request_payload = serde_json::json!({
                "correlation_id": correlation_id,
                "payload": serde_json::json!({
                    "documentQueries": document_queries
                }),
                "timestamp": std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs()
            });

            // Use std::thread::spawn to handle Redis operations in separate thread
            println!(
                "📤 Publishing query records request to Redis with correlation_id: {}",
                correlation_id
            );

            let correlation_id_clone = correlation_id.clone();
            let document_queries_clone = document_queries.clone();

            // Use std::thread::spawn to create a blocking thread that can handle its own tokio runtime
            let result = std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                rt.block_on(async move {
                    use redis_pubsub::PubSubClient;

                    // Publish to Redis
                    match redis_pubsub::RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client created successfully for query records");
                            let message = redis_pubsub::PubSubMessage::new(
                                "kriya:tool:smriti:records:query:request".to_string(),
                                request_payload,
                            );

                            match client
                                .publish("kriya:tool:smriti:records:query:request", &message)
                                .await
                            {
                                Ok(_) => {
                                    println!(
                                        "✅ Published query records request with correlation_id: {}",
                                        correlation_id_clone
                                    );
                                }
                                Err(e) => {
                                    println!("❌ Failed to publish query records request: {}", e);
                                    return Err(format!("Failed to publish request: {}", e));
                                }
                            }
                        }
                        Err(e) => {
                            println!("❌ Failed to create Redis client for query records: {}", e);
                            return Err(format!("Failed to create Redis client: {}", e));
                        }
                    }

                    // Wait for response with timeout
                    println!("⏳ Waiting for query records Redis response...");
                    match tokio::time::timeout(
                        tokio::time::Duration::from_secs(30),
                        response_receiver,
                    )
                    .await
                    {
                        Ok(Ok(response_payload)) => {
                            println!(
                                "🎉 Received query records Redis response for correlation_id: {}",
                                correlation_id_clone
                            );
                            println!("📦 Query records response payload: {:?}", response_payload);
                            Ok(response_payload)
                        }
                        Ok(Err(_)) => {
                            println!("📪 Query records response channel closed");
                            Err("Response channel closed".to_string())
                        }
                        Err(_) => {
                            println!("⏰ Timeout waiting for query records response");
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
                    println!("✅ Resolving query records promise with actual response payload");
                    let response_str =
                        v8::String::new(scope, &response_payload.to_string()).unwrap();
                    let response_obj = v8::json::parse(scope, response_str).unwrap();
                    promise_resolver.resolve(scope, response_obj);
                }
                Err(error_msg) => {
                    println!("❌ Resolving query records promise with error: {}", error_msg);
                    // Return error response
                    let error_response = serde_json::json!({
                        "error": error_msg,
                        "correlation_id": correlation_id,
                        "document_queries": document_queries_clone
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
    let query_records_key = v8::String::new(scope, "queryRecords").unwrap();
    global.set(scope, query_records_key.into(), query_records_fn.into());
}
