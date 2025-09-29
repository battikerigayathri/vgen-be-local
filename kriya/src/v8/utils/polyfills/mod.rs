pub mod base64;
pub mod console;
pub mod crypto;
pub mod docx_templates;
pub mod encoding;
pub mod error_handler;
pub mod fetch;
pub mod file_reader;
pub mod generate_embedding;
pub mod hybrid_vector_search;
pub mod json;
pub mod promises;
pub mod query_records;
pub mod query_vector_free_search;
pub mod timers;
pub mod url;
pub mod vector_query;

// Re-export all the setup functions for easy access
pub use base64::setup_base64_to_buffer;
pub use console::setup_console;
pub use crypto::setup_crypto;
pub use docx_templates::setup_docx_templates;
pub use encoding::setup_text_encoder_decoder;
pub use error_handler::setup_global_error_handler;
pub use fetch::setup_fetch;
pub use file_reader::setup_file_reader;
pub use generate_embedding::setup_generate_embedding;
pub use hybrid_vector_search::setup_hybrid_vector_search;
pub use json::setup_json;
pub use promises::{
    create_async_function, create_promise_resolver, resolve_promise_with_result,
    setup_async_await_support, setup_enhanced_promise_support, setup_promise,
};
pub use query_records::setup_query_records;
pub use query_vector_free_search::setup_query_vector_free_search;
pub use timers::{setup_advanced_timers, setup_timers};
pub use url::setup_url_apis;
pub use vector_query::setup_vector_query;
