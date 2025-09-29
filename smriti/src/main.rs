mod db;
mod routes;
mod vec_db;
use axum::extract::DefaultBodyLimit;
use axum::routing::{delete, put};
use axum::{Router, routing::post};
use db::mongo::MongoDB;
use dotenvy::dotenv;
use routes::{AppState, Routes};
use std::sync::Arc;
use tracing::info;
use vec_db::elastic::ElasticVectorDb;
use vec_db::vec_impl::VectorDb;
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();
    tracing_subscriber::fmt::init();
    info!("Starting Smriti Axum server on 127.0.0.1:6222");

    // let openai_api_key = std::env::var("OPENAI_API_KEY").expect("OPENAI_API_KEY must be set");
    let qdrant_db = ElasticVectorDb::new();
    let qdrant_inst: Arc<dyn VectorDb + Send + Sync> = Arc::new(qdrant_db);

    let app_state = AppState {
        vector: qdrant_inst,
        db: Arc::new(MongoDB::new().await),
    };

    let app = Router::new()
        .route(
            "/vector/create-collection",
            post(Routes::create_vec_collection),
        )
        .route("/vector/insert-vector", post(Routes::insert_vector))
        .route("/vector/bulk-insert", post(Routes::bulk_insert_vector))
        .route("/vector/query-record", post(Routes::query_vector_record))
        .route("/db/create-collection", post(Routes::create_collection))
        .route("/db/create-record", post(Routes::create_record))
        .route("/db/get-record", post(Routes::get_record))
        .route("/db/query-records", post(Routes::query_records))
        .route("/db/delete-record", delete(Routes::delete_record))
        .route("/db/update-record", put(Routes::update_record))
        .route("/db/query-vector-hybrid", post(Routes::query_vector_record_hybrid))
        .route("/db/query-vector-free-search", post(Routes::query_vector_free_search))
        .layer(DefaultBodyLimit::max(100 * 1024 * 1024)) // 100MB body limit for large audio files
        .with_state(app_state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:6222")
        .await
        .unwrap();

    axum::serve(listener, app.into_make_service()).await?;

    Ok(())
}
