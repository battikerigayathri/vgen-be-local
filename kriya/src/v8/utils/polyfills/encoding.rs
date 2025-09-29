use base64::{Engine as _, engine::general_purpose};
use rusty_v8 as v8;

pub fn setup_text_encoder_decoder(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    // TextEncoder
    let text_encoder_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         _args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            let encoder_obj = v8::Object::new(scope);

            let encode_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 args: v8::FunctionCallbackArguments,
                 mut retval: v8::ReturnValue| {
                    if args.length() == 0 {
                        let empty_array = {
                            let buffer = v8::ArrayBuffer::new(scope, 0);
                            v8::Uint8Array::new(scope, buffer, 0, 0)
                        }
                        .unwrap();
                        retval.set(empty_array.into());
                        return;
                    }

                    let text = args
                        .get(0)
                        .to_string(scope)
                        .unwrap()
                        .to_rust_string_lossy(scope);
                    let bytes = text.as_bytes();
                    let buffer = v8::ArrayBuffer::new(scope, bytes.len());
                    let uint8_array = v8::Uint8Array::new(scope, buffer, 0, bytes.len()).unwrap();

                    // Copy the actual bytes to the buffer
                    let backing_store = buffer.get_backing_store();
                    let data_ptr = backing_store.data();
                    if !data_ptr.is_null() {
                        unsafe {
                            std::ptr::copy_nonoverlapping(
                                bytes.as_ptr(),
                                data_ptr as *mut u8,
                                bytes.len(),
                            );
                        }
                    }

                    retval.set(uint8_array.into());
                },
            )
            .unwrap();

            let encode_key = v8::String::new(scope, "encode").unwrap();
            encoder_obj.set(scope, encode_key.into(), encode_fn.into());

            retval.set(encoder_obj.into());
        },
    )
    .unwrap();

    // TextDecoder
    let text_decoder_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         _args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            let decoder_obj = v8::Object::new(scope);

            let decode_fn = v8::Function::new(
                scope,
                |scope: &mut v8::HandleScope,
                 args: v8::FunctionCallbackArguments,
                 mut retval: v8::ReturnValue| {
                    if args.length() == 0 {
                        let empty_string = v8::String::new(scope, "").unwrap();
                        retval.set(empty_string.into());
                        return;
                    }

                    let buffer_val = args.get(0);
                    let decoded_text = if buffer_val.is_uint8_array() {
                        let uint8_array =
                            v8::Local::<v8::Uint8Array>::try_from(buffer_val).unwrap();
                        let mut data = vec![0u8; uint8_array.byte_length()];
                        uint8_array.copy_contents(&mut data);
                        String::from_utf8_lossy(&data).into_owned()
                    } else if buffer_val.is_array_buffer() {
                        let array_buffer =
                            v8::Local::<v8::ArrayBuffer>::try_from(buffer_val).unwrap();
                        let backing_store = array_buffer.get_backing_store();
                        let data_ptr = backing_store.data();
                        if !data_ptr.is_null() {
                            let data = unsafe {
                                std::slice::from_raw_parts(
                                    data_ptr as *const u8,
                                    backing_store.byte_length(),
                                )
                            };
                            String::from_utf8_lossy(data).into_owned()
                        } else {
                            String::new()
                        }
                    } else {
                        // Try to decode as base64 string if it's a string
                        let input_str = buffer_val.to_rust_string_lossy(scope);
                        match general_purpose::STANDARD.decode(&input_str) {
                            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                            Err(_) => input_str, // Return original string if not valid base64
                        }
                    };

                    let result = v8::String::new(scope, &decoded_text).unwrap();
                    retval.set(result.into());
                },
            )
            .unwrap();

            let decode_key = v8::String::new(scope, "decode").unwrap();
            decoder_obj.set(scope, decode_key.into(), decode_fn.into());

            retval.set(decoder_obj.into());
        },
    )
    .unwrap();

    // Add base64 encode/decode utilities
    let btoa_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() == 0 {
                let empty_string = v8::String::new(scope, "").unwrap();
                retval.set(empty_string.into());
                return;
            }

            let text = args
                .get(0)
                .to_string(scope)
                .unwrap()
                .to_rust_string_lossy(scope);
            let encoded = general_purpose::STANDARD.encode(text.as_bytes());
            let result = v8::String::new(scope, &encoded).unwrap();
            retval.set(result.into());
        },
    )
    .unwrap();

    let atob_fn = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut retval: v8::ReturnValue| {
            if args.length() == 0 {
                let empty_string = v8::String::new(scope, "").unwrap();
                retval.set(empty_string.into());
                return;
            }

            let encoded_text = args
                .get(0)
                .to_string(scope)
                .unwrap()
                .to_rust_string_lossy(scope);
            match general_purpose::STANDARD.decode(&encoded_text) {
                Ok(bytes) => {
                    let decoded = String::from_utf8_lossy(&bytes).into_owned();
                    let result = v8::String::new(scope, &decoded).unwrap();
                    retval.set(result.into());
                }
                Err(_) => {
                    let error = v8::String::new(scope, "Invalid base64 string").unwrap();
                    scope.throw_exception(error.into());
                }
            }
        },
    )
    .unwrap();

    let text_encoder_key = v8::String::new(scope, "TextEncoder").unwrap();
    let text_decoder_key = v8::String::new(scope, "TextDecoder").unwrap();
    let btoa_key = v8::String::new(scope, "btoa").unwrap();
    let atob_key = v8::String::new(scope, "atob").unwrap();

    global.set(scope, text_encoder_key.into(), text_encoder_fn.into());
    global.set(scope, text_decoder_key.into(), text_decoder_fn.into());
    global.set(scope, btoa_key.into(), btoa_fn.into());
    global.set(scope, atob_key.into(), atob_fn.into());
}
