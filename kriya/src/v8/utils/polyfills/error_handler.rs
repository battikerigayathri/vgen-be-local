use rusty_v8 as v8;

pub fn setup_global_error_handler(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    // Global error handler
    let error_handler = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         _args: v8::FunctionCallbackArguments,
         _retval: v8::ReturnValue| {
            if _args.length() > 0 {
                let error_msg = _args
                    .get(0)
                    .to_string(scope)
                    .unwrap()
                    .to_rust_string_lossy(scope);
                eprintln!("Global Error: {}", error_msg);
            }
        },
    )
    .unwrap();

    let error_key = v8::String::new(scope, "onerror").unwrap();
    global.set(scope, error_key.into(), error_handler.into());
}
