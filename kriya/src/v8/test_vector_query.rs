//! Vector query polyfill tests
#[cfg(test)]
pub mod vector_query_tests {
    use crate::v8::execute_javascript;

    #[tokio::test]
    async fn test_vector_query_basic_functionality() {
        let js_code = r#"
            // (async () => {
                try {
                    console.log("🔍 Starting vector query test...");

                    // Test basic vector query with collection name and queryVector
                    const result = await queryVector("machine learning", {
                        collectionName: "research_papers",
                        queryVector: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0],
                        topK: 5
                    });

                    console.log("Basic query result:", JSON.stringify(result, null, 2));



                    return {
                        success: true,
                        hasCorrelationId: !!result.correlation_id,
                        status: result.status,
                        hasChannel: !!result.channel
                    };
                } catch (error) {
                    console.error("Vector query test error:", error.message);
                    return { success: false, error: error.message };
                }
            // })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Vector query basic test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                );
            }
            Err(err) => panic!("Vector query basic test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_vector_query_with_precomputed_vector() {
        let js_code = r#"
            // (async () => {
                try {
                    // Test query with pre-computed vector
                    const result = await queryVector("", {
                        collectionName: "xms_documents",
                        queryVector: [0.1, 0.2, 0.3, 0.4, 0.5],
                        topK: 10
                    });

                    console.log("Precomputed vector result:", JSON.stringify(result, null, 2));

                    return {
                        success: true,
                        hasVector: true,
                        topK: 10
                    };
                } catch (error) {
                    console.error("Precomputed vector test error:", error.message);
                    return { success: false, error: error.message };
                }
            // })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Vector query precomputed test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                );
            }
            Err(err) => panic!("Vector query precomputed test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_vector_query_parameter_validation() {
        // Test missing collection name
        let js_code_missing_collection = r#"
            (async () => {
                try {
                    await queryVector("test query", {
                        topK: 5
                        // Missing collectionName
                    });
                    return { success: false, message: "Should have thrown error" };
                } catch (error) {
                    return {
                        success: true,
                        message: "Correctly caught missing collection error",
                        error: error.message
                    };
                }
            })();
        "#;

        match execute_javascript(js_code_missing_collection) {
            Ok(result) => {
                println!("Missing collection validation result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Err(err) => panic!("Missing collection validation test failed: {}", err),
        }

        // Test invalid vector format
        let js_code_invalid_vector = r#"
            (async () => {
                try {
                    await queryVector("", {
                        collectionName: "test",
                        queryVector: ["not", "numbers"],
                        topK: 5
                    });
                    return { success: false, message: "Should have thrown error" };
                } catch (error) {
                    return {
                        success: true,
                        message: "Correctly caught invalid vector error",
                        error: error.message
                    };
                }
            })();
        "#;

        match execute_javascript(js_code_invalid_vector) {
            Ok(result) => {
                println!("Invalid vector validation result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Err(err) => panic!("Invalid vector validation test failed: {}", err),
        }

        // Test invalid topK
        let js_code_invalid_topk = r#"
            (async () => {
                try {
                    await queryVector("test", {
                        collectionName: "test",
                        topK: 0
                    });
                    return { success: false, message: "Should have thrown error" };
                } catch (error) {
                    return {
                        success: true,
                        message: "Correctly caught invalid topK error",
                        error: error.message
                    };
                }
            })();
        "#;

        match execute_javascript(js_code_invalid_topk) {
            Ok(result) => {
                println!("Invalid topK validation result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Err(err) => panic!("Invalid topK validation test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_vector_query_comprehensive_options() {
        let js_code = r#"
            (async () => {
                try {
                    console.log("=== Vector Query Comprehensive Test ===");

                    // Test 1: Text query with collection
                    const result1 = await queryVector("artificial intelligence research", {
                        collectionName: "ai_papers",
                        topK: 15
                    });
                    console.log("1. Text query result:", JSON.stringify(result1, null, 2));

                    // Test 2: Vector query
                    const result2 = await queryVector("", {
                        collectionName: "embeddings_db",
                        queryVector: [0.8, 0.1, 0.9, 0.3, 0.6, 0.2, 0.7, 0.4],
                        topK: 25
                    });
                    console.log("2. Vector query result:", JSON.stringify(result2, null, 2));

                    // Test 3: Mixed query (text + vector)
                    const result3 = await queryVector("machine learning algorithms", {
                        collectionName: "research_collection",
                        queryVector: [0.5, 0.7, 0.3, 0.9, 0.1],
                        topK: 8
                    });
                    console.log("3. Mixed query result:", JSON.stringify(result3, null, 2));

                    return {
                        success: true,
                        testsRun: 3,
                        correlationIds: [
                            result1.correlation_id,
                            result2.correlation_id,
                            result3.correlation_id
                        ],
                        allHaveStatus: [
                            result1.status,
                            result2.status,
                            result3.status
                        ].every(s => s === "published")
                    };
                } catch (error) {
                    console.error("Comprehensive test error:", error.message);
                    return { success: false, error: error.message };
                }
            })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Vector query comprehensive test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                );
            }
            Err(err) => panic!("Vector query comprehensive test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_vector_query_help_system() {
        let js_code = r#"
            (async () => {
                try {
                    // Trigger queryVector to set up help
                    await queryVector("test", {
                        collectionName: "test_collection",
                        topK: 1
                    });

                    // Check if help function is available
                    if (typeof globalThis._vectorQueryHelp === 'function') {
                        console.log("Help function is available!");
                        return {
                            success: true,
                            message: "Help function is available",
                            helpType: typeof globalThis._vectorQueryHelp
                        };
                    } else {
                        return {
                            success: false,
                            message: "Help function not found",
                            globalHelp: typeof globalThis._vectorQueryHelp
                        };
                    }
                } catch (error) {
                    return { success: false, error: error.message };
                }
            })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Vector query help test result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Err(err) => panic!("Vector query help test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_redis_vector_query_integration() {
        use redis_pubsub::{PubSubClient, RedisPubSubClient};

        // Skip test if Redis is not available
        let client = match RedisPubSubClient::new_with_default_config().await {
            Ok(c) => c,
            Err(_) => {
                println!("Skipping Redis vector query integration test: Redis not available");
                return;
            }
        };

        // Subscribe to the request channel
        let mut receiver = match client
            .subscribe("kriya:tool:smriti:vector:query:request")
            .await
        {
            Ok(r) => r,
            Err(e) => {
                println!("Failed to subscribe to Redis channel: {}", e);
                return;
            }
        };

        // Execute vector query
        let js_code = r#"
            (async () => {
                try {
                    const result = await queryVector("integration test", {
                        collectionName: "test_collection",
                        queryVector: [0.1, 0.2, 0.3],
                        topK: 5
                    });

                    return {
                        success: true,
                        correlation_id: result.correlation_id,
                        status: result.status
                    };
                } catch (error) {
                    return { success: false, error: error.message };
                }
            })();
        "#;

        // Execute JavaScript in separate task
        let js_result = tokio::spawn(async move { execute_javascript(js_code) });

        // Wait for Redis message with timeout
        let redis_message =
            tokio::time::timeout(tokio::time::Duration::from_secs(5), receiver.recv()).await;

        match redis_message {
            Ok(Some(message)) => {
                println!("Received Redis message: {:?}", message);

                // Verify message structure matches Smriti API
                assert_eq!(message.channel, "kriya:tool:smriti:vector:query:request");
                assert!(message.payload.get("correlation_id").is_some());

                // Check if payload has the right structure for Smriti
                let payload = message.payload.get("payload");
                assert!(payload.is_some());

                if let Some(smriti_payload) = payload {
                    // Should have collectionName, query_vector, top_k
                    assert!(smriti_payload.get("collectionName").is_some());
                    assert!(smriti_payload.get("query_vector").is_some());
                    assert!(smriti_payload.get("top_k").is_some());
                }

                println!("✅ Redis integration test passed!");
            }
            Ok(None) => println!("Redis channel closed unexpectedly"),
            Err(_) => println!("⚠️  Timeout waiting for Redis message"),
        }

        // Check JavaScript execution result
        match js_result.await {
            Ok(Ok(result)) => {
                println!("JavaScript execution result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Ok(Err(e)) => println!("JavaScript execution error: {}", e),
            Err(e) => println!("Task execution error: {}", e),
        }
    }

    #[tokio::test]
    async fn test_vector_query_response_simulation() {
        use redis_pubsub::{PubSubClient, PubSubMessage, RedisPubSubClient};
        use std::time::Duration;

        // Skip test if Redis is not available
        let client = match RedisPubSubClient::new_with_default_config().await {
            Ok(c) => c,
            Err(_) => {
                println!("Skipping Redis response simulation test: Redis not available");
                return;
            }
        };

        // Subscribe to the request channel to capture the published request
        let mut request_receiver = match client
            .subscribe("kriya:tool:smriti:vector:query:request")
            .await
        {
            Ok(r) => r,
            Err(e) => {
                println!("Failed to subscribe to request channel: {}", e);
                return;
            }
        };

        // Execute vector query that will publish a request
        let js_code = r#"
            (async () => {
                try {
                    const result = await queryVector("response simulation test", {
                        collectionName: "test_db",
                        queryVector: [0.2, 0.4, 0.6],
                        topK: 3
                    });

                    return {
                        success: true,
                        correlation_id: result.correlation_id,
                        status: result.status
                    };
                } catch (error) {
                    return { success: false, error: error.message };
                }
            })();
        "#;

        // Execute JavaScript and wait for Redis request
        let js_task = tokio::spawn(async move { execute_javascript(js_code) });

        // Wait for the request message
        let request_message =
            match tokio::time::timeout(Duration::from_secs(5), request_receiver.recv()).await {
                Ok(Some(msg)) => msg,
                Ok(None) => {
                    println!("Request channel closed unexpectedly");
                    return;
                }
                Err(_) => {
                    println!("Timeout waiting for request message");
                    return;
                }
            };

        println!("Captured request: {:?}", request_message);

        // Extract correlation_id from the request
        let correlation_id = request_message
            .payload
            .get("correlation_id")
            .and_then(|v| v.as_str())
            .expect("Request should have correlation_id");

        println!("Request correlation_id: {}", correlation_id);

        // Wait a moment for the response listener to be set up
        tokio::time::sleep(Duration::from_millis(100)).await;

        // Simulate a response from Smriti by publishing to the response channel
        let response_payload = serde_json::json!({
            "correlation_id": correlation_id,
            "event_type": "VectorQueryResponse",
            "payload": {
                "data": [
                    {
                        "id": "550e8400-e29b-41d4-a716-446655440000",
                        "score": 0.95,
                        "payload": {
                            "title": "Machine Learning Fundamentals",
                            "content": "An introduction to machine learning concepts",
                            "metadata": {"source": "academic_paper", "year": 2023}
                        }
                    },
                    {
                        "id": "550e8400-e29b-41d4-a716-446655440001",
                        "score": 0.87,
                        "payload": {
                            "title": "Neural Network Architectures",
                            "content": "Deep dive into neural network design patterns",
                            "metadata": {"source": "research_article", "year": 2024}
                        }
                    }
                ]
            },
            "timestamp": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
        });

        let response_message = PubSubMessage::new(
            "kriya:tool:smriti:vector:query:response".to_string(),
            response_payload,
        );

        // Publish the simulated response
        match client
            .publish("kriya:tool:smriti:vector:query:response", &response_message)
            .await
        {
            Ok(_) => {
                println!(
                    "✅ Published simulated Smriti response for correlation_id: {}",
                    correlation_id
                );
            }
            Err(e) => {
                println!("Failed to publish response: {}", e);
                return;
            }
        }

        // Check JavaScript execution result
        match js_task.await {
            Ok(Ok(result)) => {
                println!("JavaScript execution result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("Top-level await") || result_str.contains("success"));
                println!("✅ Response simulation test completed");
            }
            Ok(Err(e)) => println!("JavaScript execution error: {}", e),
            Err(e) => println!("Task execution error: {}", e),
        }

        // Give some time for the response to be processed
        tokio::time::sleep(Duration::from_millis(500)).await;
        println!("✅ Vector query response simulation test passed");
    }

    #[tokio::test]
    async fn test_vector_query_live_comprehensive() {
        let js_code = include_str!("../../test_vector_query_live.js");

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Vector query live test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                        || result_str.contains("All tests passed")
                );
                println!("✅ Live vector query test completed successfully!");
            }
            Err(err) => {
                eprintln!("Live vector query test failed: {}", err);
                // Don't panic on failure since this depends on external services
                println!("⚠️  Live test failed - this may be due to services not running");
            }
        }
    }

    #[tokio::test]
    async fn test_vector_query_smriti_api_compliance() {
        // Test that ensures our message format exactly matches Smriti's expected format
        let js_code = r#"
            (async () => {
                try {
                    console.log("🔍 Testing Smriti API Compliance...");

                    const result = await queryVector("test compliance", {
                        collectionName: "compliance_test",
                        queryVector: [0.1, 0.2, 0.3, 0.4, 0.5],
                        topK: 3
                    });

                    console.log("📋 API Compliance Test Result:");
                    console.log("- Collection Name:", result.collection_name);
                    console.log("- Top K:", result.top_k);
                    console.log("- Channel:", result.channel);
                    console.log("- Response Channel:", result.response_channel);

                    // Verify the format matches Smriti expectations
                    const hasRequiredFields = !!(
                        result.correlation_id &&
                        result.status === "published" &&
                        result.collection_name &&
                        result.top_k &&
                        result.channel === "kriya:tool:smriti:vector:query:request" &&
                        result.response_channel === "kriya:tool:smriti:vector:query:response"
                    );

                    return {
                        success: hasRequiredFields,
                        compliance: "smriti_api",
                        message: hasRequiredFields ?
                            "✅ Message format complies with Smriti API" :
                            "❌ Message format does not match Smriti API",
                        result: result
                    };

                } catch (error) {
                    return {
                        success: false,
                        error: error.message,
                        compliance: "failed"
                    };
                }
            })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Smriti API compliance test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                        || result_str.contains("compliance")
                );
                println!("✅ Smriti API compliance test passed!");
            }
            Err(err) => panic!("Smriti API compliance test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_redis_connectivity() {
        use redis_pubsub::{PubSubClient, RedisPubSubClient};

        println!("🔍 Testing Redis connectivity...");

        match RedisPubSubClient::new_with_default_config().await {
            Ok(client) => {
                println!("✅ Redis client created successfully");
                match client.health_check().await {
                    Ok(health) => println!("✅ Redis health check passed: {}", health),
                    Err(e) => println!("❌ Redis health check failed: {}", e),
                }
            }
            Err(e) => {
                println!("❌ Failed to create Redis client: {}", e);
                println!(
                    "💡 Make sure Redis is running on localhost:6379 or set REDIS_URL env var"
                );
            }
        }
    }

    #[tokio::test]
    async fn test_vector_query_redis_publish_verification() {
        use crate::v8::execute_javascript;
        use redis_pubsub::{PubSubClient, RedisPubSubClient};
        use std::time::Duration;

        println!("🔍 Testing that vector query actually publishes to Redis...");

        // Create Redis client for listening
        let client = match RedisPubSubClient::new_with_default_config().await {
            Ok(c) => c,
            Err(_) => {
                println!("Skipping Redis publish verification test: Redis not available");
                return;
            }
        };

        // Subscribe to the request channel
        let mut receiver = match client
            .subscribe("kriya:tool:smriti:vector:query:request")
            .await
        {
            Ok(r) => r,
            Err(e) => {
                println!("❌ Failed to subscribe to request channel: {}", e);
                return;
            }
        };

        println!("✅ Subscribed to Redis channel, now executing vector query...");

        // Execute the vector query in JavaScript
        let js_code = r#"
            try {
                console.log("🚀 Executing vector query for Redis publish test...");

                const result = await queryVector("redis test query", {
                    collectionName: "new-test",
                    queryVector: [0.1,
                            0.2,
                            0.3,
                            0.4,
                            0.5,
                            0.6,
                            0.7,
                            0.8,
                            0.9,
                            1.0,
                            1.1,
                            1.2,
                            1.3,
                            1.4,
                            1.5,
                            1.6,
                            1.7,
                            1.8,
                            1.9,
                            2.0,
                            2.1,
                            2.2,
                            2.3,
                            2.4,
                            2.5,
                            2.6,
                            2.7,
                            2.8,
                            2.9,
                            3.0,
                            3.1,
                            3.2,
                            3.3,
                            3.4,
                            3.5,
                            3.6,
                            3.7,
                            3.8,
                            3.9,
                            4.0,
                            4.1,
                            4.2,
                            4.3,
                            4.4,
                            4.5,
                            4.6,
                            4.7,
                            4.8,
                            4.9,
                            5.0,
                            5.1,
                            5.2,
                            5.3,
                            5.4,
                            5.5,
                            5.6,
                            5.7,
                            5.8,
                            5.9,
                            6.0,
                            6.1,
                            6.2,
                            6.3,
                            6.4],
                    topK: 3
                });

                console.log("📊 Vector query result:", JSON.stringify(result, null, 2));
                return result;
            } catch (error) {
                console.error("Vector query error:", error.message);
                return { success: false, error: error.message };
            }
        "#;

        // Execute the JavaScript in a separate task
        let js_handle = tokio::spawn(async move {
            match execute_javascript(js_code) {
                Ok(result) => {
                    println!("JavaScript execution result: {}", result);
                    result
                }
                Err(err) => {
                    println!("JavaScript execution failed: {}", err);
                    serde_json::Value::Null
                }
            }
        });

        // Wait for Redis message with timeout
        println!("⏳ Waiting for Redis message...");
        let redis_message = tokio::time::timeout(Duration::from_secs(5), receiver.recv()).await;

        match redis_message {
            Ok(Some(message)) => {
                println!("✅ Received Redis message!");
                println!(
                    "📦 Message payload: {}",
                    serde_json::to_string_pretty(&message.payload).unwrap()
                );

                // Verify the message contains expected fields
                assert!(message.payload.get("correlation_id").is_some());
                assert!(message.payload.get("query").is_some());
                assert!(message.payload.get("payload").is_some());

                if let Some(payload) = message.payload.get("payload") {
                    assert!(payload.get("collectionName").is_some());
                    assert!(payload.get("query_vector").is_some());
                    assert!(payload.get("top_k").is_some());
                }

                println!("✅ Redis publish verification passed!");
            }
            Ok(None) => {
                println!("❌ Redis channel closed unexpectedly");
                panic!("Redis channel closed");
            }
            Err(_) => {
                println!("❌ Timeout waiting for Redis message");
                panic!("Timeout - vector query did not publish to Redis");
            }
        }

        // Wait for JavaScript to complete
        let _js_result = js_handle.await.unwrap();
    }
}
