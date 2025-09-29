use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    middleware,
    response::IntoResponse,
    routing::{get, post},
};
use deadpool_redis::redis::cmd;
use rdkafka::producer::{FutureProducer, FutureRecord};
use reqwest;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, oneshot};
use tokio::time::{Duration, timeout};
use tracing::{error, info};
use uuid::Uuid;

#[derive(Serialize)]
pub struct PayloadResponse {
    pub data: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routing: Option<serde_json::Value>,
}
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct MeQueryRequest {
    pub query: String,
    pub variables: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct RouteConfig {
    pub path: String,
    pub event_name: String,
    pub kafka_topic: String,
    pub description: String,
    #[serde(rename = "method", default = "default_method")]
    pub method: String,
    pub request_schema: Option<String>,
    pub response_schema: Option<String>,
    #[serde(rename = "authentication", default = "authentication")]
    pub authentication: bool,
}

fn authentication() -> bool {
    true
}

fn default_method() -> String {
    "GET".to_string()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum EventType {
    Initialized,
    InProgress,
    ResponseError,
    ResponseSuccess,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub initiated_by: String,
    pub correlation_id: String,
    pub event_type: EventType,
    pub router: RouterParams,
    pub payload: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RouterParams {
    pub path_params: HashMap<String, String>,
    pub query_params: HashMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Body {
    #[serde(flatten)]
    pub data: HashMap<String, serde_json::Value>,
}

#[derive(Clone)]
pub struct AppState {
    pub producer: FutureProducer,
    pub response_map: Arc<Mutex<HashMap<String, oneshot::Sender<Event>>>>,
    pub redis: deadpool_redis::Pool,
}

async fn push_event_to_kafka(
    event: Event,
    producer: &FutureProducer,
    config: &RouteConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync + 'static>> {
    let payload = serde_json::to_string(&event)?.into_bytes();
    info!("Push event to Kafka {:?}", payload);
    producer
        .send(
            FutureRecord::to(&config.kafka_topic)
                .payload(&payload)
                .key(&config.event_name),
            std::time::Duration::from_secs(0),
        )
        .await
        .map_err(|(kafka_error, _)| {
            error!("Kafka Error : {:?}", kafka_error);
            kafka_error
        })?;

    Ok(())
}

pub async fn get_roc_session_push_to_redis(
    session: String,
    redis: deadpool_redis::Pool,
) -> Result<(), (StatusCode, Json<PayloadResponse>)> {
    if session != "" {
        let mut conn = match redis.get().await {
            Ok(conn) => conn,
            Err(e) => {
                error!("Failed to get Redis connection: {}", e);
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({ "error": "Failed to connect to Redis" }),
                        routing: None,
                    }),
                ));
            }
        };

        // Check if session already exists in Redis
        let existing_session: String = cmd("GET")
            .arg(&session)
            .query_async(&mut conn)
            .await
            .unwrap_or_else(|_| "".to_string());

        if !existing_session.is_empty() {
            info!("Session already exists in Redis. Skipping fetch.");
            return Ok(());
        }

        info!(
            "Fetching user details from ROC backend for session: {}",
            session
        );
        let roc_backend_url =
            std::env::var("ROC_BACKEND_URL").unwrap_or_else(|_| "ROC URL".to_string());
        let client = reqwest::Client::new();
        let query_request = MeQueryRequest {
            query: r#"query Me {
                me {
                    id
                    firstName
                    email
                    description
                    country
                    businessType
                    isActive
                    lastName
                    phoneNo
                    region
                    type
                    role
                    zipcode
                    preferredLanguage
                    roleAttribute {
                    id
                    value {
                        id
                        label
                        type
                    }
                    roleAttributeConfigId {
                        id
                        appId {
                        id
                        name
                        slug
                        }
                        description
                        name
                        slug
                    }
                    }
                    userAttributes {
                    id
                    appId {
                        id
                        name
                    }
                    value
                    userAttributeConfigId {
                        id
                        name
                        slug
                        type
                        defaultValue
                    }
                    }
                    isAdminOf {
                    description
                    id
                    adminConfigId {
                        id
                        formulae {
                        id
                        leftObj
                        leftValue
                        operator
                        rightType
                        rightValue
                        }
                        description
                        name
                        slug
                    }
                    }
                }
                }
                "#
            .to_string(),
            variables: None,
        };
        let response = match client
            .post(&roc_backend_url)
            .header("session", &session)
            .header("x-api-key", "121")
            .header("Content-Type", "application/json")
            .json(&query_request)
            .send()
            .await
        {
            Ok(response) => response,
            Err(e) => {
                error!("Failed to call GraphQL list roles API: {}", e);
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": format!("Failed to call GraphQL API: {}", e)
                        }),
                        routing: None,
                    }),
                ));
            }
        };

        let status = response.status();
        info!("GraphQL list roles response status: {}", status);

        // Check if HTTP status is successful
        if !status.is_success() {
            error!("GraphQL API returned non-success status: {}", status);
            return Err((
                StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                Json(PayloadResponse {
                    data: json!({
                        "success": false,
                        "error": format!("GraphQL API returned status: {}", status)
                    }),
                    routing: None,
                }),
            ));
        }

        // Parse the response body
        let response_text = match response.text().await {
            Ok(text) => text,
            Err(e) => {
                error!("Failed to read response body: {}", e);
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": format!("Failed to read response: {}", e)
                        }),
                        routing: None,
                    }),
                ));
            }
        };

        // Parse JSON response
        let response_json: serde_json::Value = match serde_json::from_str(&response_text) {
            Ok(json) => json,
            Err(e) => {
                error!("Failed to parse JSON response: {}", e);
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": format!("Failed to parse JSON: {}", e)
                        }),
                        routing: None,
                    }),
                ));
            }
        };

        // Check for GraphQL errors
        if let Some(errors) = response_json.get("errors") {
            error!("GraphQL errors: {}", errors);
            return Err((
                StatusCode::BAD_REQUEST,
                Json(PayloadResponse {
                    data: json!({
                        "success": false,
                        "error": errors
                    }),
                    routing: None,
                }),
            ));
        }

        // Extract the 'me' object
        let me_object = response_json
            .get("data")
            .and_then(|data| data.get("me"))
            .cloned();

        match me_object {
            Some(me) if !me.is_null() => {
                info!("Successfully retrieved me object: {}", me);

                let mut conn = match redis.get().await {
                    Ok(conn) => conn,
                    Err(e) => {
                        error!("Failed to get Redis connection: {}", e);
                        return Err((
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(PayloadResponse {
                                data: json!({ "error": "Failed to connect to Redis" }),
                                routing: None,
                            }),
                        ));
                    }
                };
                let me_json = match serde_json::to_string(&me) {
                    Ok(json) => json,
                    Err(e) => {
                        error!("Failed to serialize me object: {}", e);
                        return Err((
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(PayloadResponse {
                                data: json!({ "error": "Failed to serialize user data" }),
                                routing: None,
                            }),
                        ));
                    }
                };

                if let Err(e) = cmd("SET")
                    .arg(session)
                    .arg(me_json)
                    .query_async::<()>(&mut conn)
                    .await
                {
                    error!("Failed to store execution state in Redis: {}", e);
                    return Err((
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(PayloadResponse {
                            data: json!({ "error": "Failed to store session in Redis" }),
                            routing: None,
                        }),
                    ));
                }
            }
            _ => {
                error!("Me object is null or missing");
                return Err((
                    StatusCode::NOT_FOUND,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": "Me object is null or missing"
                        }),
                        routing: None,
                    }),
                ));
            }
        }
    }
    Ok(())
}

pub async fn get_method(
    State(state): State<AppState>,
    Json(route_config): Json<RouteConfig>,
    path: HashMap<String, String>,
    headers: axum::http::HeaderMap,
) -> impl IntoResponse {
    let correlation_id = Uuid::new_v4().to_string();
    let roc_session = headers.get("roc-session");
    let mut map = HashMap::new();
    map.insert(
        "session".to_string(),
        roc_session
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string(),
    );

    get_roc_session_push_to_redis(
        roc_session
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string(),
        state.redis.clone(),
    )
    .await
    .unwrap_or(());
    let event = Event {
        initiated_by: "Tantra".to_string(),
        correlation_id: correlation_id.clone(),
        event_type: EventType::Initialized,
        router: RouterParams {
            path_params: path,
            query_params: map,
        },
        payload: json!({}),
    };

    let (tx, rx) = oneshot::channel();
    state
        .response_map
        .lock()
        .await
        .insert(correlation_id.clone(), tx);

    // println!("Publishing event to Kafka...");
    if let Err(e) = push_event_to_kafka(event, &state.producer, &route_config).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Failed to send event: {}", e) })),
        );
    }

    match timeout(Duration::from_secs(120), rx).await {
        Ok(Ok(response_msg)) => match response_msg.event_type {
            EventType::ResponseError => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": response_msg.payload })),
            ),
            EventType::ResponseSuccess => (
                StatusCode::OK,
                Json(json!({ "data": response_msg.payload })),
            ),
            _ => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "Unexpected event type." })),
            ),
        },
        _ => (
            StatusCode::GATEWAY_TIMEOUT,
            Json(json!({ "error": "Timed out waiting for response." })),
        ),
    }
}

pub async fn post_method(
    State(state): State<AppState>,
    Json(route_config): Json<RouteConfig>,
    Json(body): Json<Body>,
    path: HashMap<String, String>,
    headers: axum::http::HeaderMap,
) -> impl IntoResponse {
    let correlation_id = Uuid::new_v4().to_string();
    let roc_session = headers.get("roc-session");
    let mut map = HashMap::new();
    if let Some(session) = roc_session.and_then(|v| v.to_str().ok()) {
        map.insert("session".to_string(), session.to_string());
    }

    get_roc_session_push_to_redis(
        roc_session
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string(),
        state.redis.clone(),
    )
    .await
    .unwrap_or(());

    let event = Event {
        initiated_by: "Tantra".to_string(),
        correlation_id: correlation_id.clone(),
        event_type: EventType::Initialized,
        router: RouterParams {
            path_params: path,
            query_params: map, // Placeholder for query params, can be populated as needed
        },
        payload: serde_json::Value::Object(serde_json::Map::from_iter(body.data.clone())),
    };

    println!("Full body: {:?}", event);

    let (tx, rx) = oneshot::channel();
    state
        .response_map
        .lock()
        .await
        .insert(correlation_id.clone(), tx);

    // println!("Publishing event to Kafka...");
    if let Err(e) = push_event_to_kafka(event, &state.producer, &route_config).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": format!("Failed to send event: {}", e) })),
        );
    }

    match timeout(Duration::from_secs(120), rx).await {
        Ok(Ok(response_msg)) => match response_msg.event_type {
            EventType::ResponseError => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": response_msg.payload })),
            ),
            EventType::ResponseSuccess => (
                StatusCode::OK,
                Json(json!({ "data": response_msg.payload })),
            ),
            _ => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "Unexpected event type." })),
            ),
        },
        _ => (
            StatusCode::GATEWAY_TIMEOUT,
            Json(json!({ "error": "Timed out waiting for response." })),
        ),
    }
}

pub fn create_routes(config: Vec<RouteConfig>, state: AppState) -> Router<AppState> {
    let mut router = Router::new().with_state(state);

    for route_config in config {
        let path = route_config.path.clone();
        let route_config_clone = route_config.clone();

        let route = match route_config.method.as_str() {
            "POST" => post(
                move |state: State<AppState>,
                      Path(path): Path<HashMap<String, String>>,
                      headers: axum::http::HeaderMap,
                      body: Json<_>| async move {
                    post_method(state, Json(route_config_clone), body, path, headers)
                        .await
                        .into_response()
                },
            ),
            _ => get(
                move |state: State<AppState>,
                      Path(path): Path<HashMap<String, String>>,
                      headers: axum::http::HeaderMap| async move {
                    get_method(state, Json(route_config_clone), path, headers)
                        .await
                        .into_response()
                },
            ),
        };

        // Apply auth middleware only if authentication is true or not set (default to true)
        let route = if route_config.authentication {
            route.route_layer(middleware::from_fn(crate::authz::auth_middleware))
        } else {
            route
        };

        router = router.route(&path, route);
    }

    router
}
