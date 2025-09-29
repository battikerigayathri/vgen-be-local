use rusty_v8 as v8;

pub fn setup_console(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    let console_obj = v8::Object::new(scope);

    // console.log
    let log_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         _retval: v8::ReturnValue| {
            let messages: Vec<String> = (0..args.length())
                .map(|i| {
                    args.get(i)
                        .to_string(scope)
                        .unwrap()
                        .to_rust_string_lossy(scope)
                })
                .collect();
            println!("{}", messages.join(" "));
        },
    )
    .unwrap();

    // console.error
    let error_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         _retval: v8::ReturnValue| {
            let messages: Vec<String> = (0..args.length())
                .map(|i| {
                    args.get(i)
                        .to_string(scope)
                        .unwrap()
                        .to_rust_string_lossy(scope)
                })
                .collect();
            eprintln!("{}", messages.join(" "));
        },
    )
    .unwrap();

    // console.warn
    let warn_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         _retval: v8::ReturnValue| {
            let messages: Vec<String> = (0..args.length())
                .map(|i| {
                    args.get(i)
                        .to_string(scope)
                        .unwrap()
                        .to_rust_string_lossy(scope)
                })
                .collect();
            eprintln!("WARNING: {}", messages.join(" "));
        },
    )
    .unwrap();

    let log_key = v8::String::new(scope, "log").unwrap();
    let error_key = v8::String::new(scope, "error").unwrap();
    let warn_key = v8::String::new(scope, "warn").unwrap();

    console_obj.set(scope, log_key.into(), log_fn.into());
    console_obj.set(scope, error_key.into(), error_fn.into());
    console_obj.set(scope, warn_key.into(), warn_fn.into());

    let console_key = v8::String::new(scope, "console").unwrap();
    global.set(scope, console_key.into(), console_obj.into());
}
