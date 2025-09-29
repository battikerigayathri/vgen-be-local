# Top-Level Await Implementation

This document explains the implementation of top-level await functionality in the Kriya V8 JavaScript engine, allowing developers to use `await` directly at the module level without wrapping code in async functions or IIFEs.

## Overview

Traditional JavaScript requires `await` to be used inside `async` functions. With top-level await, you can use `await` directly at the module level:

**Before (Traditional approach):**
```javascript
(async function() {
    const data = await fetch('/api/data');
    console.log(data);
})();
```

**After (Top-level await):**
```javascript
const data = await fetch('/api/data');
console.log(data);
```

## Implementation Details

### Core Components

1. **`execute_javascript_async()` Function**: New function that enables top-level await support
2. **Automatic Script Wrapping**: User code is automatically wrapped in an async IIFE
3. **Promise Resolution**: Enhanced promise handling with proper microtask processing
4. **Error Handling**: Comprehensive error handling for both sync and async operations

### Architecture

```
User Code (with top-level await)
         ↓
Automatic Wrapping in Async IIFE
         ↓
V8 Script Compilation & Execution
         ↓
Promise Resolution with Microtask Processing
         ↓
Result Extraction & Return
```

### Key Files

- `src/v8/mod.rs`: Contains `execute_javascript_async()` function
- `src/v8/utils.rs`: Enhanced promise resolution utilities
- `examples/top_level_await_example.rs`: Usage examples

## API Reference

### `execute_javascript_async(code: &str) -> Result<serde_json::Value, String>`

Executes JavaScript code with top-level await support.

**Parameters:**
- `code`: JavaScript code string that can contain top-level await expressions

**Returns:**
- `Ok(serde_json::Value)`: Successfully executed result
- `Err(String)`: Error message if execution fails

**Example:**
```rust
use kriya::v8::execute_javascript_async;

let js_code = r#"
    const result = await Promise.resolve('Hello World');
    console.log(result);
    result;
"#;

match execute_javascript_async(js_code) {
    Ok(value) => println!("Result: {}", value),
    Err(err) => eprintln!("Error: {}", err),
}
```

## Implementation Strategy

### 1. Script Wrapping

The implementation automatically wraps user code in an async IIFE:

```javascript
// User writes:
const data = await Promise.resolve('test');

// Engine executes:
(async function() {
    try {
        let __result;
        __result = await (async function() {
            const data = await Promise.resolve('test');
        })();
        
        if (typeof __result === 'undefined') {
            return { __topLevelAwaitSuccess: true };
        }
        
        return __result;
    } catch (__error) {
        console.error('Top-level await error:', __error);
        throw __error;
    }
})()
```

### 2. Promise Resolution

The engine uses a sophisticated promise resolution mechanism:

1. **Promise Detection**: Checks if the result is a Promise object
2. **Microtask Processing**: Runs `scope.perform_microtask_checkpoint()` to process async operations
3. **State Checking**: Monitors promise state (Pending, Fulfilled, Rejected)
4. **Timeout Handling**: Implements timeout for long-running operations
5. **Result Extraction**: Extracts and returns the resolved value

### 3. Error Handling

Comprehensive error handling covers:
- Compilation errors
- Runtime errors
- Promise rejections
- Timeout scenarios

## Usage Examples

### Basic Usage

```javascript
// Simple await
const message = await Promise.resolve('Hello!');
console.log(message);
```

### Sequential Operations

```javascript
const step1 = await Promise.resolve('First');
const step2 = await Promise.resolve('Second');
const step3 = await Promise.resolve('Third');
console.log('All steps:', step1, step2, step3);
```

### Complex Objects

```javascript
const user = {
    id: await Promise.resolve(12345),
    name: await Promise.resolve('John Doe'),
    profile: {
        active: await Promise.resolve(true),
        permissions: await Promise.resolve(['read', 'write'])
    }
};
```

### Error Handling

```javascript
try {
    const data = await Promise.reject(new Error('Something went wrong'));
} catch (error) {
    console.log('Caught error:', error.message);
}
```

### Conditional Awaits

```javascript
const condition = await Promise.resolve(true);
const result = condition 
    ? await Promise.resolve('Success')
    : await Promise.resolve('Failure');
```

## Testing

The implementation includes comprehensive tests:

- `test_top_level_await_simple`: Basic functionality
- `test_top_level_await`: Complex scenarios with multiple awaits
- `test_top_level_await_error_handling`: Error handling verification
- `test_comprehensive_top_level_await_demo`: Full feature demonstration

Run tests with:
```bash
cargo test "top_level_await" -- --nocapture
```

## Performance Considerations

### Microtask Processing

The implementation processes microtasks multiple times to ensure promise resolution:
- Maximum 50 attempts (5 seconds timeout)
- 100ms delays between attempts
- Efficient early termination on resolution

### Memory Management

- Automatic cleanup of wrapped functions
- Proper V8 scope management
- No memory leaks in promise chains

## Limitations

1. **Timeout**: Operations taking longer than 5 seconds will timeout
2. **Network Operations**: Complex network operations may need longer timeouts
3. **Nested Promises**: Very deeply nested promise chains might hit recursion limits
4. **Module System**: This is a runtime implementation, not a module system feature

## Browser Compatibility

This implementation provides top-level await functionality similar to:
- ES2022 top-level await in modules
- Modern browsers (Chrome 89+, Firefox 89+, Safari 15+)
- Node.js 14.8+ with ESM modules

## Future Enhancements

Potential improvements:
1. **Configurable Timeouts**: Allow users to set custom timeout values
2. **Progress Callbacks**: Support for progress tracking in long operations
3. **Streaming Support**: Handle streaming responses
4. **Debug Mode**: Enhanced debugging information for async operations
5. **Module System Integration**: Full ESM module support with import/export

## Contributing

When contributing to this feature:
1. Ensure all tests pass
2. Add test cases for new functionality
3. Update documentation
4. Follow Rust coding standards
5. Consider performance implications

## License

This implementation is part of the Kriya project and follows the same licensing terms.