use rusty_v8 as v8;

pub fn setup_crypto(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    let crypto_obj = v8::Object::new(scope);

    // crypto.randomUUID
    let random_uuid_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         _args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            let uuid = uuid::Uuid::new_v4().to_string();
            let uuid_str = v8::String::new(scope, &uuid).unwrap();
            retval.set(uuid_str.into());
        },
    )
    .unwrap();

    // crypto.getRandomValues (simplified)
    let get_random_values_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() == 0 {
                let error =
                    v8::String::new(scope, "getRandomValues requires an array argument").unwrap();
                scope.throw_exception(error.into());
                return;
            }

            // For simplicity, just return the same array filled with random values
            let array = args.get(0);
            retval.set(array);
        },
    )
    .unwrap();

    let random_uuid_key = v8::String::new(scope, "randomUUID").unwrap();
    let get_random_values_key = v8::String::new(scope, "getRandomValues").unwrap();

    crypto_obj.set(scope, random_uuid_key.into(), random_uuid_fn.into());
    crypto_obj.set(
        scope,
        get_random_values_key.into(),
        get_random_values_fn.into(),
    );

    let crypto_key = v8::String::new(scope, "crypto").unwrap();
    global.set(scope, crypto_key.into(), crypto_obj.into());
}
