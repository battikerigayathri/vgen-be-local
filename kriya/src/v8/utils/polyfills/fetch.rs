use base64::{Engine as _, engine::general_purpose};
use rusty_v8 as v8;

pub fn setup_fetch(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    let fetch_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() == 0 {
                let error = v8::String::new(scope, "fetch requires at least one argument").unwrap();
                scope.throw_exception(error.into());
                return;
            }

            let url = args
                .get(0)
                .to_string(scope)
                .unwrap()
                .to_rust_string_lossy(scope);

            // Parse options if provided (simplified for now)
            // Extract method, body, headers from options if provided
            let (method, body, headers): (String, Option<String>, Option<Vec<(String, String)>>) =
                if args.length() > 1 {
                    if let Ok(options) = args.get(1).try_into() {
                        let options: v8::Local<v8::Object> = options;
                        // Method
                        let method_key = v8::String::new(scope, "method").unwrap();
                        let method = if let Some(method_val) = options.get(scope, method_key.into())
                        {
                            method_val
                                .to_string(scope)
                                .unwrap()
                                .to_rust_string_lossy(scope)
                        } else {
                            "GET".to_string()
                        };

                        // Body
                        let body_key = v8::String::new(scope, "body").unwrap();
                        let body = if let Some(body_val) = options.get(scope, body_key.into()) {
                            Some(
                                body_val
                                    .to_string(scope)
                                    .unwrap()
                                    .to_rust_string_lossy(scope),
                            )
                        } else {
                            None
                        };

                        // Headers
                        let headers_key = v8::String::new(scope, "headers").unwrap();
                        let headers = if let Some(headers_val) =
                            options.get(scope, headers_key.into())
                        {
                            if headers_val.is_object() {
                                let headers_obj: v8::Local<v8::Object> =
                                    headers_val.try_into().unwrap();
                                let property_names =
                                    headers_obj.get_own_property_names(scope).unwrap();
                                let mut headers_vec = Vec::new();
                                for i in 0..property_names.length() {
                                    let key_val = property_names.get_index(scope, i).unwrap();
                                    let key_str = key_val
                                        .to_string(scope)
                                        .unwrap()
                                        .to_rust_string_lossy(scope);
                                    let value_val = headers_obj.get(scope, key_val.into()).unwrap();
                                    let value_str = value_val
                                        .to_string(scope)
                                        .unwrap()
                                        .to_rust_string_lossy(scope);
                                    headers_vec.push((key_str, value_str));
                                }
                                if headers_vec.is_empty() {
                                    None
                                } else {
                                    Some(headers_vec)
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        };

                        (method, body, headers)
                    } else {
                        ("GET".to_string(), None, None)
                    }
                } else {
                    ("GET".to_string(), None, None)
                };

            // Create a promise resolver
            let resolver = v8::PromiseResolver::new(scope).unwrap();
            let promise = resolver.get_promise(scope);

            // Convert body to Option<&str>
            let body: Option<&str> = body.as_ref().map(|s| s.as_str());

            // Convert headers to Option<&[(&str, &str)]>
            let headers: Option<Vec<(&str, &str)>> = headers.as_ref().map(|vec| {
                vec.iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect::<Vec<_>>()
            });
            let headers: Option<&[(&str, &str)]> = headers.as_ref().map(|v| v.as_slice());
            let (status, status_text, body_text, body_bytes, content_type) = {
                // Make real HTTP request
                match make_real_http_request(&url, &method, body, headers) {
                    Ok((s, st, body, bytes, ct)) => (s, st, body, bytes, ct),
                    Err(_) => {
                        // Fallback to mock on error
                        let error_body = r#"{"error": "Failed to make HTTP request"}"#;
                        (
                            500,
                            "Internal Server Error".to_string(),
                            error_body.to_string(),
                            error_body.as_bytes().to_vec(),
                            "application/json".to_string(),
                        )
                    }
                }
            };

            let is_ok = status >= 200 && status < 300;

            // Create response object
            let response_obj = v8::Object::new(scope);

            // Set response properties
            let ok_key = v8::String::new(scope, "ok").unwrap();
            let status_key = v8::String::new(scope, "status").unwrap();
            let status_text_key = v8::String::new(scope, "statusText").unwrap();
            let url_key = v8::String::new(scope, "url").unwrap();
            let headers_key = v8::String::new(scope, "headers").unwrap();

            let ok_val = v8::Boolean::new(scope, is_ok);
            let status_val = v8::Number::new(scope, status as f64);
            let status_text_val = v8::String::new(scope, &status_text).unwrap();
            let url_val = v8::String::new(scope, &url).unwrap();

            // Create headers object
            let headers_obj = v8::Object::new(scope);
            let content_type_key = v8::String::new(scope, "content-type").unwrap();
            let content_type_val = v8::String::new(scope, &content_type).unwrap();
            headers_obj.set(scope, content_type_key.into(), content_type_val.into());

            response_obj.set(scope, ok_key.into(), ok_val.into());
            response_obj.set(scope, status_key.into(), status_val.into());
            response_obj.set(scope, status_text_key.into(), status_text_val.into());
            response_obj.set(scope, url_key.into(), url_val.into());
            response_obj.set(scope, headers_key.into(), headers_obj.into());

            // Store the body text and bytes for use in response methods
            let body_key = v8::String::new(scope, "__responseBody").unwrap();
            let body_val = v8::String::new(scope, &body_text).unwrap();
            response_obj.set(scope, body_key.into(), body_val.into());

            // Store binary data
            let body_bytes_key = v8::String::new(scope, "__responseBytes").unwrap();
            let buffer = v8::ArrayBuffer::new(scope, body_bytes.len());
            let backing_store = buffer.get_backing_store();
            let data = backing_store.data();
            if !data.is_null() && backing_store.byte_length() == body_bytes.len() {
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        body_bytes.as_ptr(),
                        data as *mut u8,
                        body_bytes.len(),
                    );
                }
            }
            response_obj.set(scope, body_bytes_key.into(), buffer.into());

            // Store content type
            let content_type_key_internal = v8::String::new(scope, "__contentType").unwrap();
            let content_type_val_internal = v8::String::new(scope, &content_type).unwrap();
            response_obj.set(
                scope,
                content_type_key_internal.into(),
                content_type_val_internal.into(),
            );

            // text() method
            let text_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 args: v8::FunctionCallbackArguments,
                 mut retval: v8::ReturnValue| {
                    let text_resolver = v8::PromiseResolver::new(scope).unwrap();
                    let text_promise = text_resolver.get_promise(scope);

                    let this = args.this();
                    let body_key = v8::String::new(scope, "__responseBody").unwrap();
                    if let Some(body_val) = this.get(scope, body_key.into()) {
                        let body_text = body_val.to_string(scope).unwrap();
                        text_resolver.resolve(scope, body_text.into());
                    } else {
                        let empty_text = v8::String::new(scope, "").unwrap();
                        text_resolver.resolve(scope, empty_text.into());
                    }
                    retval.set(text_promise.into());
                },
            )
            .unwrap();

            // json() method
            let json_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 args: v8::FunctionCallbackArguments,
                 mut retval: v8::ReturnValue| {
                    let json_resolver = v8::PromiseResolver::new(scope).unwrap();
                    let json_promise = json_resolver.get_promise(scope);

                    let this = args.this();
                    let body_key = v8::String::new(scope, "__responseBody").unwrap();
                    if let Some(body_val) = this.get(scope, body_key.into()) {
                        let body_text = body_val.to_string(scope).unwrap();
                        match v8::json::parse(scope, body_text.into()) {
                            Some(json_obj) => {
                                json_resolver.resolve(scope, json_obj);
                            }
                            None => {
                                let error =
                                    v8::String::new(scope, "Invalid JSON in response").unwrap();
                                json_resolver.reject(scope, error.into());
                            }
                        }
                    } else {
                        let error = v8::String::new(scope, "No response body").unwrap();
                        json_resolver.reject(scope, error.into());
                    }
                    retval.set(json_promise.into());
                },
            )
            .unwrap();

            // blob() method
            let blob_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 _args: v8::FunctionCallbackArguments,
                 mut retval: v8::ReturnValue| {
                    let blob_resolver = v8::PromiseResolver::new(scope).unwrap();
                    let blob_promise = blob_resolver.get_promise(scope);
                    let blob_obj = v8::Object::new(scope);
                    blob_resolver.resolve(scope, blob_obj.into());
                    retval.set(blob_promise.into());
                },
            )
            .unwrap();

            // arrayBuffer() method
            let array_buffer_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 args: v8::FunctionCallbackArguments,
                 mut retval: v8::ReturnValue| {
                    let buffer_resolver = v8::PromiseResolver::new(scope).unwrap();
                    let buffer_promise = buffer_resolver.get_promise(scope);

                    let this = args.this();
                    let body_bytes_key = v8::String::new(scope, "__responseBytes").unwrap();
                    if let Some(buffer_val) = this.get(scope, body_bytes_key.into()) {
                        // Return the stored ArrayBuffer directly
                        buffer_resolver.resolve(scope, buffer_val);
                    } else {
                        // Fallback to empty buffer
                        let buffer = v8::ArrayBuffer::new(scope, 0);
                        buffer_resolver.resolve(scope, buffer.into());
                    }
                    retval.set(buffer_promise.into());
                },
            )
            .unwrap();

            let text_key = v8::String::new(scope, "text").unwrap();
            let json_key = v8::String::new(scope, "json").unwrap();
            let blob_key = v8::String::new(scope, "blob").unwrap();
            let array_buffer_key = v8::String::new(scope, "arrayBuffer").unwrap();

            response_obj.set(scope, text_key.into(), text_fn.into());
            response_obj.set(scope, json_key.into(), json_fn.into());
            response_obj.set(scope, blob_key.into(), blob_fn.into());
            response_obj.set(scope, array_buffer_key.into(), array_buffer_fn.into());

            resolver.resolve(scope, response_obj.into());
            retval.set(promise.into());
        },
    )
    .unwrap();

    let fetch_key = v8::String::new(scope, "fetch").unwrap();
    global.set(scope, fetch_key.into(), fetch_fn.into());
}

fn make_real_http_request(
    url: &str,
    method: &str,
    body: Option<&str>,
    headers: Option<&[(&str, &str)]>,
) -> Result<(u16, String, String, Vec<u8>, String), Box<dyn std::error::Error + Send + Sync>> {
    // Check if we're in a tokio runtime context
    let runtime_available = tokio::runtime::Handle::try_current().is_ok();

    if runtime_available {
        // Use spawn_blocking to avoid blocking the async runtime
        let url = url.to_string();
        let method = method.to_string();
        let body = body.map(|s| s.to_string());
        let headers = headers.map(|h| {
            h.iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<Vec<_>>()
        });

        let result = std::thread::spawn(move || {
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(async {
                let client = reqwest::Client::new();

                let mut request = match method.to_uppercase().as_str() {
                    "GET" => client.get(&url),
                    "POST" => client.post(&url),
                    "PUT" => client.put(&url),
                    "DELETE" => client.delete(&url),
                    "PATCH" => client.patch(&url),
                    "HEAD" => client.head(&url),
                    _ => client.get(&url),
                };

                // Add headers if provided
                if let Some(hdrs) = &headers {
                    for (key, value) in hdrs {
                        request = request.header(key, value);
                    }
                }

                // Add body if provided and method is POST or PUT or PATCH
                let method_upper = method.to_uppercase();
                if method_upper == "POST" || method_upper == "PUT" || method_upper == "PATCH" {
                    if let Some(b) = &body {
                        request = request.body(b.clone());
                    }
                }

                let response = request.send().await?;

                let status = response.status().as_u16();
                let status_text = response
                    .status()
                    .canonical_reason()
                    .unwrap_or("Unknown")
                    .to_string();

                // Get content type
                let content_type = response
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("text/plain")
                    .to_string();

                let body_bytes = response.bytes().await?;
                let body_text = if content_type.starts_with("text/")
                    || content_type.contains("json")
                    || content_type.contains("xml")
                {
                    String::from_utf8_lossy(&body_bytes).to_string()
                } else {
                    // For binary content, store as base64 for text representation
                    general_purpose::STANDARD.encode(&body_bytes)
                };

                Ok::<
                    (u16, String, String, Vec<u8>, String),
                    Box<dyn std::error::Error + Send + Sync>,
                >((
                    status,
                    status_text,
                    body_text,
                    body_bytes.to_vec(),
                    content_type,
                ))
            })
        })
        .join()
        .map_err(|_| "Thread join failed")??;

        Ok(result)
    } else {
        // Fallback to blocking client when no runtime is available (like in tests)
        let client = reqwest::blocking::Client::new();

        let mut request = match method.to_uppercase().as_str() {
            "GET" => client.get(url),
            "POST" => client.post(url),
            "PUT" => client.put(url),
            "DELETE" => client.delete(url),
            "PATCH" => client.patch(url),
            "HEAD" => client.head(url),
            _ => client.get(url),
        };

        // Add headers if provided
        if let Some(hdrs) = headers {
            for (key, value) in hdrs {
                request = request.header(*key, *value);
            }
        }

        // Add body if provided and method is POST or PUT or PATCH
        let method_upper = method.to_uppercase();
        if method_upper == "POST" || method_upper == "PUT" || method_upper == "PATCH" {
            if let Some(b) = body {
                request = request.body(b.to_owned());
            }
        }

        let response = request.send()?;

        let status = response.status().as_u16();
        let status_text = response
            .status()
            .canonical_reason()
            .unwrap_or("Unknown")
            .to_string();

        // Get content type
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("text/plain")
            .to_string();

        let body_bytes = response.bytes()?;
        let body_text = if content_type.starts_with("text/")
            || content_type.contains("json")
            || content_type.contains("xml")
        {
            String::from_utf8_lossy(&body_bytes).to_string()
        } else {
            // For binary content, store as base64 for text representation
            general_purpose::STANDARD.encode(&body_bytes)
        };

        Ok((
            status,
            status_text,
            body_text,
            body_bytes.to_vec(),
            content_type,
        ))
    }
}
