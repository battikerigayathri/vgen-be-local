use base64::{Engine as _, engine::general_purpose};
use rusty_v8 as v8;

pub fn setup_base64_to_buffer(scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
    let base64_to_buffer = v8::Function::new(
        scope,
        |scope: &mut v8::HandleScope,
         args: v8::FunctionCallbackArguments,
         mut ret: v8::ReturnValue| {
            if args.length() < 1 {
                let error =
                    v8::String::new(scope, "base64ToBuffer requires a base64 string parameter")
                        .unwrap();
                scope.throw_exception(error.into());
                return;
            }

            let base64_str = args.get(0).to_rust_string_lossy(scope);

            // Decode base64 string to bytes
            let buffer_data = match general_purpose::STANDARD.decode(&base64_str) {
                Ok(data) => data,
                Err(err) => {
                    let error_msg = format!("Failed to decode base64: {}", err);
                    let error = v8::String::new(scope, &error_msg).unwrap();
                    scope.throw_exception(error.into());
                    return;
                }
            };

            // Create a new ArrayBuffer
            let array_buffer = v8::ArrayBuffer::new(scope, buffer_data.len());
            let backing_store = array_buffer.get_backing_store();

            // Copy data to the ArrayBuffer
            if !backing_store.data().is_null() {
                unsafe {
                    let dest_ptr = backing_store.data() as *mut u8;
                    std::ptr::copy_nonoverlapping(
                        buffer_data.as_ptr(),
                        dest_ptr,
                        buffer_data.len(),
                    );
                }
            }

            // Create Uint8Array from ArrayBuffer
            let uint8_array =
                v8::Uint8Array::new(scope, array_buffer, 0, buffer_data.len()).unwrap();
            ret.set(uint8_array.into());
        },
    )
    .unwrap();

    let base64_key = v8::String::new(scope, "base64ToBuffer").unwrap();
    global.set(scope, base64_key.into(), base64_to_buffer.into());
}
