mod config;
mod event_handler;
mod redis_kafka_bridge;
mod redis_publisher;
mod redis_subscriber;

use config::{AnuchaConfig, RouteConfig};
use event_handler::EventHandler;
use std::collections::HashMap;
use std::env;
use std::fs::File;
use std::sync::Arc;

use rdkafka::config::ClientConfig;
use rdkafka::consumer::{Consumer, StreamConsumer};
use rdkafka::message::Message as KafkaMessage;
use rdkafka::producer::{FutureProducer, FutureRecord};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio_stream::StreamExt;
use tracing::{error, info, warn};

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

impl Default for RouterParams {
    fn default() -> Self {
        RouterParams {
            path_params: HashMap::new(),
            query_params: HashMap::new(),
        }
    }
}

use dotenvy::dotenv;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv()?;
    tracing_subscriber::fmt::init();
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <config_file>", args[0]);
        std::process::exit(1);
    }
    let file = File::open(&args[1])?;
    let config: AnuchaConfig = serde_yaml::from_reader(file)?;

    let handler = Arc::new(event_handler::HttpEventHandler);

    // Check if PubSub is configured and create Redis publisher
    let redis_publisher = redis_publisher::RedisPublisher::new(&config).await?;

    if let Some(redis_pub) = redis_publisher {
        info!("Redis publisher initialized for response handling");

        // Start Redis subscriber to handle incoming Redis requests
        let redis_publisher_arc = Arc::new(redis_pub.clone());
        let redis_subscriber =
            redis_subscriber::RedisSubscriber::new(&config, Arc::clone(&redis_publisher_arc))
                .await?;

        if let Some(subscriber) = redis_subscriber {
            info!("Redis subscriber initialized for request handling");

            // Start Redis subscriber in a separate task
            let subscriber = Arc::new(subscriber);
            let subscriber_handle = {
                let subscriber_clone = Arc::clone(&subscriber);
                tokio::spawn(async move {
                    if let Err(e) = subscriber_clone.start().await {
                        error!("Redis subscriber error: {}", e);
                    }
                })
            };

            // Start Kafka handler in a separate task
            let redis_publisher_for_kafka = Some(redis_pub);
            let kafka_handle = tokio::spawn(async move {
                if let Err(e) = run_kafka_handler(config, handler, redis_publisher_for_kafka).await
                {
                    error!("Kafka handler error: {}", e);
                }
            });

            // Wait for both tasks
            tokio::select! {
                result = subscriber_handle => {
                    if let Err(e) = result {
                        error!("Redis subscriber task failed: {}", e);
                    }
                },
                result = kafka_handle => {
                    if let Err(e) = result {
                        error!("Kafka handler task failed: {}", e);
                    }
                }
            }
        } else {
            // No Redis subscriber, just run Kafka handler
            run_kafka_handler(config, handler, Some(redis_pub)).await?;
        }
    } else {
        info!("No Redis configuration found, starting Kafka handler only");
        // Always run the Kafka handler (with optional Redis integration)
        run_kafka_handler(config, handler, None).await?;
    }

    Ok(())
}

async fn run_kafka_handler(
    config: AnuchaConfig,
    handler: Arc<event_handler::HttpEventHandler>,
    redis_publisher: Option<redis_publisher::RedisPublisher>,
) -> Result<(), Box<dyn std::error::Error>> {
    let redis_publisher = redis_publisher.map(Arc::new);
    let broker = env::var("KAFKA_BROKER").unwrap_or("0.0.0.0:9092".to_string());
    // Build a HashMap for faster route lookup
    let route_map: HashMap<String, RouteConfig> = config
        .routes
        .iter()
        .cloned()
        .map(|r| (r.match_event.clone(), r))
        .collect();

    let consumer: StreamConsumer = ClientConfig::new()
        .set("bootstrap.servers", &broker)
        .set("group.id", &config.service_id.clone())
        .set("enable.partition.eof", "false")
        .set("session.timeout.ms", "6000")
        .set("enable.auto.commit", "true")
        .set("fetch.max.bytes", "104857600") // 100MB - controls max data per fetch request
        .set("fetch.message.max.bytes", "104857600") // 100MB - max size per message
        .set("receive.message.max.bytes", "114958976") // 100MB + 1024 bytes buffer
        // .set("linger.ms", "5")
        // .set("batch.num.messages", "1000")
        // .set("compression.type", "lz4")
        .create()?;

    let producer: FutureProducer = ClientConfig::new()
        .set("bootstrap.servers", &broker)
        .set("message.max.bytes", "104857600") // 100MB
        .create()?;
    let topics: Vec<&str> = config
        .dhara
        .input_topics
        .iter()
        .map(|s| s.as_str())
        .collect();
    info!("Subscribing to topics: {:?}", topics);
    consumer.subscribe(&topics)?;

    let mut stream = consumer.stream();

    while let Some(message) = stream.next().await {
        match message {
            Ok(msg) => {
                // Copy key and payload out of msg so they live long enough
                let key = msg
                    .key()
                    .and_then(|k| std::str::from_utf8(k).ok())
                    .map(|s| s.to_owned());
                let payload = msg.payload().map(|p| p.to_vec());
                if let (Some(key), Some(mut payload)) = (key, payload) {
                    if let Ok(event) = simd_json::from_slice::<Event>(&mut payload) {
                        info!("Event parsed {:?}", event);

                        // First, check if this is a direct kafka_to_redis event
                        if let Some(ref redis_pub) = redis_publisher {
                            info!("Checking if event '{}' matches kafka_to_redis mapping", key);
                            let was_redis_handled =
                                redis_pub.handle_kafka_event(&event, &key).await;
                            if was_redis_handled {
                                info!(
                                    "Event '{}' (correlation_id: {}) was handled by direct kafka_to_redis mapping",
                                    key, event.correlation_id
                                );
                                continue; // Skip further processing for this event
                            } else {
                                info!(
                                    "Event '{}' was not handled by kafka_to_redis mapping, proceeding to route processing",
                                    key
                                );
                            }
                        }

                        if let Some(route) = route_map.get(&key) {
                            info!("Found route configuration for event '{}'", key);
                            let mut route_mut = route.clone();
                            let mut route_http = route_mut.http.route.clone();
                            if !event.router.path_params.is_empty() {
                                for (key, value) in event.router.path_params.iter() {
                                    route_http = route_http.replace(&format!("{{{}}}", key), value);
                                }
                                println!("Route HTTP: {}", route_http);
                            }
                            if !event.router.query_params.is_empty() {
                                let query_string: String = event
                                    .router
                                    .query_params
                                    .iter()
                                    .map(|(key, value)| format!("{}={}", key, value))
                                    .collect::<Vec<String>>()
                                    .join("&");
                                route_http = format!("{}?{}", route_http, query_string);
                            }
                            route_mut.http.route = route_http;
                            let handler = Arc::clone(&handler);
                            let route = (route_mut).clone();
                            let producer = producer.clone();
                            let correlation_id = event.correlation_id.clone();
                            let config_clone = config.clone();
                            let redis_publisher_clone = redis_publisher.clone();

                            info!(
                                "Processing event '{}' (correlation_id: {})",
                                key, correlation_id
                            );
                            tokio::spawn(async move {
                                info!("Payload body {:?}", &event.payload);
                                let payload_bytes = serde_json::to_vec(&event.payload).unwrap(); //Take exact payload

                                match handler.handle_event(&route, &payload_bytes).await {
                                    Ok(response) => {
                                        info!("Response {:?}", response);
                                        info!(
                                            "Handled event '{}' (correlation_id: {}) successfully",
                                            key, correlation_id
                                        );

                                        let response_value: serde_json::Value =
                                            serde_json::from_slice(&response).unwrap();
                                        info!("Response value {:?}", response_value);

                                        // Check if this should be published to Redis
                                        if let Some(ref redis_pub) = redis_publisher_clone {
                                            let success_event = Event {
                                                initiated_by: config_clone.service_id.clone(),
                                                correlation_id: correlation_id.clone(),
                                                event_type: EventType::ResponseSuccess,
                                                router: RouterParams {
                                                    path_params: event.router.path_params.clone(),
                                                    query_params: event.router.query_params.clone(),
                                                },
                                                payload: response_value["data"].clone(),
                                            };

                                            let was_redis_handled = redis_pub
                                                .handle_kafka_event(
                                                    &success_event,
                                                    &route.success_event,
                                                )
                                                .await;
                                            if was_redis_handled {
                                                info!(
                                                    "Event '{}' (correlation_id: {}) was handled by Redis publisher",
                                                    key, correlation_id
                                                );
                                                // Skip normal Kafka publishing for this specific correlation_id
                                                return;
                                            }
                                        }

                                        // Check if response contains routing information
                                        if let Some(routing) = response_value.get("routing") {
                                            if let Some(events) =
                                                routing.get("events").and_then(|e| e.as_array())
                                            {
                                                info!(
                                                    "Found dynamic routing info with {} events",
                                                    events.len()
                                                );
                                                for event_config in events {
                                                    let event_key = event_config
                                                        .get("event_key")
                                                        .and_then(|k| k.as_str())
                                                        .unwrap_or(&route.success_event);

                                                    let topics = event_config
                                                        .get("topics")
                                                        .and_then(|t| t.as_array())
                                                        .map(|arr| {
                                                            arr.iter()
                                                                .filter_map(|v| v.as_str())
                                                                .collect::<Vec<_>>()
                                                        })
                                                        .unwrap_or_else(|| {
                                                            route
                                                                .response_topics
                                                                .iter()
                                                                .map(|s| s.as_str())
                                                                .collect()
                                                        });

                                                    info!(
                                                        "Dynamic routing: event_key={}, topics={:?}",
                                                        event_key, topics
                                                    );

                                                    // Prepare success payload with original data (no routing info)
                                                    let success_payload = Event {
                                                        initiated_by: config_clone
                                                            .service_id
                                                            .clone(),
                                                        payload: response_value["data"].clone(),
                                                        event_type: EventType::ResponseSuccess,
                                                        router: RouterParams {
                                                            path_params: event.router.path_params.clone(),
                                                            query_params: event.router.query_params.clone(),
                                                        },
                                                        correlation_id: correlation_id.clone(),
                                                    };
                                                    let success_payload_bytes =
                                                        serde_json::to_vec(&success_payload)
                                                            .unwrap();

                                                    for topic in topics {
                                                        let record = FutureRecord::to(topic)
                                                            .payload(&success_payload_bytes)
                                                            .key(event_key);
                                                        if let Err(e) = producer
                                                            .send(record, Duration::from_secs(0))
                                                            .await
                                                        {
                                                            error!(
                                                                "Failed to send dynamic response for event '{}' (correlation_id: {}) to topic '{}': {:?}",
                                                                key, correlation_id, topic, e
                                                            );
                                                        } else {
                                                            info!(
                                                                "Dynamic response sent for event '{}' (correlation_id: {}) to topic '{}' with key '{}'",
                                                                key,
                                                                correlation_id,
                                                                topic,
                                                                event_key
                                                            );
                                                        }
                                                    }
                                                }
                                            } else {
                                                info!(
                                                    "No events array found in routing info, falling back to static routing"
                                                );
                                                // Fall back to static routing
                                                for topic in &route.response_topics {
                                                    let success_payload = Event {
                                                        initiated_by: config_clone
                                                            .service_id
                                                            .clone(),
                                                        payload: response_value["data"].clone(),
                                                        event_type: EventType::ResponseSuccess,
                                                        router: RouterParams {
                                                            path_params: event.router.path_params.clone(),
                                                            query_params: event.router.query_params.clone(),
                                                        },
                                                        correlation_id: correlation_id.clone(),
                                                    };
                                                    let success_payload_bytes =
                                                        serde_json::to_vec(&success_payload)
                                                            .unwrap();
                                                    let record = FutureRecord::to(topic)
                                                        .payload(&success_payload_bytes)
                                                        .key(&route.success_event);
                                                    if let Err(e) = producer
                                                        .send(record, Duration::from_secs(0))
                                                        .await
                                                    {
                                                        error!(
                                                            "Failed to send response for event '{}' (correlation_id: {}) to topic '{}': {:?}",
                                                            key, correlation_id, topic, e
                                                        );
                                                    } else {
                                                        info!(
                                                            "Response sent for event '{}' (correlation_id: {}) to topic '{}'",
                                                            key, correlation_id, topic
                                                        );
                                                    }
                                                }
                                            }
                                        } else {
                                            info!(
                                                "No routing info found, using static routing from config"
                                            );
                                            // Fall back to static routing from config
                                            for topic in &route.response_topics {
                                                let success_payload = Event {
                                                    initiated_by: config_clone.service_id.clone(),
                                                    payload: response_value["data"].clone(),
                                                    event_type: EventType::ResponseSuccess,
                                                    router: RouterParams {
                                                        path_params: event.router.path_params.clone(),
                                                        query_params: event.router.query_params.clone(),
                                                    },
                                                    correlation_id: correlation_id.clone(),
                                                };
                                                let success_payload_bytes =
                                                    serde_json::to_vec(&success_payload).unwrap();
                                                let record = FutureRecord::to(topic)
                                                    .payload(&success_payload_bytes)
                                                    .key(&route.success_event);
                                                if let Err(e) = producer
                                                    .send(record, Duration::from_secs(0))
                                                    .await
                                                {
                                                    error!(
                                                        "Failed to send response for event '{}' (correlation_id: {}) to topic '{}': {:?}",
                                                        key, correlation_id, topic, e
                                                    );
                                                } else {
                                                    info!(
                                                        "Response sent for event '{}' (correlation_id: {}) to topic '{}'",
                                                        key, correlation_id, topic
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        error!(
                                            "Handler error for event '{}' (correlation_id: {}): {:?}",
                                            key, correlation_id, e
                                        );

                                        // Prepare error payload
                                        let error_payload = Event {
                                            initiated_by: config_clone.service_id.clone(),
                                            payload: serde_json::json!({"error": e.to_string()}),
                                            event_type: EventType::ResponseError,
                                            correlation_id: correlation_id.clone(),
                                            router: RouterParams {
                                                path_params: event.router.path_params.clone(),
                                                query_params: event.router.query_params.clone(),
                                            },
                                        };

                                        // Check if this error should be published to Redis
                                        if let Some(ref redis_pub) = redis_publisher_clone {
                                            let was_redis_handled = redis_pub
                                                .handle_kafka_event(
                                                    &error_payload,
                                                    &route.error_event,
                                                )
                                                .await;
                                            if was_redis_handled {
                                                info!(
                                                    "Error event '{}' (correlation_id: {}) was handled by Redis publisher",
                                                    key, correlation_id
                                                );
                                                return;
                                            }
                                        }

                                        let error_payload_bytes =
                                            serde_json::to_vec(&error_payload).unwrap();

                                        // Send to all error_fallback_topics
                                        for topic in &route.error_fallback_topics {
                                            let record = FutureRecord::to(topic)
                                                .payload(&error_payload_bytes)
                                                .key(&route.error_event);
                                            if let Err(e) =
                                                producer.send(record, Duration::from_secs(0)).await
                                            {
                                                error!(
                                                    "Failed to send error for event '{}' (correlation_id: {}) to fallback topic '{}': {:?}",
                                                    key, correlation_id, topic, e
                                                );
                                            } else {
                                                info!(
                                                    "Error sent for event '{}' (correlation_id: {}) to fallback topic '{}'",
                                                    key, correlation_id, topic
                                                );
                                            }
                                        }
                                    }
                                }
                            });
                        } else {
                            info!("No route configuration found for event '{}'", key);
                        }
                    } else {
                        error!("Failed to parse event JSON for key '{}'", key);
                    }
                } else {
                    warn!("Received message with missing key or payload");
                }
            }
            Err(e) => error!("Kafka error: {:?}", e),
        }
    }

    Ok(())
}
