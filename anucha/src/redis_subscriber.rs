use rdkafka::config::ClientConfig;
use rdkafka::producer::{FutureProducer, FutureRecord};
use redis_pubsub::{PubSubClient, PubSubMessage, RedisPubSubClient};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use crate::config::{AnuchaConfig, PubSubEventMapping};
use crate::redis_publisher::RedisPublisher;
use crate::{Event, EventType, RouterParams};

pub struct RedisSubscriber {
    redis_client: Arc<dyn PubSubClient>,
    kafka_producer: FutureProducer,
    redis_publisher: Arc<RedisPublisher>,
    channel_mappings: HashMap<String, PubSubEventMapping>,
    prefix: String,
}

impl RedisSubscriber {
    pub async fn new(
        config: &AnuchaConfig,
        redis_publisher: Arc<RedisPublisher>,
    ) -> anyhow::Result<Option<Self>> {
        let pubsub_config = match &config.pubsub {
            Some(config) => config,
            None => return Ok(None), // No Redis config, return None
        };

        info!("Initializing Redis subscriber for request handling");

        // Setup Redis client
        let redis_client = Arc::new(RedisPubSubClient::new_with_default_config().await?);

        // Setup Kafka producer
        let broker = std::env::var("KAFKA_BROKER").unwrap_or("localhost:9092".to_string());
        let kafka_producer: FutureProducer = ClientConfig::new()
            .set("bootstrap.servers", &broker)
            .set("message.timeout.ms", "30000")
            .create()?;

        // Build channel mappings for faster lookup (only redis_to_kafka events)
        let channel_mappings: HashMap<String, PubSubEventMapping> = pubsub_config
            .events
            .iter()
            .filter(|mapping| mapping.event_type == "redis_to_kafka")
            .map(|mapping| {
                let subscribe_channel =
                    format!("{}:{}", pubsub_config.prefix, mapping.subscribe_channel);
                (subscribe_channel, mapping.clone())
            })
            .collect();

        info!(
            "Created Redis subscriber with {} redis_to_kafka channel mappings",
            channel_mappings.len()
        );

        for (channel, mapping) in &channel_mappings {
            info!(
                "Redis subscriber mapping: {} -> kafka_topic: {}, kafka_event: {}",
                channel, mapping.kafka_topic, mapping.kafka_event
            );
        }

        Ok(Some(Self {
            redis_client,
            kafka_producer,
            redis_publisher,
            channel_mappings,
            prefix: pubsub_config.prefix.clone(),
        }))
    }

    pub async fn start(&self) -> anyhow::Result<()> {
        info!("Starting Redis subscriber");

        // Health check
        match self.redis_client.health_check().await {
            Ok(true) => info!("Redis subscriber health check passed"),
            Ok(false) => {
                error!("Redis subscriber health check failed");
                return Err(anyhow::anyhow!("Redis health check failed"));
            }
            Err(e) => {
                error!("Redis subscriber health check error: {}", e);
                return Err(anyhow::anyhow!("Redis health check error: {}", e));
            }
        }

        // Start subscribers for each configured channel
        let mut handles = Vec::new();
        for (subscribe_channel, mapping) in &self.channel_mappings {
            let handle = self
                .start_channel_subscriber(subscribe_channel.clone(), mapping.clone())
                .await?;
            handles.push(handle);
        }

        // Wait for all subscribers to complete
        for handle in handles {
            if let Err(e) = handle.await {
                error!("Redis subscriber task error: {}", e);
            }
        }

        Ok(())
    }

    async fn start_channel_subscriber(
        &self,
        subscribe_channel: String,
        mapping: PubSubEventMapping,
    ) -> anyhow::Result<tokio::task::JoinHandle<()>> {
        info!("Starting subscriber for channel: {}", subscribe_channel);

        let receiver = self.redis_client.subscribe(&subscribe_channel).await?;
        info!(
            "Successfully subscribed to Redis channel: {}",
            subscribe_channel
        );

        let kafka_producer = self.kafka_producer.clone();
        let redis_publisher = Arc::clone(&self.redis_publisher);
        let prefix = self.prefix.clone();

        let handle = tokio::spawn(async move {
            Self::handle_redis_messages(
                receiver,
                subscribe_channel,
                mapping,
                kafka_producer,
                redis_publisher,
                prefix,
            )
            .await;
        });

        Ok(handle)
    }

    async fn handle_redis_messages(
        mut receiver: mpsc::Receiver<PubSubMessage>,
        subscribe_channel: String,
        mapping: PubSubEventMapping,
        kafka_producer: FutureProducer,
        redis_publisher: Arc<RedisPublisher>,
        prefix: String,
    ) {
        info!(
            "Redis message handler started for channel: {}",
            subscribe_channel
        );

        while let Some(redis_message) = receiver.recv().await {
            info!(
                "Received Redis message on '{}': ID={}, correlation_id={}",
                subscribe_channel,
                redis_message.id,
                redis_message
                    .payload
                    .get("correlation_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("none")
            );

            // Extract or generate correlation ID
            let correlation_id = redis_message
                .payload
                .get("correlation_id")
                .and_then(|v| v.as_str())
                .unwrap_or(&redis_message.id)
                .to_string();

            // Register this request with the Redis publisher for response handling
            let publish_channel = format!("{}:{}", prefix, mapping.publish_channel);
            redis_publisher
                .register_pending_request(
                    correlation_id.clone(),
                    publish_channel,
                    redis_message.id.clone(),
                )
                .await;

            // Create Kafka event from Redis message
            let kafka_event = Event {
                initiated_by: "redis-subscriber".to_string(),
                correlation_id: correlation_id.clone(),
                event_type: EventType::Initialized,
                router: Self::extract_router_params(&redis_message.payload),
                payload: redis_message.payload.get("payload").unwrap().clone(),
            };

            // Send to Kafka
            match serde_json::to_vec(&kafka_event) {
                Ok(kafka_payload) => {
                    let record = FutureRecord::to(&mapping.kafka_topic)
                        .payload(&kafka_payload)
                        .key(&mapping.kafka_event);

                    match kafka_producer.send(record, Duration::from_secs(30)).await {
                        Ok(_) => {
                            info!(
                                "Forwarded Redis message to Kafka: topic='{}', event='{}', correlation_id='{}'",
                                mapping.kafka_topic, mapping.kafka_event, correlation_id
                            );
                        }
                        Err(e) => {
                            error!(
                                "Failed to send to Kafka: topic='{}', event='{}', correlation_id='{}', error={:?}",
                                mapping.kafka_topic, mapping.kafka_event, correlation_id, e.0
                            );

                            // Send error response back to Redis
                            Self::send_error_response(
                                &redis_publisher,
                                &correlation_id,
                                format!("Failed to forward to Kafka: {}", e.0),
                            )
                            .await;
                        }
                    }
                }
                Err(e) => {
                    error!(
                        "Failed to serialize Kafka event for correlation_id '{}': {}",
                        correlation_id, e
                    );

                    // Send error response back to Redis
                    Self::send_error_response(
                        &redis_publisher,
                        &correlation_id,
                        format!("Failed to serialize request: {}", e),
                    )
                    .await;
                }
            }
        }

        warn!(
            "Redis message handler stopped for channel: {}",
            subscribe_channel
        );
    }

    fn extract_router_params(payload: &Value) -> RouterParams {
        let mut router_params = RouterParams::default();

        // Extract path_params if they exist
        if let Some(path_params) = payload.get("path_params") {
            if let Some(params_obj) = path_params.as_object() {
                for (key, value) in params_obj {
                    if let Some(val_str) = value.as_str() {
                        router_params
                            .path_params
                            .insert(key.clone(), val_str.to_string());
                    }
                }
            }
        }

        // Extract query_params if they exist
        if let Some(query_params) = payload.get("query_params") {
            if let Some(params_obj) = query_params.as_object() {
                for (key, value) in params_obj {
                    if let Some(val_str) = value.as_str() {
                        router_params
                            .query_params
                            .insert(key.clone(), val_str.to_string());
                    }
                }
            }
        }

        router_params
    }

    async fn send_error_response(
        redis_publisher: &RedisPublisher,
        correlation_id: &str,
        error_message: String,
    ) {
        let error_event = Event {
            initiated_by: "redis-subscriber".to_string(),
            correlation_id: correlation_id.to_string(),
            event_type: EventType::ResponseError,
            router: RouterParams::default(),
            payload: serde_json::json!({
                "error": error_message,
                "timestamp": chrono::Utc::now().to_rfc3339()
            }),
        };

        // This will find the pending request and send the error response
        redis_publisher
            .handle_kafka_event(&error_event, "error")
            .await;
    }

    pub async fn stop(&self) -> anyhow::Result<()> {
        info!("Stopping Redis subscriber");

        // Unsubscribe from all channels
        for (subscribe_channel, _) in &self.channel_mappings {
            if let Err(e) = self.redis_client.unsubscribe(subscribe_channel).await {
                error!(
                    "Failed to unsubscribe from channel '{}': {}",
                    subscribe_channel, e
                );
            } else {
                info!("Unsubscribed from channel: {}", subscribe_channel);
            }
        }

        info!("Redis subscriber stopped");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DharaConfig, PubSubConfig};

    fn create_test_config() -> AnuchaConfig {
        AnuchaConfig {
            service_id: "test-service".to_string(),
            dhara: DharaConfig {
                brokers: "localhost:9092".to_string(),
                input_topics: vec!["test-topic".to_string()],
            },
            pubsub: Some(PubSubConfig {
                prefix: "test".to_string(),
                events: vec![PubSubEventMapping {
                    event_type: "redis_to_kafka".to_string(),
                    subscribe_channel: "vector:query:request".to_string(),
                    publish_channel: "vector:query:response".to_string(),
                    kafka_topic: "smriti".to_string(),
                    kafka_event: "GetVectorQuery".to_string(),
                }],
            }),
            routes: vec![],
        }
    }

    #[test]
    fn test_extract_router_params() {
        let payload = serde_json::json!({
            "path_params": {
                "agent_id": "123",
                "tool_id": "456"
            },
            "query_params": {
                "limit": "10",
                "offset": "0"
            },
            "data": "some data"
        });

        let router_params = RedisSubscriber::extract_router_params(&payload);

        assert_eq!(
            router_params.path_params.get("agent_id"),
            Some(&"123".to_string())
        );
        assert_eq!(
            router_params.path_params.get("tool_id"),
            Some(&"456".to_string())
        );
        assert_eq!(
            router_params.query_params.get("limit"),
            Some(&"10".to_string())
        );
        assert_eq!(
            router_params.query_params.get("offset"),
            Some(&"0".to_string())
        );
    }

    #[test]
    fn test_extract_router_params_empty() {
        let payload = serde_json::json!({
            "data": "some data"
        });

        let router_params = RedisSubscriber::extract_router_params(&payload);

        assert!(router_params.path_params.is_empty());
        assert!(router_params.query_params.is_empty());
    }
}
