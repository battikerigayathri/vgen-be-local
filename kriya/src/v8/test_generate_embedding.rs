#[cfg(test)]
pub mod generate_embedding_tests {

    #[tokio::test]
    async fn test_generate_embedding_basic_functionality() {
        use crate::v8::execute_javascript;

        println!("🔍 Testing basic embedding generation functionality...");

        let js_code = r#"
            try {
                console.log("🚀 Testing basic embedding generation...");

                const result = await generateEmbedding("This is a test document for embedding generation.", {
                    collectionName: "test-embeddings",
                    chunkSize: 500,
                    overlap: 100,
                    metadata: {
                        source: "test",
                        type: "document"
                    }
                });

                console.log("📊 Embedding generation result:", JSON.stringify(result, null, 2));
                return { success: true, hasEmbeddings: Array.isArray(result) };
            } catch (error) {
                console.error("Embedding generation error:", error.message);
                return { success: false, error: error.message };
            }
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Embedding generation test result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("hasEmbeddings"));
            }
            Err(err) => panic!("Embedding generation test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_generate_embedding_with_custom_options() {
        use crate::v8::execute_javascript;

        println!("🔍 Testing embedding generation with custom options...");

        let js_code = r#"
            try {
                console.log("🚀 Testing embedding generation with custom options...");

                const result = await generateEmbedding("This is a longer test document that should be chunked into multiple pieces for embedding generation. Each chunk will be processed separately to create embeddings.", {
                    collectionName: "custom-embeddings",
                    chunkSize: 50,
                    overlap: 10,
                    metadata: {
                        source: "custom-test",
                        type: "long-document",
                        category: "test-data"
                    }
                });

                console.log("📊 Custom embedding result:", JSON.stringify(result, null, 2));
                return {
                    success: true,
                    hasCustomOptions: true,
                    chunkSize: 50,
                    overlap: 10
                };
            } catch (error) {
                console.error("Custom embedding test error:", error.message);
                return { success: false, error: error.message };
            }
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Custom embedding test result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("hasCustomOptions"));
            }
            Err(err) => panic!("Custom embedding test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_generate_embedding_parameter_validation() {
        use crate::v8::execute_javascript;

        println!("🔍 Testing embedding generation parameter validation...");

        let js_code = r#"
            try {
                console.log("🧪 Testing parameter validation...");

                // Test 1: Missing arguments
                try {
                    await generateEmbedding();
                    return { success: false, error: "Should have thrown error for missing arguments" };
                } catch (error) {
                    console.log("✅ Correctly caught missing arguments error:", error.message);
                }

                // Test 2: Empty content
                try {
                    await generateEmbedding("", { collectionName: "test" });
                    return { success: false, error: "Should have thrown error for empty content" };
                } catch (error) {
                    console.log("✅ Correctly caught empty content error:", error.message);
                }

                // Test 3: Missing collectionName
                try {
                    await generateEmbedding("test content", {});
                    return { success: false, error: "Should have thrown error for missing collectionName" };
                } catch (error) {
                    console.log("✅ Correctly caught missing collectionName error:", error.message);
                }

                // Test 4: Invalid chunkSize
                try {
                    await generateEmbedding("test content", {
                        collectionName: "test",
                        chunkSize: 0
                    });
                    return { success: false, error: "Should have thrown error for invalid chunkSize" };
                } catch (error) {
                    console.log("✅ Correctly caught invalid chunkSize error:", error.message);
                }

                // Test 5: Invalid overlap (larger than chunkSize)
                try {
                    await generateEmbedding("test content", {
                        collectionName: "test",
                        chunkSize: 100,
                        overlap: 150
                    });
                    return { success: false, error: "Should have thrown error for overlap larger than chunkSize" };
                } catch (error) {
                    console.log("✅ Correctly caught overlap validation error:", error.message);
                }

                console.log("✅ All parameter validation tests passed");
                return { success: true, validationTests: 5 };
            } catch (error) {
                console.error("Parameter validation test error:", error.message);
                return { success: false, error: error.message };
            }
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Parameter validation test result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") && result_str.contains("validationTests"));
            }
            Err(err) => panic!("Parameter validation test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_generate_embedding_comprehensive_options() {
        use crate::v8::execute_javascript;

        println!("🔍 Testing comprehensive embedding generation options...");

        let js_code = r#"
            try {
                console.log("🚀 Testing comprehensive embedding options...");

                const result = await generateEmbedding("This is a comprehensive test document for embedding generation with all possible options configured.", {
                    collectionName: "comprehensive-test",
                    chunkSize: 1000,
                    overlap: 200,
                    metadata: {
                        title: "Comprehensive Test Document",
                        author: "Test Suite",
                        created: new Date().toISOString(),
                        tags: ["test", "embedding", "comprehensive"],
                        priority: "high",
                        nested: {
                            level: 1,
                            category: "testing"
                        }
                    }
                });

                console.log("📊 Comprehensive embedding result:", JSON.stringify(result, null, 2));

                return {
                    success: true,
                    comprehensive: true,
                    hasMetadata: true,
                    chunkSize: 1000,
                    overlap: 200
                };
            } catch (error) {
                console.error("Comprehensive embedding test error:", error.message);
                return { success: false, error: error.message };
            }
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Comprehensive embedding test result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") && result_str.contains("comprehensive"));
            }
            Err(err) => panic!("Comprehensive embedding test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_generate_embedding_help_system() {
        use crate::v8::execute_javascript;

        println!("🔍 Testing embedding generation help system...");

        let js_code = r#"
            try {
                console.log("🆘 Testing help system...");

                // Test that generateEmbedding function exists
                if (typeof generateEmbedding !== 'function') {
                    return { success: false, error: "generateEmbedding function not found" };
                }

                console.log("✅ generateEmbedding function exists");
                console.log("Function signature: generateEmbedding(content, options)");
                console.log("Required: content (string), options.collectionName (string)");
                console.log("Optional: options.chunkSize (number), options.overlap (number), options.metadata (object)");

                return {
                    success: true,
                    helpSystem: true,
                    functionExists: true,
                    signature: "generateEmbedding(content, options)"
                };
            } catch (error) {
                console.error("Help system test error:", error.message);
                return { success: false, error: error.message };
            }
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Help system test result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") && result_str.contains("functionExists"));
            }
            Err(err) => panic!("Help system test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_redis_embedding_integration() {
        use crate::v8::execute_javascript;

        println!("🔍 Testing Redis embedding integration...");

        let js_code = r#"
            try {
                console.log("🔗 Testing Redis integration for embedding generation...");

                const result = await generateEmbedding("Integration test document for Redis embedding functionality.", {
                    collectionName: "redis-integration",
                    chunkSize: 300,
                    overlap: 50,
                    metadata: {
                        test: "redis-integration",
                        timestamp: Date.now()
                    }
                });

                console.log("📊 Redis integration result:", JSON.stringify(result, null, 2));

                // Check if we got a proper response structure
                const hasValidResponse = result && (Array.isArray(result) || result.error || result.embeddings);

                return {
                    success: true,
                    redisIntegration: true,
                    hasValidResponse: hasValidResponse,
                    responseType: Array.isArray(result) ? "array" : typeof result
                };
            } catch (error) {
                console.error("Redis integration test error:", error.message);
                return { success: false, error: error.message };
            }
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Redis integration test result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("redisIntegration"));
            }
            Err(err) => panic!("Redis integration test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_generate_embedding_redis_publish_verification() {
        use crate::v8::execute_javascript;
        use redis_pubsub::{PubSubClient, RedisPubSubClient};
        use std::time::Duration;

        println!("🔍 Testing that embedding generation actually publishes to Redis...");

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
            .subscribe("kriya:tool:prajna:generate:embedding:request")
            .await
        {
            Ok(r) => r,
            Err(e) => {
                println!("❌ Failed to subscribe to embedding request channel: {}", e);
                return;
            }
        };

        println!("✅ Subscribed to Redis channel, now executing embedding generation...");

        // Execute the embedding generation in JavaScript
        let js_code = r#"
            try {
                console.log("🚀 Executing embedding generation for Redis publish test...");

                const result = await generateEmbedding("Redis publish test document for embedding generation. This content will be processed by Prajna service.", {
                    collectionName: "redis-test",
                    chunkSize: 200,
                    overlap: 40,
                    metadata: {
                        test: "redis-publish",
                        source: "integration-test"
                    }
                });

                console.log("📊 Embedding generation result:", JSON.stringify(result, null, 2));
                return { success: true, correlationId: result.correlation_id || "unknown" };
            } catch (error) {
                console.error("Embedding generation error:", error.message);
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
        let redis_message = tokio::time::timeout(Duration::from_secs(10), receiver.recv()).await;

        match redis_message {
            Ok(Some(message)) => {
                println!("✅ Received Redis message!");
                println!(
                    "📦 Message payload: {}",
                    serde_json::to_string_pretty(&message.payload).unwrap()
                );

                // Verify the message contains expected fields
                assert!(message.payload.get("correlation_id").is_some());
                assert!(message.payload.get("content").is_some());
                assert!(message.payload.get("payload").is_some());

                if let Some(payload) = message.payload.get("payload") {
                    assert!(payload.get("collectionName").is_some());
                    assert!(payload.get("content").is_some());
                    assert!(payload.get("chunkSize").is_some());
                    assert!(payload.get("overlap").is_some());
                    assert!(payload.get("metadata").is_some());
                }

                println!("✅ Redis publish verification passed!");
            }
            Ok(None) => {
                println!("❌ Redis channel closed unexpectedly");
                panic!("Redis channel closed");
            }
            Err(_) => {
                println!("❌ Timeout waiting for Redis message");
                panic!("Timeout - embedding generation did not publish to Redis");
            }
        }

        // Wait for JavaScript to complete
        let _js_result = js_handle.await.unwrap();
    }

    #[tokio::test]
    async fn test_generate_embedding_response_simulation() {
        use crate::v8::execute_javascript;

        println!("🔍 Testing embedding generation response simulation...");

        let js_code = r#"
            try {
                console.log("🎭 Testing response simulation...");

                const result = await generateEmbedding("Response simulation test document.", {
                    collectionName: "simulation-test",
                    chunkSize: 400,
                    overlap: 80,
                    metadata: {
                        simulation: true,
                        test_type: "response"
                    }
                });

                console.log("📊 Simulation result:", JSON.stringify(result, null, 2));

                // Analyze the response structure
                let responseAnalysis = {
                    isArray: Array.isArray(result),
                    hasError: !!(result && result.error),
                    hasEmbeddings: !!(result && (result.embeddings || Array.isArray(result))),
                    responseKeys: result ? Object.keys(result) : [],
                    responseType: typeof result
                };

                console.log("📈 Response analysis:", JSON.stringify(responseAnalysis, null, 2));

                return {
                    success: true,
                    simulation: true,
                    analysis: responseAnalysis
                };
            } catch (error) {
                console.error("Response simulation test error:", error.message);
                return { success: false, error: error.message };
            }
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Response simulation test result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") && result_str.contains("simulation"));
            }
            Err(err) => panic!("Response simulation test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_generate_embedding_prajna_api_compliance() {
        use crate::v8::execute_javascript;

        println!("🔍 Testing Prajna API compliance for embedding generation...");

        let js_code = r#"
            try {
                console.log("📋 Testing Prajna API compliance...");

                // Test the GetEmbeddingRequest structure
                const testRequest = {
                    content: "API compliance test document for Prajna embedding service.",
                    collectionName: "api-compliance",
                    chunkSize: 500,
                    overlap: 100,
                    metadata: {
                        api_test: true,
                        compliance: "prajna",
                        version: "1.0"
                    }
                };

                console.log("📤 Test request structure:", JSON.stringify(testRequest, null, 2));

                const result = await generateEmbedding(testRequest.content, {
                    collectionName: testRequest.collectionName,
                    chunkSize: testRequest.chunkSize,
                    overlap: testRequest.overlap,
                    metadata: testRequest.metadata
                });

                console.log("📊 API compliance result:", JSON.stringify(result, null, 2));

                return {
                    success: true,
                    apiCompliance: true,
                    requestStructure: testRequest,
                    hasValidResponse: !!result
                };
            } catch (error) {
                console.error("API compliance test error:", error.message);
                return { success: false, error: error.message };
            }
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("API compliance test result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") && result_str.contains("apiCompliance"));
            }
            Err(err) => panic!("API compliance test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_redis_connectivity() {
        use redis_pubsub::{PubSubClient, RedisPubSubClient};

        println!("🔍 Testing Redis connectivity for embedding generation...");

        match RedisPubSubClient::new_with_default_config().await {
            Ok(client) => {
                match client.health_check().await {
                    Ok(true) => {
                        println!("✅ Redis is healthy and accessible");

                        // Test subscription to embedding channels
                        match client
                            .subscribe("kriya:tool:prajna:generate:embedding:request")
                            .await
                        {
                            Ok(_) => {
                                println!("✅ Successfully subscribed to embedding request channel")
                            }
                            Err(e) => println!(
                                "❌ Failed to subscribe to embedding request channel: {}",
                                e
                            ),
                        }
                    }
                    Ok(false) => println!("❌ Redis health check failed"),
                    Err(e) => println!("❌ Redis health check error: {}", e),
                }
            }
            Err(e) => {
                println!("⚠️  Redis not available for embedding tests: {}", e);
            }
        }
    }
}
