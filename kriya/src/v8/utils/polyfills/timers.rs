use rusty_v8 as v8;

pub fn setup_timers(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    // setTimeout
    let set_timeout_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() < 2 {
                let error =
                    v8::String::new(scope, "setTimeout requires callback and delay").unwrap();
                scope.throw_exception(error.into());
                return;
            }

            let _delay = args.get(1).number_value(scope).unwrap_or(0.0) as u64;

            // For simplicity, just return a mock timer ID
            let timer_id = 1;
            let id = v8::Number::new(scope, timer_id as f64);
            retval.set(id.into());
        },
    )
    .unwrap();

    // clearTimeout
    let clear_timeout_fn = v8::Function::new(
        scope,
        |_scope: &mut v8::HandleScope,
         _args: v8::FunctionCallbackArguments,
         _retval: v8::ReturnValue| {
            // Mock implementation - just acknowledge the clear
        },
    )
    .unwrap();

    let set_timeout_key = v8::String::new(scope, "setTimeout").unwrap();
    let clear_timeout_key = v8::String::new(scope, "clearTimeout").unwrap();

    global.set(scope, set_timeout_key.into(), set_timeout_fn.into());
    global.set(scope, clear_timeout_key.into(), clear_timeout_fn.into());
}

pub fn setup_advanced_timers(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    // setInterval
    let set_interval_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() < 2 {
                let error =
                    v8::String::new(scope, "setInterval requires callback and delay").unwrap();
                scope.throw_exception(error.into());
                return;
            }

            let _delay = args.get(1).number_value(scope).unwrap_or(0.0) as u64;

            // For simplicity, just return a mock timer ID
            let timer_id = 2;
            let id = v8::Number::new(scope, timer_id as f64);
            retval.set(id.into());
        },
    )
    .unwrap();

    // clearInterval
    let clear_interval_fn = v8::Function::new(
        scope,
        |_scope: &mut v8::HandleScope,
         _args: v8::FunctionCallbackArguments,
         _retval: v8::ReturnValue| {
            // Mock implementation - just acknowledge the clear
        },
    )
    .unwrap();

    let set_interval_key = v8::String::new(scope, "setInterval").unwrap();
    let clear_interval_key = v8::String::new(scope, "clearInterval").unwrap();

    global.set(scope, set_interval_key.into(), set_interval_fn.into());
    global.set(scope, clear_interval_key.into(), clear_interval_fn.into());
}
