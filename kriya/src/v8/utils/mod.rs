use rusty_v8 as v8;

pub mod polyfills;

use polyfills::{
    create_async_function, create_promise_resolver, resolve_promise_with_result,
    setup_advanced_timers, setup_async_await_support, setup_base64_to_buffer, setup_console,
    setup_crypto, setup_docx_templates,setup_enhanced_promise_support, setup_fetch, setup_file_reader,
    setup_generate_embedding, setup_global_error_handler, setup_json, setup_promise,
    setup_query_records, setup_text_encoder_decoder, setup_timers, setup_url_apis,
    setup_vector_query, setup_hybrid_vector_search, setup_query_vector_free_search
};

pub struct V8Utils {}

impl V8Utils {
    pub fn new() -> Self {
        Self {}
    }

    pub fn setup_polyfills(&self, scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
        // Setup all polyfills using the modular structure
        setup_console(scope, global);
        setup_fetch(scope, global);
        setup_promise(scope, global);
        setup_timers(scope, global);
        setup_json(scope, global);
        setup_crypto(scope, global);
        setup_text_encoder_decoder(scope, global);
        setup_advanced_timers(scope, global);
        setup_url_apis(scope, global);
        setup_async_await_support(scope, global);
        setup_file_reader(scope, global);
        setup_docx_templates(scope, global);
        setup_base64_to_buffer(scope, global);
        setup_vector_query(scope, global);
        setup_hybrid_vector_search(scope, global);
        setup_query_vector_free_search(scope, global);
        setup_query_records(scope, global);
        setup_generate_embedding(scope, global);
        setup_enhanced_promise_support(scope, global);
        setup_global_error_handler(scope, global);
    }

    pub fn create_promise_resolver<'a>(
        &self,
        scope: &mut v8::HandleScope<'a>,
    ) -> (
        v8::Local<'a, v8::Promise>,
        v8::Local<'a, v8::PromiseResolver>,
    ) {
        create_promise_resolver(scope)
    }

    pub fn create_async_function<'a, F>(
        &self,
        scope: &mut v8::HandleScope<'a>,
        callback: F,
    ) -> v8::Local<'a, v8::Function>
    where
        F: Fn(&mut v8::HandleScope, v8::FunctionCallbackArguments, v8::ReturnValue)
            + Copy
            + 'static,
    {
        create_async_function(scope, callback)
    }

    pub fn setup_advanced_timers(
        &self,
        scope: &mut v8::HandleScope,
        global: v8::Local<v8::Object>,
    ) {
        setup_advanced_timers(scope, global);
    }

    pub fn setup_url_apis(&self, scope: &mut v8::HandleScope, global: v8::Local<v8::Object>) {
        setup_url_apis(scope, global);
    }

    pub fn setup_async_await_support(
        &self,
        scope: &mut v8::HandleScope,
        global: v8::Local<v8::Object>,
    ) {
        setup_async_await_support(scope, global);
    }

    pub fn setup_global_error_handler(
        &self,
        scope: &mut v8::HandleScope,
        global: v8::Local<v8::Object>,
    ) {
        setup_global_error_handler(scope, global);
    }

    /// Enhanced promise resolution for top-level await support
    pub fn resolve_promise_with_result<'a>(
        &self,
        scope: &mut v8::HandleScope<'a>,
        promise: v8::Local<v8::Promise>,
    ) -> Option<v8::Local<'a, v8::Value>> {
        resolve_promise_with_result(scope, promise)
    }

    /// Setup enhanced promise handling for top-level await
    pub fn setup_enhanced_promise_support(
        &self,
        scope: &mut v8::HandleScope,
        global: v8::Local<v8::Object>,
    ) {
        setup_enhanced_promise_support(scope, global);
    }
}

pub fn create_enhanced_v8_context() -> Result<(v8::OwnedIsolate, v8::Global<v8::Context>), String> {
    let platform = v8::new_default_platform(0, false).make_shared();
    v8::V8::initialize_platform(platform);
    v8::V8::initialize();

    let mut isolate = v8::Isolate::new(Default::default());

    let context = {
        let handle_scope = &mut v8::HandleScope::new(&mut isolate);
        let context = v8::Context::new(handle_scope);
        let scope = &mut v8::ContextScope::new(handle_scope, context);

        let global = context.global(scope);
        let utils = V8Utils::new();

        // Setup all polyfills
        utils.setup_polyfills(scope, global);
        utils.setup_advanced_timers(scope, global);
        utils.setup_url_apis(scope, global);
        utils.setup_async_await_support(scope, global);
        utils.setup_global_error_handler(scope, global);

        v8::Global::new(scope, context)
    };

    Ok((isolate, context))
}
