use once_cell::sync::Lazy;
use rusty_v8 as v8;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;

// Global static storage for pending requests
static PENDING_FREE_SEARCH_REQUESTS: Lazy<Arc<Mutex<HashMap<String, oneshot::Sender<serde_json::Value>>>>> =
    Lazy::new(|| Arc::new(Mutex::new(HashMap::new())));

static FREE_SEARCH_RESPONSE_LISTENER_STARTED: Lazy<Arc<Mutex<bool>>> =
    Lazy::new(|| Arc::new(Mutex::new(false)));

pub fn setup_query_vector_free_search(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    println!("🔧 Setting up query vector free search polyfill...");
    tracing::debug!("Starting query vector free search response listener");

    // Start the response listener synchronously to ensure it's ready
    let pending_requests_clone = PENDING_FREE_SEARCH_REQUESTS.clone();
    let listener_started = FREE_SEARCH_RESPONSE_LISTENER_STARTED.clone();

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
                    println!("📡 Starting Redis free search response listener...");
                    tracing::debug!("Starting free search response listener");

                    // Create Redis client for listening to responses
                    match RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client for free search response listener created successfully");
                            match client
                                .subscribe("kriya:tool:smriti:vector:free_search:response")
                                .await
                            {
                                Ok(mut receiver) => {
                                    println!("✅ Successfully subscribed to free search response channel");
                                    tracing::info!("Started listening for vector free search responses");

                                    while let Some(message) = receiver.recv().await {
                                        if let Some(correlation_id) = message
                                            .payload
                                            .get("correlation_id")
                                            .and_then(|v| v.as_str())
                                        {
                                            tracing::info!(
                                                "Received free search response for correlation_id: {}",
                                                correlation_id
                                            );

                                            // Find and send to the waiting request
                                            let mut pending = pending_requests_clone.lock().unwrap();
                                            if let Some(sender) = pending.remove(correlation_id) {
                                                println!(
                                                    "🔄 Found pending free search request for correlation_id: {}",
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
                                                        "❌ Failed to send free search response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                    tracing::warn!(
                                                        "Failed to send free search response to waiting request: {}",
                                                        correlation_id
                                                    );
                                                } else {
                                                    println!(
                                                        "✅ Successfully delivered free search response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                    tracing::info!(
                                                        "Successfully delivered free search response for correlation_id: {}",
                                                        correlation_id
                                                    );
                                                }
                                            } else {
                                                println!(
                                                    "⚠️  No pending free search request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                                tracing::warn!(
                                                    "No pending free search request found for correlation_id: {}",
                                                    correlation_id
                                                );
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    println!("❌ Failed to subscribe to free search response channel: {}", e);
                                    tracing::error!("Failed to subscribe to free search response channel: {}", e);
                                }
                            }
                        }
                        Err(e) => {
                            println!(
                                "❌ Failed to create Redis client for free search response listener: {}",
                                e
                            );
                            tracing::error!("Failed to create Redis client for free search response listener: {}", e)
                        }
                    }
                });
            });

            // Give the response listener time to start
            std::thread::sleep(std::time::Duration::from_millis(100));
        } else {
            println!("📡 Free search response listener already started, skipping...");
        }
    }

    // Create the queryVectorFreeSearch function
    let query_vector_free_search_fn = v8::Function::new(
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
                        "🚀 Query vector free search polyfill called - starting execution",
                    )
                    .unwrap();
                    let _ = log_fn.call(scope, console_obj.into(), &[message.into()]);
                }
            }

            // Parameter validation - requires exactly 2 parameters: collectionName and query (JSON)
            if args.length() < 2 {
                let error_msg = v8::String::new(
                    scope,
                    "queryVectorFreeSearch requires 2 arguments: collectionName (string) and query (JSON value)",
                )
                .unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            }

            // 1. collectionName (required, string)
            let collection_name_arg = args.get(0);
            let collection_name = if collection_name_arg.is_string() {
                let collection_str = collection_name_arg.to_rust_string_lossy(scope);
                if collection_str.trim().is_empty() {
                    let error_msg = v8::String::new(scope, "collectionName cannot be empty").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return;
                }
                collection_str
            } else {
                let error_msg = v8::String::new(scope, "collectionName must be a string").unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            };

            // 2. query (required, JSON value)
            let query_arg = args.get(1);
            let query = if query_arg.is_null() || query_arg.is_undefined() {
                let error_msg = v8::String::new(scope, "query cannot be null or undefined").unwrap();
                let error = v8::Exception::type_error(scope, error_msg);
                scope.throw_exception(error);
                return;
            } else {
                // Convert V8 value to JSON
                let json_str = v8::json::stringify(scope, query_arg).unwrap_or_else(|| {
                    let error_msg = v8::String::new(scope, "query must be a valid JSON value").unwrap();
                    let error = v8::Exception::type_error(scope, error_msg);
                    scope.throw_exception(error);
                    return v8::String::new(scope, "").unwrap();
                });
                let json_rust_str = json_str.to_rust_string_lossy(scope);
                match serde_json::from_str::<serde_json::Value>(&json_rust_str) {
                    Ok(parsed) => parsed,
                    Err(_) => {
                        let error_msg = v8::String::new(scope, "Invalid JSON value for query").unwrap();
                        let error = v8::Exception::type_error(scope, error_msg);
                        scope.throw_exception(error);
                        return;
                    }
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
                let mut pending = PENDING_FREE_SEARCH_REQUESTS.lock().unwrap();
                pending.insert(correlation_id.clone(), response_sender);
            }

            // Create Smriti API-compliant free search request payload
            let smriti_payload = serde_json::json!({
                "collectionName": collection_name,
                "query": query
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
                "📤 Publishing vector free search request to Redis with correlation_id: {}",
                correlation_id
            );

            let correlation_id_clone = correlation_id.clone();
            let collection_name_clone = collection_name.clone();
            let query_clone = query.clone();

            // Use std::thread::spawn to create a blocking thread that can handle its own tokio runtime
            let result = std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().unwrap();
                rt.block_on(async move {
                    use redis_pubsub::PubSubClient;

                    // Publish to Redis
                    match redis_pubsub::RedisPubSubClient::new_with_default_config().await {
                        Ok(client) => {
                            println!("✅ Redis client created successfully for free search");
                            let message = redis_pubsub::PubSubMessage::new(
                                "kriya:tool:smriti:vector:free_search:request".to_string(),
                                request_payload,
                            );

                            match client
                                .publish("kriya:tool:smriti:vector:free_search:request", &message)
                                .await
                            {
                                Ok(_) => {
                                    println!(
                                        "✅ Published vector free search request with correlation_id: {}",
                                        correlation_id_clone
                                    );
                                }
                                Err(e) => {
                                    println!("❌ Failed to publish vector free search request: {}", e);
                                    return Err(format!("Failed to publish free search request: {}", e));
                                }
                            }
                        }
                        Err(e) => {
                            println!("❌ Failed to create Redis client for free search: {}", e);
                            return Err(format!("Failed to create Redis client: {}", e));
                        }
                    }

                    // Wait for response with timeout
                    println!("⏳ Waiting for free search Redis response...");
                    match tokio::time::timeout(
                        tokio::time::Duration::from_secs(30),
                        response_receiver,
                    )
                    .await
                    {
                        Ok(Ok(response_payload)) => {
                            println!(
                                "🎉 Received free search Redis response for correlation_id: {}",
                                correlation_id_clone
                            );
                            println!("📦 Free search response payload: {:?}", response_payload);
                            Ok(response_payload)
                        }
                        Ok(Err(_)) => {
                            println!("📪 Free search response channel closed");
                            Err("Free search response channel closed".to_string())
                        }
                        Err(_) => {
                            println!("⏰ Timeout waiting for free search response");
                            // Clean up pending request
                            let mut pending = PENDING_FREE_SEARCH_REQUESTS.lock().unwrap();
                            pending.remove(&correlation_id_clone);
                            Err("Timeout waiting for free search response".to_string())
                        }
                    }
                })
            })
            .join()
            .unwrap();

            // Resolve the promise with the result
            match result {
                Ok(response_payload) => {
                    println!("✅ Resolving free search promise with actual response payload");
                    let response_str =
                        v8::String::new(scope, &response_payload.to_string()).unwrap();
                    let response_obj = v8::json::parse(scope, response_str).unwrap();
                    promise_resolver.resolve(scope, response_obj);
                }
                Err(error_msg) => {
                    println!("❌ Resolving free search promise with error: {}", error_msg);
                    // Return error response
                    let error_response = serde_json::json!({
                        "error": error_msg,
                        "correlation_id": correlation_id,
                        "collection_name": collection_name_clone,
                        "query": query_clone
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
    let query_vector_free_search_key = v8::String::new(scope, "queryVectorFreeSearch").unwrap();
    global.set(scope, query_vector_free_search_key.into(), query_vector_free_search_fn.into());
}
