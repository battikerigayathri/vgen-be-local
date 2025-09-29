use rusty_v8 as v8;

pub fn setup_json(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    let json_obj = v8::Object::new(scope);

    // JSON.parse (already available in V8, but we can add our own wrapper)
    let parse_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() == 0 {
                let error =
                    v8::String::new(scope, "JSON.parse requires a string argument").unwrap();
                scope.throw_exception(error.into());
                return;
            }

            let json_str = args.get(0).to_string(scope).unwrap();
            match v8::json::parse(scope, json_str.into()) {
                Some(parsed) => retval.set(parsed),
                None => {
                    let error = v8::String::new(scope, "Invalid JSON").unwrap();
                    scope.throw_exception(error.into());
                }
            }
        },
    )
    .unwrap();

    // JSON.stringify (already available in V8, but we can add our own wrapper)
    let stringify_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() == 0 {
                let undefined = v8::String::new(scope, "undefined").unwrap();
                retval.set(undefined.into());
                return;
            }

            match v8::json::stringify(scope, args.get(0)) {
                Some(stringified) => retval.set(stringified.into()),
                None => {
                    let error = v8::String::new(scope, "Failed to stringify object").unwrap();
                    scope.throw_exception(error.into());
                }
            }
        },
    )
    .unwrap();

    let parse_key = v8::String::new(scope, "parse").unwrap();
    let stringify_key = v8::String::new(scope, "stringify").unwrap();

    json_obj.set(scope, parse_key.into(), parse_fn.into());
    json_obj.set(scope, stringify_key.into(), stringify_fn.into());

    let json_key = v8::String::new(scope, "JSON").unwrap();
    global.set(scope, json_key.into(), json_obj.into());
}
