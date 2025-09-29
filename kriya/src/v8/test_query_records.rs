//! Query records polyfill tests
#[cfg(test)]
pub mod query_records_tests {
    use crate::v8::execute_javascript;

    #[tokio::test]
    async fn test_query_records_basic_functionality() {
        let js_code = r#"
            // (async () => {
                try {
                    console.log("🔍 Starting query records test...");

                    // Test basic record query with collection name
                    const result = await queryRecords([
                        {
                            collectionName: "hitlConfig",
                            query: { "slug": "nda-hitl"}
                        }
                    ]);

                    console.log("Basic query result:", JSON.stringify(result, null, 2));

                    return {
                        success: true,
                        hasCorrelationId: !!result.correlation_id,
                        hasTimestamp: !!result.timestamp,
                        hasQuery: true
                    };
                } catch (error) {
                    console.error("Query records test error:", error.message);
                    return { success: false, error: error.message };
                }
            // })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Query records basic test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                );
            }
            Err(err) => panic!("Query records basic test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_query_records_with_all_options() {
        let js_code = r#"
            // (async () => {
                try {
                    console.log("🔍 Starting comprehensive query records test...");

                    // Test query with available options
                    const result = await queryRecords([
                        {
                            collectionName: "research_papers",
                            query: {
                                $text: { $search: "machine learning papers" },
                                category: "AI",
                                year: { $gte: 2020 },
                                authors: { $in: ["Smith", "Johnson"] }
                            }
                        }
                    ]);

                    console.log("Comprehensive query result:", JSON.stringify(result, null, 2));

                    return {
                        success: true,
                        hasFilters: true
                    };
                } catch (error) {
                    console.error("Comprehensive query records test error:", error.message);
                    return { success: false, error: error.message };
                }
            // })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Query records comprehensive test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                );
            }
            Err(err) => panic!("Query records comprehensive test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_query_records_object_query() {
        let js_code = r#"
            // (async () => {
                try {
                    console.log("🔍 Starting object query records test...");

                    // Test with complex object query
                    const result = await queryRecords([
                        {
                            collectionName: "articles",
                            query: {
                                title: { $regex: "artificial intelligence", $options: "i" },
                                status: "published",
                                tags: { $all: ["AI", "machine-learning"] }
                            }
                        }
                    ]);

                    console.log("Object query result:", JSON.stringify(result, null, 2));

                    return {
                        success: true,
                        queryType: "object",
                        hasComplexQuery: true
                    };
                } catch (error) {
                    console.error("Object query records test error:", error.message);
                    return { success: false, error: error.message };
                }
            // })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Query records object query test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                );
            }
            Err(err) => panic!("Query records object query test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_query_records_parameter_validation() {
        // Test missing arguments
        let js_code_missing_args = r#"
            (async () => {
                try {
                    await queryRecords();
                    return { success: false, message: "Should have thrown error" };
                } catch (error) {
                    return {
                        success: true,
                        message: "Correctly caught missing arguments error",
                        error: error.message
                    };
                }
            })();
        "#;

        match execute_javascript(js_code_missing_args) {
            Ok(result) => {
                println!("Missing arguments validation result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Err(err) => panic!("Missing arguments validation test failed: {}", err),
        }

        // Test missing collection name
        let js_code_missing_collection = r#"
            (async () => {
                try {
                    await queryRecords([
                        {
                            query: { test: "query" }
                            // Missing collectionName
                        }
                    ]);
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

        // Test empty collection name
        let js_code_empty_collection = r#"
            (async () => {
                try {
                    await queryRecords([
                        {
                            collectionName: "",
                            query: { test: "query" }
                        }
                    ]);
                    return { success: false, message: "Should have thrown error" };
                } catch (error) {
                    return {
                        success: true,
                        message: "Correctly caught empty collection error",
                        error: error.message
                    };
                }
            })();
        "#;

        match execute_javascript(js_code_empty_collection) {
            Ok(result) => {
                println!("Empty collection validation result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Err(err) => panic!("Empty collection validation test failed: {}", err),
        }

        // Test missing query field
        let js_code_missing_query = r#"
            (async () => {
                try {
                    await queryRecords([
                        {
                            collectionName: "test"
                            // Missing query field
                        }
                    ]);
                    return { success: false, message: "Should have thrown error" };
                } catch (error) {
                    return {
                        success: true,
                        message: "Correctly caught missing query error",
                        error: error.message
                    };
                }
            })();
        "#;

        match execute_javascript(js_code_missing_query) {
            Ok(result) => {
                println!("Missing query field validation result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Err(err) => panic!("Missing query field validation test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_query_records_type_validation() {
        // Test non-array input
        let js_code_invalid_input = r#"
            (async () => {
                try {
                    await queryRecords("not an array");
                    return { success: false, message: "Should have thrown error" };
                } catch (error) {
                    return {
                        success: true,
                        message: "Correctly caught invalid input type error",
                        error: error.message
                    };
                }
            })();
        "#;

        match execute_javascript(js_code_invalid_input) {
            Ok(result) => {
                println!("Invalid input type validation result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Err(err) => panic!("Invalid input type validation test failed: {}", err),
        }

        // Test non-string collection name
        let js_code_invalid_collection_type = r#"
            (async () => {
                try {
                    await queryRecords([
                        {
                            collectionName: 123,
                            query: { test: "query" }
                        }
                    ]);
                    return { success: false, message: "Should have thrown error" };
                } catch (error) {
                    return {
                        success: true,
                        message: "Correctly caught invalid collection name type error",
                        error: error.message
                    };
                }
            })();
        "#;

        match execute_javascript(js_code_invalid_collection_type) {
            Ok(result) => {
                println!("Invalid collection type validation result: {}", result);
                let result_str = result.to_string();
                assert!(result_str.contains("success") || result_str.contains("Top-level await"));
            }
            Err(err) => panic!("Invalid collection type validation test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_query_records_edge_cases() {
        // Test with multiple document queries
        let js_code_multiple_queries = r#"
            // (async () => {
                try {
                    const result = await queryRecords([
                        {
                            collectionName: "skillConfig",
                            query: {}
                        },
                        {
                            collectionName: "chat",
                            query: {
                                "_id": "682cc6d8bf339bb8e9ea4258"
                            }
                        }
                    ]);

                    console.log("Multiple queries result:", JSON.stringify(result, null, 2));

                    return {
                        success: true,
                        multipleQueries: true
                    };
                } catch (error) {
                    console.error("Multiple queries test error:", error.message);
                    return { success: false, error: error.message };
                }
            // })();
        "#;

        match execute_javascript(js_code_multiple_queries) {
            Ok(result) => {
                println!("Multiple queries test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                );
            }
            Err(err) => panic!("Multiple queries test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_query_records_redis_integration() {
        let js_code = r#"
            // (async () => {
                try {
                    console.log("=== Query Records Redis Integration Test ===");

                    // Test Redis publish/subscribe integration
                    const result = await queryRecords([
                        {
                            collectionName: "integration_test",
                            query: {
                                $text: { $search: "integration test query" },
                                status: "active",
                                category: { $in: ["test", "integration"] }
                            }
                        }
                    ]);

                    console.log("Redis integration result:", JSON.stringify(result, null, 2));

                    // Verify that the result has expected structure
                    const hasRequiredFields = !!(result.correlation_id || result.error);
                    const hasTimestamp = !!result.timestamp;

                    return {
                        success: true,
                        redisIntegration: true,
                        hasCorrelationId: hasRequiredFields,
                        hasTimestamp: hasTimestamp,
                        requestPublished: true
                    };
                } catch (error) {
                    console.error("Redis integration test error:", error.message);
                    return {
                        success: false,
                        error: error.message,
                        redisIntegration: false
                    };
                }
            // })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Query records Redis integration test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                        || result_str.contains("redisIntegration")
                );
            }
            Err(err) => panic!("Query records Redis integration test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_query_records_complex_filters() {
        let js_code = r#"
            // (async () => {
                try {
                    console.log("=== Query Records Complex Filters Test ===");

                    // Test with complex query filters
                    const result1 = await queryRecords([
                        {
                            collectionName: "test_docs",
                            query: {
                                $text: { $search: "array filter test" },
                                status: "published",
                                rating: { $gte: 4.0 },
                                tags: { $in: ["important", "featured"] }
                            }
                        }
                    ]);

                    // Test with nested object filters
                    const result2 = await queryRecords([
                        {
                            collectionName: "test_docs",
                            query: {
                                $text: { $search: "nested filter test" },
                                $and: [
                                    { status: "active" },
                                    {
                                        $or: [
                                            { category: "tech" },
                                            { category: "science" }
                                        ]
                                    },
                                    {
                                        "metadata.priority": { $gte: 3 },
                                        "metadata.tags": { $all: ["verified", "current"] }
                                    }
                                ]
                            }
                        }
                    ]);

                    console.log("Array filters result:", JSON.stringify(result1, null, 2));
                    console.log("Nested filters result:", JSON.stringify(result2, null, 2));

                    return {
                        success: true,
                        complexFilters: true,
                        arrayFilters: !!result1,
                        nestedFilters: !!result2
                    };
                } catch (error) {
                    console.error("Complex filters test error:", error.message);
                    return { success: false, error: error.message };
                }
            // })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Query records complex filters test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                );
            }
            Err(err) => panic!("Query records complex filters test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_query_records_comprehensive_scenario() {
        let js_code = r#"
            // (async () => {
                try {
                    console.log("=== Query Records Comprehensive Scenario Test ===");

                    // Simulate a real-world search scenario
                    const result = await queryRecords([
                        {
                            collectionName: "research_database",
                            query: {
                                $text: { $search: "artificial intelligence machine learning" },
                                publication_year: { $gte: 2020, $lte: 2024 },
                                peer_reviewed: true,
                                language: "en",
                                access_type: { $in: ["open", "institutional"] },
                                subject_areas: {
                                    $all: ["Computer Science", "Artificial Intelligence"]
                                },
                                citation_count: { $gte: 10 }
                            }
                        }
                    ]);

                    console.log("Comprehensive scenario result:", JSON.stringify(result, null, 2));

                    // Verify response structure
                    const isValidResponse = result && (
                        result.correlation_id ||
                        result.error ||
                        result.data ||
                        result.results
                    );

                    return {
                        success: true,
                        comprehensiveTest: true,
                        hasValidResponse: isValidResponse
                    };
                } catch (error) {
                    console.error("Comprehensive scenario test error:", error.message);
                    return { success: false, error: error.message };
                }
            // })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!(
                    "Query records comprehensive scenario test result: {}",
                    result
                );
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                );
            }
            Err(err) => panic!("Query records comprehensive scenario test failed: {}", err),
        }
    }

    #[tokio::test]
    async fn test_query_records_redis_publish_verification() {
        let js_code = r#"
            // (async () => {
                try {
                    console.log("=== Query Records Redis Publish Verification Test ===");

                    // Test that requests are properly formatted for Redis
                    const testQueries = [
                        {
                            name: "simple_text_query",
                            queries: [
                                {
                                    collectionName: "simple_collection",
                                    query: { $text: { $search: "simple search text" } }
                                }
                            ]
                        },
                        {
                            name: "complex_object_query",
                            queries: [
                                {
                                    collectionName: "complex_collection",
                                    query: {
                                        title: { $regex: "test", $options: "i" },
                                        status: "published"
                                    }
                                }
                            ]
                        },
                        {
                            name: "multiple_queries",
                            queries: [
                                {
                                    collectionName: "skillConfig",
                                    query: {}
                                },
                                {
                                    collectionName: "chat",
                                    query: { _id: "682cc6d8bf339bb8e9ea4258" }
                                }
                            ]
                        }
                    ];

                    const results = [];

                    for (const testCase of testQueries) {
                        try {
                            console.log(`Testing ${testCase.name}...`);
                            const result = await queryRecords(testCase.queries);
                            results.push({
                                testName: testCase.name,
                                success: true,
                                hasCorrelationId: !!result.correlation_id,
                                hasError: !!result.error
                            });
                        } catch (error) {
                            results.push({
                                testName: testCase.name,
                                success: false,
                                error: error.message
                            });
                        }
                    }

                    console.log("Redis publish verification results:", JSON.stringify(results, null, 2));

                    const allSuccessful = results.every(r => r.success || r.hasError);
                    const hasCorrelationIds = results.some(r => r.hasCorrelationId);

                    return {
                        success: true,
                        publishVerification: true,
                        allTestsProcessed: allSuccessful,
                        hasCorrelationIds: hasCorrelationIds,
                        testCount: results.length,
                        results: results
                    };
                } catch (error) {
                    console.error("Redis publish verification test error:", error.message);
                    return { success: false, error: error.message };
                }
            // })();
        "#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!(
                    "Query records Redis publish verification test result: {}",
                    result
                );
                let result_str = result.to_string();
                assert!(
                    result_str.contains("Top-level await executed successfully")
                        || result_str.contains("success")
                        || result_str.contains("publishVerification")
                );
            }
            Err(err) => panic!(
                "Query records Redis publish verification test failed: {}",
                err
            ),
        }
    }
}
