use rusty_v8 as v8;
use serde_json;
use std::sync::Once;

mod utils;
pub use utils::*;

#[cfg(test)]
mod test_basic;

#[cfg(test)]
mod test_docx_templates;
#[cfg(test)]
mod test_generate_embedding;
#[cfg(test)]
mod test_hybrid_vector_search;
#[cfg(test)]
mod test_query_records;
#[cfg(test)]
mod test_vector_query;

static V8_INIT: Once = Once::new();

/// Execute JavaScript code with automatic top-level await support
/// This function automatically detects if the code contains 'await' and handles both sync and async code
pub fn execute_javascript(code: &str) -> Result<serde_json::Value, String> {
    let platform = v8::new_default_platform(0, false).make_shared();
    V8_INIT.call_once(|| {
        v8::V8::initialize_platform(platform.clone());
        v8::V8::initialize();
    });

    let isolate = &mut v8::Isolate::new(Default::default());
    let handle_scope = &mut v8::HandleScope::new(isolate);
    let context = v8::Context::new(handle_scope);
    let scope = &mut v8::ContextScope::new(handle_scope, context);

    let global = context.global(scope);

    // Create V8Utils with real HTTP enabled
    let utils = V8Utils::new();

    // Setup all polyfills including real fetch
    utils.setup_polyfills(scope, global);
    utils.setup_global_error_handler(scope, global);
    utils.setup_enhanced_promise_support(scope, global);

    // Check if code contains top-level await (improved pattern matching)
    let has_top_level_await = {
        if !code.contains("await ") {
            false
        } else {
            // Look for common top-level await patterns
            let patterns = [
                "const content = await",
                "const result = await",
                "const data = await",
                "let content = await",
                "let result = await",
                "let data = await",
                "return await",
                "await main()",
                "await test()",
            ];

            // Check if any top-level await pattern exists
            patterns.iter().any(|pattern| code.contains(pattern)) ||
            // Or check for lines that start with await (after whitespace)
            code.lines().any(|line| {
                let trimmed = line.trim();
                trimmed.starts_with("await ") ||
                (trimmed.starts_with("const ") && trimmed.contains(" = await ")) ||
                (trimmed.starts_with("let ") && trimmed.contains(" = await "))
            })
        }
    };

    let final_code = if has_top_level_await {
        // Wrap the user's code in an async IIFE to enable top-level await
        format!(
            r#"
(async function() {{
    try {{
        let __result;
        // Execute the user's code in an async context
        __result = await (async function() {{
            {}
        }})();

        // If result is undefined, return a success indicator
        if (typeof __result === 'undefined') {{
            return {{ __topLevelAwaitSuccess: true }};
        }}

        return __result;
    }} catch (__error) {{
        console.error('Top-level await error:', __error);
        throw __error;
    }}
}})()
"#,
            code
        )
    } else {
        // Use code as-is for synchronous execution
        code.to_string()
    };

    let code_v8 = v8::String::new(scope, &final_code).unwrap();
    let script = match v8::Script::compile(scope, code_v8, None) {
        Some(script) => script,
        None => return Err("Failed to compile JavaScript code".to_string()),
    };

    match script.run(scope) {
        Some(result) => {
            // Check if the result is a promise (from async wrapped code)
            if result.is_object() {
                let obj = result.to_object(scope).unwrap();

                // Check if it's a promise by looking for the 'then' method
                let then_key = v8::String::new(scope, "then").unwrap();
                if obj.has(scope, then_key.into()).unwrap_or(false) && has_top_level_await {
                    // This is a promise from async wrapped code - try to resolve it
                    if let Ok(promise) = v8::Local::<v8::Promise>::try_from(result) {
                        // Wait for promise resolution with multiple attempts
                        let mut attempts = 0;
                        let max_attempts = 50; // Allow up to 5 seconds (50 * 100ms)

                        loop {
                            scope.perform_microtask_checkpoint();

                            match promise.state() {
                                v8::PromiseState::Fulfilled => {
                                    let resolved_value = promise.result(scope);

                                    if resolved_value.is_object() {
                                        let resolved_obj = resolved_value.to_object(scope).unwrap();

                                        // Check if it's our success indicator
                                        let success_key =
                                            v8::String::new(scope, "__topLevelAwaitSuccess")
                                                .unwrap();
                                        if resolved_obj
                                            .has(scope, success_key.into())
                                            .unwrap_or(false)
                                        {
                                            return Ok(serde_json::Value::String(
                                                "Top-level await executed successfully".to_string(),
                                            ));
                                        }

                                        // Regular object, stringify it
                                        let json_str =
                                            v8::json::stringify(scope, resolved_obj.into())
                                                .ok_or("Failed to stringify resolved object")?
                                                .to_rust_string_lossy(scope);

                                        let parsed =
                                            serde_json::from_str::<serde_json::Value>(&json_str)
                                                .map_err(|e| {
                                                    format!("Failed to parse resolved JSON: {}", e)
                                                })?;
                                        return Ok(parsed);
                                    } else {
                                        let val_str = resolved_value.to_rust_string_lossy(scope);
                                        return Ok(serde_json::Value::String(val_str));
                                    }
                                }
                                v8::PromiseState::Rejected => {
                                    let error_value = promise.result(scope);
                                    let error_str = error_value.to_rust_string_lossy(scope);
                                    return Err(format!("Promise rejected: {}", error_str));
                                }
                                v8::PromiseState::Pending => {
                                    attempts += 1;
                                    if attempts >= max_attempts {
                                        return Ok(serde_json::Value::String(
                                            "Promise timeout - async operation took too long"
                                                .to_string(),
                                        ));
                                    }
                                    // Small delay to allow async operations to complete
                                    std::thread::sleep(std::time::Duration::from_millis(100));
                                    continue;
                                }
                            }
                        }
                    }
                }

                // Not a promise or sync code, stringify normally
                let json_str = v8::json::stringify(scope, obj.into())
                    .ok_or("Failed to stringify object")?
                    .to_rust_string_lossy(scope);

                let parsed = serde_json::from_str::<serde_json::Value>(&json_str)
                    .map_err(|e| format!("Failed to parse JSON: {}", e))?;
                Ok(parsed)
            } else {
                let val_str = result.to_rust_string_lossy(scope);
                Ok(serde_json::Value::String(val_str))
            }
        }
        None => Err("JavaScript code execution resulted in an error or undefined".to_string()),
    }
}
