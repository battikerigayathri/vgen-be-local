use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    routing::{get, post},
};
use dotenvy::dotenv;
use routes::Routes;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use tracing::info;
mod llm;
mod routes;

mod utils;
use deadpool_redis::{Pool, Runtime};
use llm::{Llm, OpenAI};

use crate::llm::Gemini;

#[derive(Serialize)]
#[allow(dead_code)]
struct SuccessResponse {
    data: serde_json::Value,
}

#[derive(Clone)]
struct AppState {
    llm: Arc<dyn Llm + Send + Sync>,
    gemini: Arc<dyn Llm + Send + Sync>,
    redis: Pool,
    guard_rails_server: String,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct LLMRequest {
    question: String,
    context: Option<String>,
}

#[allow(dead_code)]
async fn health_check()
-> Result<Json<SuccessResponse>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    info!("Received health check request");

    // Simulate a failed health check with a JSON error body
    // let error_body = json!({
    //     "error": "Internal Server Error",
    //     "status": "unhealthy"
    // });

    // Err((
    //     axum::http::StatusCode::INTERNAL_SERVER_ERROR,
    //     Json(error_body),
    // ));

    let successs = SuccessResponse {
        data: json!({
            "status": "Healthy"
        }),
    };

    Ok(Json(successs))
}
#[allow(dead_code)]
async fn llm_handler(
    State(state): State<AppState>,
    Json(question): Json<LLMRequest>,
) -> Result<Json<SuccessResponse>, (axum::http::StatusCode, Json<serde_json::Value>)> {
    println!("Received LLM request: {:?}", question.question);
    // Call LLM and return a dummy response for now
    let llm = &state.llm;
    let answer = llm
        .answer_question(
            &question.question,
            question
                .context
                .as_deref()
                .unwrap_or("You are a helpful assistant"),
            None,
        )
        .await
        .unwrap();
    let response = SuccessResponse {
        data: json!({
            "Agent": answer
        }),
    };
    Ok(Json(response))
}

#[derive(Deserialize)]
#[allow(dead_code)]
pub struct ChatRequest {
    question: String,
}

// async fn embed_handler(
//     State(state): State<AppState>,
//     Json(payload): Json<LLMRequest>,
// ) -> Result<Json<SuccessResponse>, (axum::http::StatusCode, Json<serde_json::Value>)> {
//     println!("Received embedding request: {:?}", payload.question);
//     // Call LLM and return a dummy response for now
//     let llm = &state.llm;
//     let embedding_values = llm.get_embedding(&payload.question).await.unwrap();

//     let embedding_string = embedding_values
//         .iter()
//         .map(|&value| value.to_string())
//         .collect::<Vec<String>>()
//         .join(", ");

//     let response = SuccessResponse {
//         data: json!({
//             "embed":embedding_string
//         }),
//     };
//     Ok(Json(response))
// }

// async fn validate_chat_request(
//     State(state): State<AppState>,
//     Json(payload): Json<ChatRequest>,
// ) -> Result<Json<SuccessResponse>, (axum::http::StatusCode, Json<serde_json::Value>)> {
//     info!("Chat request : {:?}", payload.question);
//     let successs = SuccessResponse {
//         data: serde_json::json!({
//             "status": "Healthy"
//         }),
//     };
//     Ok(Json(successs))
// }

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();
    tracing_subscriber::fmt::init();
    info!("Starting Prajna Axum server on 127.0.0.1:5331");

    // let openai_api_key = std::env::var("OPENAI_API_KEY").expect("OPENAI_API_KEY must be set");
    let openai = OpenAI::new();
    let shared_llm: Arc<dyn Llm + Send + Sync> = Arc::new(openai);
    let gemini_llm: Arc<dyn Llm + Send + Sync> = Arc::new(Gemini::new());
    let redis_url =
        std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());
    let pool = deadpool_redis::Config::from_url(redis_url).create_pool(Some(Runtime::Tokio1))?;
    let guard_rails_server = std::env::var("GUARDRAILS_SERVER")
        .unwrap_or_else(|_| "http://localhost:8000".to_string());
    let app_state = AppState {
        llm: shared_llm,
        gemini: gemini_llm,
        redis: pool,
        guard_rails_server: guard_rails_server.clone()
    };

    let app = Router::new()
        .route("/", get(Routes::health_check))
        // .route("/llm", post(llm_handler))
        // .route("/embed", post(embed_handler))
        .route(
            "/validate-chat-request/chat/{chat_id}/session/{session_id}",
            post(Routes::validate_chat_request),
        )
        .route(
            "/validate-general-chat-request/chat/{chat_id}/session/{session_id}",
            post(Routes::validate_general_chat_request),
        )
        .route("/compose-steps", post(Routes::user_query))
        .route(
            "/compose-answer-from-agent-response",
            post(Routes::answer_compose_agent_response),
        )
        .route("/ask-llm-structured", post(Routes::ask_llm_structured))
        .route("/extract-content", post(Routes::extract_content_from_file))
        .route("/guard-rails", post(Routes::guard_rails))
        .route("/voice-text", post(Routes::voice_text))
        .route("/generate-embedding", post(Routes::generate_embedding))
        .route("/gemini-multimedia-structured-output", post(Routes::gemini_multimedia_structured_output))
        .route("/openai-multimedia-structured-output", post(Routes::openai_multimedia_structured_output))
        .layer(DefaultBodyLimit::max(100 * 1024 * 1024)) // 100MB body limit for large audio files
        .with_state(app_state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:5331")
        .await
        .unwrap();

    axum::serve(listener, app.into_make_service()).await?;

    Ok(())
}
