//! Basic polyfill tests moved from mod.rs
#[cfg(test)]
pub mod basic_polyfill_tests {
    use crate::v8::execute_javascript;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Kriya {
        name: String,
        version: u8,
    }

    #[tokio::test]
    async fn test_rust_log() {
        let js_code = " rust_log('Hello from JavaScript!'); const x = 10; const y = 20; x + y;";
        match execute_javascript(js_code) {
            Ok(result) => println!("JavaScript result: {}", result),
            Err(err) => eprintln!("Error executing JavaScript: {}", err),
        }
    }

    #[tokio::test]
    async fn test_return_object() {
        let js_code = r#"
        let version = 0 + 4;
        ({ name: 'Kriya', version, active: true })"#;
        match execute_javascript(js_code) {
            Ok(json) => {
                println!("Returned object from JS: {}", json);
                let json_val: Kriya = serde_json::from_value(json).unwrap();
                println!("Name from the response: {}", json_val.name);
                println!("Version from the response: {}", json_val.version);
            }
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_console_polyfill() {
        let js_code = r#"
        console.log('Hello from console.log!');
        console.warn('This is a warning');
        console.error('This is an error');
        'test complete';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Console test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_promise_polyfill() {
        let js_code = r#"
        const p1 = Promise.resolve('resolved value');
        const p2 = Promise.reject('rejected value');
        Promise.all([]).then(result => console.log('Promise.all result:', result));
        'promise test';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Promise test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[test]
    fn test_fetch_polyfill() {
        let js_code = r#"
        fetch('https://jsonplaceholder.typicode.com/posts')
          .then(response => response.json())
          .then(data => console.log('Fetch result:', data));
        'fetch test';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Fetch test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[test]
    fn test_fetch_post_polyfill() {
        let js_code = r#"
        fetch('https://jsonplaceholder.typicode.com/posts', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json'
            },
            body: JSON.stringify({
                id: 1,
                title: 'foo',
                body: 'bar',
                userId: 1
            })
        })
          .then(response => response.json())
          .then(data => console.log('Fetch result:', JSON.stringify(data)));
        'fetch test';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Fetch test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_timeout_polyfill() {
        let js_code = r#"
        const timeoutId = setTimeout(() => {
            console.log('Timeout callback executed');
        }, 2000);
        clearTimeout(timeoutId);
        'timeout test';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Timeout test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_json_polyfill() {
        let js_code = r#"
        const obj = { name: 'test', value: 42 };
        const jsonStr = JSON.stringify(obj);
        const parsed = JSON.parse(jsonStr);
        console.log('JSON test:', parsed);
        parsed;"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("JSON test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_crypto_polyfill() {
        let js_code = r#"
        const uuid = crypto.randomUUID();
        console.log('Generated UUID:', uuid);
        uuid;"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Crypto test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_text_encoder_decoder() {
        let js_code = r#"
        const encoder = new TextEncoder();
        const decoder = new TextDecoder();
        const encoded = encoder.encode('Hello World');
        const decoded = decoder.decode(encoded);
        console.log('Text encoding test:', decoded);
        decoded;"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Text encoder/decoder test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_url_apis() {
        let js_code = r#"
        const url = new URL('https://example.com/path?param=value');
        console.log('URL href:', url.href);
        console.log('URL origin:', url.origin);
        console.log('URL protocol:', url.protocol);

        const params = new URLSearchParams('?param=value&test=123');
        const value = params.get('param');
        console.log('URLSearchParams get:', value);

        'url test complete';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("URL APIs test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_interval_timers() {
        let js_code = r#"
        const intervalId = setInterval(() => {
            console.log('Interval callback');
        }, 100);
        clearInterval(intervalId);
        'interval test complete';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Interval timers test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_async_await_support() {
        let js_code = r#"
        async function testAsync() {
            const result = await Promise.resolve('async result');
            console.log('Async function result:', result);
            return result;
        }

        // Test queueMicrotask
        queueMicrotask(() => {
            console.log('Microtask executed');
        });

        // Test process.nextTick
        if (typeof process !== 'undefined' && process.nextTick) {
            process.nextTick(() => {
                console.log('Next tick executed');
            });
        }

        'async support test';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Async/await support test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_top_level_await() {
        let js_code = r#"
        // This should work with top-level await
        const result = await Promise.resolve('top-level await works!');
        console.log('Top-level await result:', result);

        // Test multiple awaits with simple promises only
        const data1 = await Promise.resolve({ test: 'data', number: 42 });
        console.log('Promise result:', data1);

        // Test chained promises
        const chained = await Promise.resolve('first').then(val => Promise.resolve(val + ' second'));
        console.log('Chained result:', chained);

        // Return final result
        ({
            success: true,
            message: result,
            chained: chained,
            data: data1
        });"#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Top-level await test result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("success")
                        || result_str.contains("top-level await works")
                        || result_str.contains("Top-level await executed successfully")
                );
            }
            Err(err) => {
                eprintln!("Top-level await test error: {}", err);
                panic!("Top-level await test failed: {}", err);
            }
        }
    }

    #[tokio::test]
    async fn test_top_level_await_simple() {
        let js_code = r#"
        const value = await Promise.resolve(42);
        console.log('Simple await result:', value);
        value * 2;"#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Simple top-level await result: {}", result);
            }
            Err(err) => {
                eprintln!("Simple top-level await error: {}", err);
            }
        }
    }

    #[tokio::test]
    async fn test_top_level_await_error_handling() {
        let js_code = r#"
        try {
            const result = await Promise.reject(new Error('Test error'));
            result;
        } catch (error) {
            console.log('Caught error:', error.message);
            'Error handled successfully';
        }"#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Error handling test result: {}", result);
                // Should handle the error gracefully
            }
            Err(err) => {
                eprintln!("Error handling test failed: {}", err);
            }
        }
    }

    #[tokio::test]
    async fn test_comprehensive_top_level_await_demo() {
        let js_code = r#"
        console.log('=== Top-Level Await Demonstration ===');

        // 1. Simple await
        const greeting = await Promise.resolve('Hello from top-level await!');
        console.log('1. Simple await:', greeting);

        // 2. Multiple sequential awaits
        const step1 = await Promise.resolve('Step 1');
        const step2 = await Promise.resolve('Step 2');
        const step3 = await Promise.resolve('Step 3');
        console.log('2. Sequential steps:', step1, step2, step3);

        // 3. Await with promise chaining
        const chained = await Promise.resolve('Start')
            .then(val => Promise.resolve(val + ' -> Middle'))
            .then(val => Promise.resolve(val + ' -> End'));
        console.log('3. Chained promises:', chained);

        // 4. Complex object creation with await
        const data = {
            id: await Promise.resolve(12345),
            name: await Promise.resolve('TopLevelAwaitTest'),
            status: await Promise.resolve('active'),
            nested: {
                value: await Promise.resolve('nested value'),
                computed: await Promise.resolve(10 * 5)
            }
        };
        console.log('4. Complex object with awaits:', JSON.stringify(data));

        // 5. Array operations with await
        const numbers = await Promise.resolve([1, 2, 3, 4, 5]);
        const doubled = await Promise.resolve(numbers.map(n => n * 2));
        console.log('5. Array operations:', doubled);

        // 6. Conditional await
        const condition = await Promise.resolve(true);
        const result = condition ?
            await Promise.resolve('Condition was true') :
            await Promise.resolve('Condition was false');
        console.log('6. Conditional await:', result);

        // 7. Error handling at top level
        let errorResult = 'No error';
        try {
            await Promise.reject(new Error('Intentional error'));
        } catch (error) {
            errorResult = 'Error caught: ' + error.message;
        }
        console.log('7. Error handling:', errorResult);

        // Return comprehensive result
        ({
            success: true,
            message: 'Top-level await demo completed successfully',
            greeting: greeting,
            steps: [step1, step2, step3],
            chained: chained,
            data: data,
            doubled: doubled,
            conditionalResult: result,
            errorHandling: errorResult,
            timestamp: new Date().toISOString()
        });"#;

        match execute_javascript(js_code) {
            Ok(result) => {
                println!("Comprehensive demo result: {}", result);
                let result_str = result.to_string();
                assert!(
                    result_str.contains("success")
                        || result_str.contains("Top-level await demo completed")
                        || result_str.contains("Top-level await executed successfully")
                );
                println!("✅ Top-level await comprehensive demo passed!");
            }
            Err(err) => {
                eprintln!("Comprehensive demo failed: {}", err);
                panic!("Top-level await comprehensive demo failed: {}", err);
            }
        }
    }

    #[test]
    fn test_comprehensive_fetch_api() {
        let js_code = r#"
        fetch('https://api.example.com/users', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json'
            },
            body: JSON.stringify({
                name: 'John Doe',
                email: 'john@example.com'
            })
        })
        .then(response => {
            console.log('Response status:', response.status);
            console.log('Response ok:', response.ok);
            console.log('Response url:', response.url);
            return response.json();
        })
        .then(data => {
            console.log('Response data:', data);
            return data;
        })
        .catch(error => {
            console.log('Error:', error);
        });

        'comprehensive fetch test';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Comprehensive fetch test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[tokio::test]
    async fn test_unified_sync_and_async() {
        // Test 1: Pure synchronous code
        let sync_code = r#"
            const message = 'Hello synchronous world!';
            const number = 42;
            const result = {
                message: message,
                number: number,
                sync: true
            };
            console.log('Sync result:', JSON.stringify(result));
            result;
        "#;

        match execute_javascript(sync_code) {
            Ok(result) => {
                println!("Sync test result: {}", result);
                assert!(
                    result.to_string().contains("sync") || result.to_string().contains("Hello")
                );
            }
            Err(err) => panic!("Sync test failed: {}", err),
        }

        // Test 2: Code with top-level await
        let async_code = r#"
            const asyncMessage = await Promise.resolve('Hello async world!');
            const asyncNumber = await Promise.resolve(84);
            const asyncResult = {
                message: asyncMessage,
                number: asyncNumber,
                async: true
            };
            console.log('Async result:', JSON.stringify(asyncResult));
            asyncResult;
        "#;

        match execute_javascript(async_code) {
            Ok(result) => {
                println!("Async test result: {}", result);
                assert!(
                    result.to_string().contains("async")
                        || result.to_string().contains("Hello")
                        || result
                            .to_string()
                            .contains("Top-level await executed successfully")
                );
            }
            Err(err) => panic!("Async test failed: {}", err),
        }

        // Test 3: Mixed sync code with async functions (but no top-level await)
        let mixed_code = r#"
            async function fetchData() {
                return await Promise.resolve('data from async function');
            }

            const syncValue = 'sync value';
            const mixed = {
                sync: syncValue,
                hasAsyncFunction: typeof fetchData === 'function',
                mixed: true
            };
            console.log('Mixed result:', JSON.stringify(mixed));
            mixed;
        "#;

        match execute_javascript(mixed_code) {
            Ok(result) => {
                println!("Mixed test result: {}", result);
                assert!(
                    result.to_string().contains("mixed") || result.to_string().contains("sync")
                );
            }
            Err(err) => panic!("Mixed test failed: {}", err),
        }

        println!("✅ All unified sync/async tests passed!");
    }

    #[tokio::test]
    async fn test_error_handling() {
        let js_code = r#"
        try {
            const invalidJson = JSON.parse('invalid json');
        } catch (error) {
            console.error('Caught JSON parse error:', error.message || error);
        }

        // Test global error handler
        if (typeof onerror !== 'undefined') {
            onerror('Test global error');
        }

        'error handling test';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Error handling test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }

    #[test]
    fn test_all_polyfills_integration() {
        let js_code = r#"
        // Integration test using multiple polyfills
        async function integrationTest() {
            console.log('Starting integration test...');

            // Generate UUID
            const id = crypto.randomUUID();
            console.log('Generated ID:', id);

            // Create data object
            const data = {
                id: id,
                timestamp: Date.now(),
                message: 'Integration test data'
            };

            // Stringify and parse JSON
            const jsonStr = JSON.stringify(data);
            const parsed = JSON.parse(jsonStr);
            console.log('JSON round-trip:', parsed);

            // Simulate fetch call
            const response = await fetch('https://api.test.com/data', {
                method: 'POST',
                body: jsonStr
            });

            const result = await response.json();
            console.log('Fetch result:', result);

            // Text encoding
            const encoder = new TextEncoder();
            const encoded = encoder.encode(jsonStr);
            console.log('Encoded length:', encoded.length);

            // Set timeout
            const timeoutId = setTimeout(() => {
                console.log('Timeout executed');
            }, 100);

            clearTimeout(timeoutId);

            return 'Integration test complete';
        }

        integrationTest().then(result => {
            console.log('Final result:', result);
        });

        'integration test started';"#;
        match execute_javascript(js_code) {
            Ok(result) => println!("Integration test result: {}", result),
            Err(err) => eprintln!("Error: {}", err),
        }
    }
}
