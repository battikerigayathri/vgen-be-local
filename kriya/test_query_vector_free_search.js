// Test script for queryVectorFreeSearch polyfill with live services
// This script tests the vector free search functionality end-to-end

async function testQueryVectorFreeSearchLive() {
    console.log("🚀 Starting Query Vector Free Search Live Test...");

    try {
        // Test 1: Basic free search query with string
        console.log("\n📊 Test 1: Basic Free Search Query with String");
        const result1 = await queryVectorFreeSearch("research_papers", "machine learning algorithms");

        console.log("✅ Test 1 Result:", JSON.stringify(result1, null, 2));
        console.log("📋 Correlation ID:", result1.correlation_id);
        console.log("📢 Status:", result1.status);

        // Test 2: Different collection with JSON object query
        console.log("\n🔬 Test 2: Scientific Papers Free Search with JSON Object");
        const result2 = await queryVectorFreeSearch("scientific_papers", {
            text: "neural networks deep learning transformer architecture",
            filters: ["AI", "ML", "deep learning"],
            metadata: { category: "research", year: 2023 }
        });

        console.log("✅ Test 2 Result:", JSON.stringify(result2, null, 2));
        console.log("📋 Correlation ID:", result2.correlation_id);

        // Test 3: Medical research collection with complex JSON query
        console.log("\n🏥 Test 3: Medical Research Free Search with Complex JSON");
        const result3 = await queryVectorFreeSearch("medical_research", {
            query: "cardiovascular disease treatment options",
            specializations: ["cardiology", "internal medicine"],
            patientAge: { min: 18, max: 80 },
            includeDrugs: true,
            includeProcedures: true
        });

        console.log("✅ Test 3 Result:", JSON.stringify(result3, null, 2));
        console.log("📋 Correlation ID:", result3.correlation_id);

        // Test 4: Array query
        console.log("\n🔍 Test 4: Array Query");
        const result4 = await queryVectorFreeSearch("documents", ["AI", "machine learning", "artificial intelligence"]);

        console.log("✅ Test 4 Result:", JSON.stringify(result4, null, 2));
        console.log("📋 Correlation ID:", result4.correlation_id);

        // Test 5: Number query
        console.log("\n🔢 Test 5: Number Query");
        const result5 = await queryVectorFreeSearch("numerical_data", 42);

        console.log("✅ Test 5 Result:", JSON.stringify(result5, null, 2));
        console.log("📋 Correlation ID:", result5.correlation_id);

        // Test 6: Boolean query
        console.log("\n✅ Test 6: Boolean Query");
        const result6 = await queryVectorFreeSearch("boolean_data", true);

        console.log("✅ Test 6 Result:", JSON.stringify(result6, null, 2));
        console.log("📋 Correlation ID:", result6.correlation_id);

        console.log("\n🎉 All Free Search Tests Completed Successfully!");

    } catch (error) {
        console.error("❌ Test Error:", error);
        console.error("📚 Error Stack:", error.stack);
        
        // Log additional details if available
        if (error.message) {
            console.error("💬 Error Message:", error.message);
        }
    }
}

// Test error handling
async function testQueryVectorFreeSearchErrors() {
    console.log("\n🧪 Testing Error Handling for Free Search...");

    try {
        // Test missing arguments
        console.log("\n❌ Test: Missing Arguments");
        try {
            await queryVectorFreeSearch("test_collection");
            console.log("❌ Should have thrown error for missing query argument");
        } catch (error) {
            console.log("✅ Correctly caught error for missing query:", error.message);
        }

        // Test empty collection name
        console.log("\n❌ Test: Empty Collection Name");
        try {
            await queryVectorFreeSearch("", "test query");
            console.log("❌ Should have thrown error for empty collection name");
        } catch (error) {
            console.log("✅ Correctly caught error for empty collection name:", error.message);
        }

        // Test null/undefined query
        console.log("\n❌ Test: Null Query");
        try {
            await queryVectorFreeSearch("test_collection", null);
            console.log("❌ Should have thrown error for null query");
        } catch (error) {
            console.log("✅ Correctly caught error for null query:", error.message);
        }

        // Test undefined query
        console.log("\n❌ Test: Undefined Query");
        try {
            await queryVectorFreeSearch("test_collection", undefined);
            console.log("❌ Should have thrown error for undefined query");
        } catch (error) {
            console.log("✅ Correctly caught error for undefined query:", error.message);
        }

        // Test invalid collection name type
        console.log("\n❌ Test: Invalid Collection Name Type");
        try {
            await queryVectorFreeSearch(123, { query: "test" });
            console.log("❌ Should have thrown error for invalid collection name type");
        } catch (error) {
            console.log("✅ Correctly caught error for invalid collection name type:", error.message);
        }

        console.log("\n✅ Error handling tests completed!");

    } catch (error) {
        console.error("❌ Error Handling Test Error:", error);
    }
}

// Performance test
async function testQueryVectorFreeSearchPerformance() {
    console.log("\n⚡ Performance Testing Free Search...");

    const startTime = Date.now();
    
    try {
        // Run multiple queries in parallel with different JSON formats
        const promises = [];
        for (let i = 0; i < 5; i++) {
            const query = {
                text: `test query ${i} performance benchmark`,
                index: i,
                timestamp: Date.now(),
                metadata: { test: true, iteration: i }
            };
            promises.push(
                queryVectorFreeSearch("performance_test", query)
            );
        }

        const results = await Promise.all(promises);
        const endTime = Date.now();
        const duration = endTime - startTime;

        console.log(`⏱️  Completed ${promises.length} queries in ${duration}ms`);
        console.log(`📊 Average time per query: ${duration / promises.length}ms`);
        
        results.forEach((result, index) => {
            console.log(`📋 Query ${index + 1} correlation_id: ${result.correlation_id}`);
        });

    } catch (error) {
        console.error("❌ Performance Test Error:", error);
    }
}

// Main test runner
async function runAllFreeSearchTests() {
    console.log("🌟 Running All Query Vector Free Search Tests");
    console.log("=".repeat(50));

    try {
        // Run main functionality tests
        await testQueryVectorFreeSearchLive();
        
        // Run error handling tests
        await testQueryVectorFreeSearchErrors();
        
        // Run performance tests
        await testQueryVectorFreeSearchPerformance();

        console.log("\n🎊 All Free Search Tests Completed!");
        
    } catch (error) {
        console.error("❌ Test Suite Error:", error);
    }
}

// Run tests
runAllFreeSearchTests();
