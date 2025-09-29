use rusty_v8 as v8;

pub fn setup_url_apis(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    // URL constructor
    let url_constructor = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() == 0 {
                let error =
                    v8::String::new(scope, "URL constructor requires at least one argument")
                        .unwrap();
                scope.throw_exception(error.into());
                return;
            }

            let url_str = args
                .get(0)
                .to_string(scope)
                .unwrap()
                .to_rust_string_lossy(scope);
            let url_obj = v8::Object::new(scope);

            // Mock URL properties
            let href_key = v8::String::new(scope, "href").unwrap();
            let origin_key = v8::String::new(scope, "origin").unwrap();
            let protocol_key = v8::String::new(scope, "protocol").unwrap();
            let hostname_key = v8::String::new(scope, "hostname").unwrap();
            let pathname_key = v8::String::new(scope, "pathname").unwrap();

            let href_val = v8::String::new(scope, &url_str).unwrap();
            let origin_val = v8::String::new(scope, "https://example.com").unwrap();
            let protocol_val = v8::String::new(scope, "https:").unwrap();
            let hostname_val = v8::String::new(scope, "example.com").unwrap();
            let pathname_val = v8::String::new(scope, "/").unwrap();

            url_obj.set(scope, href_key.into(), href_val.into());
            url_obj.set(scope, origin_key.into(), origin_val.into());
            url_obj.set(scope, protocol_key.into(), protocol_val.into());
            url_obj.set(scope, hostname_key.into(), hostname_val.into());
            url_obj.set(scope, pathname_key.into(), pathname_val.into());

            retval.set(url_obj.into());
        },
    )
    .unwrap();

    // URLSearchParams constructor
    let url_search_params_constructor = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         _args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            let params_obj = v8::Object::new(scope);

            // Internal storage for parameters
            let params_data_key = v8::String::new(scope, "__urlSearchParamsData").unwrap();
            let params_data = v8::Array::new(scope, 0);
            params_obj.set(scope, params_data_key.into(), params_data.into());

            // get method
            let get_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 args: v8::FunctionCallbackArguments,
                 mut retval: v8::ReturnValue| {
                    if args.length() == 0 {
                        let null_val = v8::null(scope);
                        retval.set(null_val.into());
                        return;
                    }

                    let key = args
                        .get(0)
                        .to_string(scope)
                        .unwrap()
                        .to_rust_string_lossy(scope);
                    let this = args.this();
                    let data_key = v8::String::new(scope, "__urlSearchParamsData").unwrap();

                    if let Some(data_val) = this.get(scope, data_key.into()) {
                        if let Ok(data_array) = v8::Local::<v8::Array>::try_from(data_val) {
                            for i in 0..data_array.length() {
                                if let Some(entry) = data_array.get_index(scope, i) {
                                    if let Ok(entry_array) = v8::Local::<v8::Array>::try_from(entry)
                                    {
                                        if let Some(stored_key) = entry_array.get_index(scope, 0) {
                                            let stored_key_str = stored_key
                                                .to_string(scope)
                                                .unwrap()
                                                .to_rust_string_lossy(scope);
                                            if stored_key_str == key {
                                                if let Some(value) = entry_array.get_index(scope, 1)
                                                {
                                                    retval.set(value.into());
                                                    return;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let null_val = v8::null(scope);
                    retval.set(null_val.into());
                },
            )
            .unwrap();

            // set method
            let set_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 args: v8::FunctionCallbackArguments,
                 _retval: v8::ReturnValue| {
                    if args.length() < 2 {
                        return;
                    }

                    let key = args.get(0).to_string(scope).unwrap();
                    let value = args.get(1).to_string(scope).unwrap();
                    let this = args.this();
                    let data_key = v8::String::new(scope, "__urlSearchParamsData").unwrap();

                    if let Some(data_val) = this.get(scope, data_key.into()) {
                        if let Ok(data_array) = v8::Local::<v8::Array>::try_from(data_val) {
                            let entry = v8::Array::new(scope, 2);
                            entry.set_index(scope, 0, key.into());
                            entry.set_index(scope, 1, value.into());
                            data_array.set_index(scope, data_array.length(), entry.into());
                        }
                    }
                },
            )
            .unwrap();

            // append method
            let append_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 args: v8::FunctionCallbackArguments,
                 _retval: v8::ReturnValue| {
                    if args.length() < 2 {
                        return;
                    }

                    let key = args.get(0).to_string(scope).unwrap();
                    let value = args.get(1).to_string(scope).unwrap();
                    let this = args.this();
                    let data_key = v8::String::new(scope, "__urlSearchParamsData").unwrap();

                    if let Some(data_val) = this.get(scope, data_key.into()) {
                        if let Ok(data_array) = v8::Local::<v8::Array>::try_from(data_val) {
                            let entry = v8::Array::new(scope, 2);
                            entry.set_index(scope, 0, key.into());
                            entry.set_index(scope, 1, value.into());
                            data_array.set_index(scope, data_array.length(), entry.into());
                        }
                    }
                },
            )
            .unwrap();

            // toString method to generate URL-encoded string
            let to_string_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 args: v8::FunctionCallbackArguments,
                 mut retval: v8::ReturnValue| {
                    let this = args.this();
                    let data_key = v8::String::new(scope, "__urlSearchParamsData").unwrap();
                    let mut result = String::new();

                    if let Some(data_val) = this.get(scope, data_key.into()) {
                        if let Ok(data_array) = v8::Local::<v8::Array>::try_from(data_val) {
                            for i in 0..data_array.length() {
                                if let Some(entry) = data_array.get_index(scope, i) {
                                    if let Ok(entry_array) = v8::Local::<v8::Array>::try_from(entry)
                                    {
                                        if let (Some(key), Some(value)) = (
                                            entry_array.get_index(scope, 0),
                                            entry_array.get_index(scope, 1),
                                        ) {
                                            let key_str = key
                                                .to_string(scope)
                                                .unwrap()
                                                .to_rust_string_lossy(scope);
                                            let value_str = value
                                                .to_string(scope)
                                                .unwrap()
                                                .to_rust_string_lossy(scope);

                                            if !result.is_empty() {
                                                result.push('&');
                                            }
                                            result.push_str(&format!(
                                                "{}={}",
                                                urlencoding::encode(&key_str),
                                                urlencoding::encode(&value_str)
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let result_str = v8::String::new(scope, &result).unwrap();
                    retval.set(result_str.into());
                },
            )
            .unwrap();

            let get_key = v8::String::new(scope, "get").unwrap();
            let set_key = v8::String::new(scope, "set").unwrap();
            let append_key = v8::String::new(scope, "append").unwrap();
            let to_string_key = v8::String::new(scope, "toString").unwrap();

            params_obj.set(scope, get_key.into(), get_fn.into());
            params_obj.set(scope, set_key.into(), set_fn.into());
            params_obj.set(scope, append_key.into(), append_fn.into());
            params_obj.set(scope, to_string_key.into(), to_string_fn.into());

            retval.set(params_obj.into());
        },
    )
    .unwrap();

    let url_key = v8::String::new(scope, "URL").unwrap();
    let url_search_params_key = v8::String::new(scope, "URLSearchParams").unwrap();

    global.set(scope, url_key.into(), url_constructor.into());
    global.set(
        scope,
        url_search_params_key.into(),
        url_search_params_constructor.into(),
    );
}
