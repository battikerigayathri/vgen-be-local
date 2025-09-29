mod authz;
mod gateway;
mod ratelimit;
use axum::extract::DefaultBodyLimit;
use axum::http::Method;
use gateway::{AppState, Event};
use rdkafka::config::ClientConfig;
use rdkafka::consumer::{Consumer, StreamConsumer};
use rdkafka::message::Message as KafkaMessage;
use rdkafka::producer::FutureProducer;
use serde::Deserialize;
use serde_yaml;
use std::collections::HashMap;
use std::fs;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::{Mutex, oneshot};
use tokio_stream::StreamExt;
use tower_governor::GovernorLayer;
use tower_http::cors::{Any, CorsLayer};
use tracing::info;
use deadpool_redis::Runtime;

#[derive(Debug, Deserialize)]
#[allow(dead_code)]

struct TantraConfig {
    server: Option<ServerConfig>,
    kafka: Option<KafkaConfig>,
    ratelimit: Option<ratelimit::RateLimitConfig>,
    routes: Vec<gateway::RouteConfig>,
}

#[derive(Debug, Deserialize, Clone)]
struct ServerConfig {
    port: Option<u16>,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(dead_code)]
struct KafkaConfig {
    brokers: Option<String>,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    dotenvy::dotenv().ok();

    // Load route configurations from tantra.yaml
    let config_file = fs::read_to_string("tantra.yaml").expect("Unable to read tantra.yaml");
    let tantra_config: TantraConfig =
        serde_yaml::from_str(&config_file).expect("Unable to parse tantra.yaml");

    let server_config = tantra_config.server.clone();
    let route_configs = tantra_config.routes;

    let kafka_broker = std::env::var("KAFKA_BROKER").unwrap_or("0.0.0.0:9092".to_owned());

    let consumer: StreamConsumer = ClientConfig::new()
        .set("group.id", "event_group")
        .set("bootstrap.servers", &kafka_broker)
        .set("enable.partition.eof", "false")
        .set("session.timeout.ms", "6000")
        .set("enable.auto.commit", "true")
        .set("auto.offset.reset", "earliest")
        .set("fetch.max.bytes", "104857600") // 100MB - controls max data per fetch request
        .set("fetch.message.max.bytes", "104857600") // 100MB - max size per message
        .set("receive.message.max.bytes", "114958976") // 100MB + 1024 bytes buffer
        .create()
        .unwrap();

    consumer.subscribe(&["response"]).unwrap();

    let response_map: Arc<Mutex<HashMap<String, oneshot::Sender<Event>>>> =
        Arc::new(Mutex::new(HashMap::new()));

    let consumer_map = Arc::clone(&response_map);
    tokio::spawn(async move {
        let mut stream = consumer.stream();
        while let Some(Ok(m)) = stream.next().await {
            if let Some(payload) = m.payload() {
                if let Ok(json_value) = serde_json::from_slice::<Event>(payload) {
                    if let Some(sender) =
                        consumer_map.lock().await.remove(&json_value.correlation_id)
                    {
                        info!("Sending event to channel: {:?}", json_value);
                        let _ = sender.send(json_value);
                    }
                }
            }
        }
    });

    let producer: FutureProducer = ClientConfig::new()
        .set("bootstrap.servers", &kafka_broker)
        .set("batch.size", "65536") // Set batch size for improved throughput
        .set("linger.ms", "5") // Introduce a slight delay to allow for batching
        .set("compression.type", "snappy") // Enable compression for better network efficiency
        .set("acks", "1") // Faster writes by acknowledging after the leader replica
        .set("message.max.bytes", "104857600") // 20MB
        .create()
        .unwrap();

    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| {
        info!("Failed to get REDIS_URL from env. Falling back to default");
        "redis://localhost:6379".to_string()
    });
    let pool = deadpool_redis::Config::from_url(redis_url)
        .create_pool(Some(Runtime::Tokio1))
        .expect("Failed to create Redis pool");


    let state = AppState {
        producer,
        response_map,
        redis: pool,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::OPTIONS,
            Method::PUT,
            Method::DELETE,
        ])
        .allow_headers(Any);

    let ratelimit_config = tantra_config.ratelimit.unwrap_or_default();
    let mut app = gateway::create_routes(route_configs, state.clone())
        .layer(cors)
        .layer(DefaultBodyLimit::max(100 * 1024 * 1024)) // 100MB body limit
        .with_state(state);

    // Apply rate limiting if enabled
    if let Some(rate_limit_config) = ratelimit::create_rate_limit_config(&ratelimit_config) {
        app = app.layer(GovernorLayer {
            config: rate_limit_config,
        });
    }

    // Add unauthorized rate limiter to request extensions if enabled
    if let Some(unauthorized_limiter) =
        ratelimit::create_unauthorized_rate_limiter(&ratelimit_config)
    {
        app = app.layer(axum::middleware::from_fn(
            move |mut req: axum::extract::Request, next: axum::middleware::Next| {
                let limiter = unauthorized_limiter.clone();
                async move {
                    req.extensions_mut().insert(limiter);
                    next.run(req).await
                }
            },
        ));
    }

    let addr = SocketAddr::from((
        [127, 0, 0, 1],
        server_config.as_ref().unwrap().port.unwrap_or(3000),
    ));
    println!("Listening on {}", addr);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .unwrap();
}
