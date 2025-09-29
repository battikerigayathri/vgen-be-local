mod a2a;
mod mcp;
mod routes;
mod utils;
pub mod v8;
use a2a::server::{AgentServer, AppState};
use axum::{
    Router,
    routing::{get, post},
};
use deadpool_redis::Runtime;
use routes::Routes;
use serde::{Deserialize, Serialize};
use tracing::info; // Import StreamExt to use the `next` method

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResponseEvent {
    pub message: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();
    info!("Starting Kriya Axum server on 127.0.0.1:9319");
    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| {
        info!("Failed to get REDIS_URL from env. Falling back to default");
        "redis://localhost:6379".to_string()
    });
    let pool = deadpool_redis::Config::from_url(redis_url).create_pool(Some(Runtime::Tokio1))?;

    let app_state = AppState {
        _agent_server: AgentServer::new(),
        redis: pool,
    };
    let app = Router::new()
        .route(
            "/validate-create-agent",
            post(Routes::validate_create_agent),
        )
        .route("/validate-create-tool", post(Routes::validate_create_tool))
        .route("/get-agent-card/{agent_slug}", post(Routes::get_agent_card))
        .route("/structure-agent-card", post(Routes::structure_agent_card))
        .route("/execute-steps", post(Routes::execute_steps))
        .route("/execute-skill", post(Routes::execute_skill))
        .route("/mcp-client", post(Routes::mcp_client))
        .route("/validate-create-hitl", post(Routes::validate_create_hitl))
        .route("/get-status-value", get(Routes::get_status_value))
        .route(
            "/get-marketplace-agent/{user_id}",
            get(Routes::get_marketplace_agent_value),
        )
        .route(
            "/compose-market-place-agents",
            get(Routes::compose_market_place_agents),
        )
        .route(
            "/create-agent-access-request",
            post(Routes::create_agent_access_request),
        )
        .route(
            "/get-agent-details/{agent}/{user_id}",
            get(Routes::get_agent_details),
        )
        .route(
            "/compose-agent-details",
            get(Routes::compose_agent_details),
        )
        .with_state(app_state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:9319")
        .await
        .unwrap();

    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}
