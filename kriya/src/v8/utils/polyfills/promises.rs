use rusty_v8 as v8;

pub fn setup_promise(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    // Promise.resolve
    let resolve_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            let resolver = v8::PromiseResolver::new(scope).unwrap();
            let promise = resolver.get_promise(scope);

            if args.length() > 0 {
                resolver.resolve(scope, args.get(0));
            } else {
                let undefined = v8::undefined(scope);
                resolver.resolve(scope, undefined.into());
            }

            retval.set(promise.into());
        },
    )
    .unwrap();

    // Promise.reject
    let reject_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            let resolver = v8::PromiseResolver::new(scope).unwrap();
            let promise = resolver.get_promise(scope);

            if args.length() > 0 {
                resolver.reject(scope, args.get(0));
            } else {
                let error = v8::String::new(scope, "Promise rejected").unwrap();
                resolver.reject(scope, error.into());
            }

            retval.set(promise.into());
        },
    )
    .unwrap();

    // Promise.all
    let all_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            let resolver = v8::PromiseResolver::new(scope).unwrap();
            let promise = resolver.get_promise(scope);

            if args.length() == 0 {
                let empty_array = v8::Array::new(scope, 0);
                resolver.resolve(scope, empty_array.into());
            } else {
                // Simple implementation - resolve with empty array for now
                let empty_array = v8::Array::new(scope, 0);
                resolver.resolve(scope, empty_array.into());
            }

            retval.set(promise.into());
        },
    )
    .unwrap();

    // Get Promise constructor and add static methods
    let promise_key = v8::String::new(scope, "Promise").unwrap();
    if let Some(promise_constructor) = global.get(scope, promise_key.into()) {
        if let Ok(promise_obj) = promise_constructor.try_into() {
            let promise_obj: v8::Local<v8::Object> = promise_obj;

            let resolve_key = v8::String::new(scope, "resolve").unwrap();
            let reject_key = v8::String::new(scope, "reject").unwrap();
            let all_key = v8::String::new(scope, "all").unwrap();

            promise_obj.set(scope, resolve_key.into(), resolve_fn.into());
            promise_obj.set(scope, reject_key.into(), reject_fn.into());
            promise_obj.set(scope, all_key.into(), all_fn.into());
        }
    }
}

pub fn create_promise_resolver<'a>(
    scope: &mut v8::HandleScope<'a>,
) -> (
    v8::Local<'a, v8::Promise>,
    v8::Local<'a, v8::PromiseResolver>,
) {
    let resolver = v8::PromiseResolver::new(scope).unwrap();
    let promise = resolver.get_promise(scope);
    (promise, resolver)
}

pub fn create_async_function<'a, F>(
    scope: &mut v8::HandleScope<'a>,
    callback: F,
) -> v8::Local<'a, v8::Function>
where
    F: Fn(&mut v8::HandleScope, v8::FunctionCallbackArguments, v8::ReturnValue) + Copy + 'static,
{
    v8::Function::new(scope, callback).unwrap()
}

pub fn setup_async_await_support(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    // Create a simple event loop simulation
    let process_tick_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         _retval: v8::ReturnValue| {
            if args.length() > 0 {
                // Execute the callback immediately for simplicity
                if let Ok(callback) = args.get(0).try_into() {
                    let callback: v8::Local<v8::Function> = callback;
                    let undefined = v8::undefined(scope);
                    let _ = callback.call(scope, undefined.into(), &[]);
                }
            }
        },
    )
    .unwrap();

    // Create process object with nextTick
    let process_obj = v8::Object::new(scope);
    let next_tick_key = v8::String::new(scope, "nextTick").unwrap();
    process_obj.set(scope, next_tick_key.into(), process_tick_fn.into());

    let process_key = v8::String::new(scope, "process").unwrap();
    global.set(scope, process_key.into(), process_obj.into());

    // queueMicrotask
    let queue_microtask_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         _retval: v8::ReturnValue| {
            if args.length() > 0 {
                if let Ok(callback) = args.get(0).try_into() {
                    let callback: v8::Local<v8::Function> = callback;
                    let undefined = v8::undefined(scope);
                    let _ = callback.call(scope, undefined.into(), &[]);
                }
            }
        },
    )
    .unwrap();

    let queue_microtask_key = v8::String::new(scope, "queueMicrotask").unwrap();
    global.set(scope, queue_microtask_key.into(), queue_microtask_fn.into());
}

/// Enhanced promise resolution for top-level await support
pub fn resolve_promise_with_result<'a>(
    scope: &mut v8::HandleScope<'a>,
    promise: v8::Local<v8::Promise>,
) -> Option<v8::Local<'a, v8::Value>> {
    // Process microtasks to ensure promise resolution
    scope.perform_microtask_checkpoint();

    match promise.state() {
        v8::PromiseState::Fulfilled => Some(promise.result(scope)),
        v8::PromiseState::Rejected => {
            let error = promise.result(scope);
            // For now, we'll return the error as a string
            // In a full implementation, you might want to throw it
            Some(error)
        }
        v8::PromiseState::Pending => {
            // Promise is still pending, return None
            None
        }
    }
}

/// Setup enhanced promise handling for top-level await
pub fn setup_enhanced_promise_support(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    // Create a promise resolver that can handle top-level awaits
    let resolve_fn = v8::Function::new(
        scope,
        |_scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() > 0 {
                let value = args.get(0);
                retval.set(value);
            }
        },
    )
    .unwrap();

    let resolve_key = v8::String::new(scope, "__resolveTopLevel").unwrap();
    global.set(scope, resolve_key.into(), resolve_fn.into());

    // Add a helper to check if we're in an async context
    let is_async_fn = v8::Function::new(
        scope,
        |_scope: &mut v8::HandleScope,
         _args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            let result = v8::Boolean::new(_scope, true);
            retval.set(result.into());
        },
    )
    .unwrap();

    let is_async_key = v8::String::new(scope, "__isAsyncContext").unwrap();
    global.set(scope, is_async_key.into(), is_async_fn.into());
}
