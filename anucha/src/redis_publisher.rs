use redis_pubsub::{PubSubClient, PubSubMessage, RedisPubSubClient};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, info, warn};

use crate::config::AnuchaConfig;

use crate::{Event, EventType};

#[derive(Clone)]
pub struct RedisPublisher {
    client: Arc<dyn PubSubClient>,
    // Maps correlation_id -> (publish_channel, original_message_id)
    pending_requests: Arc<Mutex<HashMap<String, (String, String)>>>,
    // Maps kafka_event -> publish_channel for quick lookup (pending requests)
    event_to_channel: HashMap<String, String>,
    // Maps kafka_event -> publish_channel for direct kafka_to_redis events
    kafka_to_redis_mappings: HashMap<String, String>,
    prefix: String,
}

impl RedisPublisher {
    pub async fn new(config: &AnuchaConfig) -> anyhow::Result<Option<Self>> {
        let pubsub_config = match &config.pubsub {
            Some(config) => config,
            None => return Ok(None), // No Redis config, return None
        };

        info!("Initializing Redis publisher for response handling");

        // Setup Redis client using default config (reads REDIS_URL from env)
        let redis_client = match RedisPubSubClient::new_with_default_config().await {
            Ok(client) => {
                info!("Redis publisher client initialized successfully");
                Arc::new(client)
            }
            Err(e) => {
                error!("Failed to initialize Redis publisher client: {}", e);
                return Err(anyhow::anyhow!(
                    "Redis publisher initialization failed: {}",
                    e
                ));
            }
        };

        // Health check
        match redis_client.health_check().await {
            Ok(true) => info!("Redis publisher health check passed"),
            Ok(false) => {
                error!("Redis publisher health check failed");
                return Err(anyhow::anyhow!("Redis publisher health check failed"));
            }
            Err(e) => {
                error!("Redis publisher health check error: {}", e);
                return Err(anyhow::anyhow!("Redis publisher health check error: {}", e));
            }
        }

        // Build event to channel mapping for pending requests (redis_to_kafka events)
        let event_to_channel: HashMap<String, String> = pubsub_config
            .events
            .iter()
            .filter(|mapping| mapping.event_type == "redis_to_kafka")
            .map(|mapping| {
                let publish_channel =
                    format!("{}:{}", pubsub_config.prefix, mapping.publish_channel);
                (mapping.kafka_event.clone(), publish_channel)
            })
            .collect();

        // Build kafka_to_redis mapping for direct Kafka events
        let kafka_to_redis_mappings: HashMap<String, String> = pubsub_config
            .events
            .iter()
            .filter(|mapping| mapping.event_type == "kafka_to_redis")
            .map(|mapping| {
                let publish_channel =
                    format!("{}:{}", pubsub_config.prefix, mapping.publish_channel);
                (mapping.kafka_event.clone(), publish_channel)
            })
            .collect();

        info!(
            "Created Redis publisher with {} pending request mappings and {} kafka_to_redis mappings",
            event_to_channel.len(),
            kafka_to_redis_mappings.len()
        );

        if event_to_channel.is_empty() {
            info!("No redis_to_kafka (pending request) mappings configured");
        } else {
            info!("Redis-to-Kafka (pending request) mappings:");
            for (event, channel) in &event_to_channel {
                info!("  {} -> {}", event, channel);
            }
        }

        if kafka_to_redis_mappings.is_empty() {
            info!("No kafka_to_redis (direct) mappings configured");
        } else {
            info!("Kafka-to-Redis (direct) mappings:");
            for (event, channel) in &kafka_to_redis_mappings {
                info!("  {} -> {}", event, channel);
            }
        }

        Ok(Some(Self {
            client: redis_client,
            pending_requests: Arc::new(Mutex::new(HashMap::new())),
            event_to_channel,
            kafka_to_redis_mappings,
            prefix: pubsub_config.prefix.clone(),
        }))
    }

    /// Register a pending Redis request with its correlation ID
    pub async fn register_pending_request(
        &self,
        correlation_id: String,
        publish_channel: String,
        original_message_id: String,
    ) {
        let mut pending = self.pending_requests.lock().await;
        pending.insert(
            correlation_id.clone(),
            (publish_channel.clone(), original_message_id),
        );
        info!(
            "Registered pending Redis request: correlation_id={}, publish_channel={}",
            correlation_id, publish_channel
        );
    }

    /// Handle Kafka event and publish to Redis if it matches a pending request or direct mapping
    pub async fn handle_kafka_event(&self, event: &Event, event_key: &str) -> bool {
        let correlation_id = &event.correlation_id;

        // First, check if this correlation ID belongs to a pending Redis request
        let redis_info = {
            let mut pending = self.pending_requests.lock().await;
            pending.remove(correlation_id)
        };

        if let Some((publish_channel, original_message_id)) = redis_info {
            info!(
                "✅ Found matching pending Redis request for correlation_id: {} -> channel: {}",
                correlation_id, publish_channel
            );

            self.publish_response(&publish_channel, event, original_message_id)
                .await;
            return true; // Event was handled by Redis
        } else {
            info!(
                "🔍 No pending Redis request found for correlation_id: {}",
                correlation_id
            );
        }

        // Second, check for direct Kafka-to-Redis mappings
        if let Some(publish_channel) = self.kafka_to_redis_mappings.get(event_key) {
            info!(
                "✅ Found direct Kafka-to-Redis mapping for event '{}' -> channel: {}",
                event_key, publish_channel
            );

            self.publish_response(publish_channel, event, correlation_id.clone())
                .await;
            return true; // Event was handled by Redis
        } else {
            info!(
                "🔍 No direct Kafka-to-Redis mapping found for event: {}",
                event_key
            );
        }

        // Third, check legacy event_to_channel mapping (for backwards compatibility)
        if let Some(publish_channel) = self.event_to_channel.get(event_key) {
            info!(
                "⚠️  Found legacy Redis response for event '{}' -> channel: {}",
                event_key, publish_channel
            );

            self.publish_response(publish_channel, event, correlation_id.clone())
                .await;
            return false; // Don't consider this as "handled" since it might need normal Kafka processing too
        }

        info!(
            "❌ Event '{}' not handled by Redis publisher (correlation_id: {})",
            event_key, correlation_id
        );
        false // Not a Redis event
    }

    /// Publish response to Redis channel
    async fn publish_response(
        &self,
        publish_channel: &str,
        kafka_event: &Event,
        original_message_id: String,
    ) {
        // Create Redis response message
        let redis_response = serde_json::json!({
            "correlation_id": kafka_event.correlation_id,
            "original_message_id": original_message_id,
            "event_type": kafka_event.event_type,
            "initiated_by": kafka_event.initiated_by,
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "status": match kafka_event.event_type {
                EventType::ResponseSuccess => "success",
                EventType::ResponseError => "error",
                _ => "unknown"
            },
            "payload": kafka_event.payload
        });

        match PubSubMessage::from_serializable(publish_channel.to_string(), &redis_response) {
            Ok(message) => match self.client.publish(publish_channel, &message).await {
                Ok(_) => {
                    info!(
                        "Published response to Redis: channel='{}', correlation_id='{}'",
                        publish_channel, kafka_event.correlation_id
                    );
                }
                Err(e) => {
                    error!(
                        "Failed to publish Redis response: channel='{}', correlation_id='{}', error={}",
                        publish_channel, kafka_event.correlation_id, e
                    );
                }
            },
            Err(e) => {
                error!(
                    "Failed to create Redis response message for correlation_id '{}': {}",
                    kafka_event.correlation_id, e
                );
            }
        }
    }

    /// Get the number of pending requests
    pub async fn pending_count(&self) -> usize {
        let pending = self.pending_requests.lock().await;
        pending.len()
    }

    /// Clear all pending requests (useful for cleanup)
    pub async fn clear_pending_requests(&self) -> usize {
        let mut pending = self.pending_requests.lock().await;
        let count = pending.len();
        pending.clear();
        if count > 0 {
            warn!("Cleared {} pending Redis requests", count);
        }
        count
    }

    /// Get Redis channel for a given Kafka event type
    pub fn get_publish_channel(&self, kafka_event: &str) -> Option<&String> {
        self.event_to_channel.get(kafka_event)
    }

    /// Check if an event type is configured for Redis publishing
    pub fn handles_event(&self, kafka_event: &str) -> bool {
        self.event_to_channel.contains_key(kafka_event)
            || self.kafka_to_redis_mappings.contains_key(kafka_event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DharaConfig, PubSubConfig, PubSubEventMapping};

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

    fn create_bidirectional_test_config() -> AnuchaConfig {
        AnuchaConfig {
            service_id: "test-service".to_string(),
            dhara: DharaConfig {
                brokers: "localhost:9092".to_string(),
                input_topics: vec!["test-topic".to_string()],
            },
            pubsub: Some(PubSubConfig {
                prefix: "test".to_string(),
                events: vec![
                    // Redis to Kafka event
                    PubSubEventMapping {
                        event_type: "redis_to_kafka".to_string(),
                        subscribe_channel: "tool:vector:query:request".to_string(),
                        publish_channel: "tool:vector:query:response".to_string(),
                        kafka_topic: "smriti".to_string(),
                        kafka_event: "ToolVectorQuery".to_string(),
                    },
                    // Kafka to Redis event
                    PubSubEventMapping {
                        event_type: "kafka_to_redis".to_string(),
                        subscribe_channel: "".to_string(),
                        publish_channel: "tool:vector:query:response".to_string(),
                        kafka_topic: "test".to_string(),
                        kafka_event: "QueryVectorSuccess".to_string(),
                    },
                ],
            }),
            routes: vec![],
        }
    }

    #[tokio::test]
    async fn test_redis_publisher_creation() {
        let config = create_test_config();

        // This test will skip if Redis is not available
        match RedisPublisher::new(&config).await {
            Ok(Some(publisher)) => {
                assert!(publisher.handles_event("GetVectorQuery"));
                assert!(!publisher.handles_event("UnknownEvent"));
                assert_eq!(publisher.pending_count().await, 0);
            }
            Ok(None) => {
                panic!("Expected Some(publisher) but got None");
            }
            Err(_) => {
                // Expected if Redis is not available
                println!("Redis not available for testing - skipping");
            }
        }
    }

    #[tokio::test]
    async fn test_bidirectional_redis_publisher() {
        let config = create_bidirectional_test_config();

        // This test will skip if Redis is not available
        match RedisPublisher::new(&config).await {
            Ok(Some(publisher)) => {
                // Test redis_to_kafka event handling
                assert!(publisher.handles_event("ToolVectorQuery"));

                // Test kafka_to_redis event handling
                assert!(publisher.handles_event("QueryVectorSuccess"));

                // Test unknown event
                assert!(!publisher.handles_event("UnknownEvent"));

                assert_eq!(publisher.pending_count().await, 0);

                // Test that both mappings were created
                assert_eq!(publisher.event_to_channel.len(), 1);
                assert_eq!(publisher.kafka_to_redis_mappings.len(), 1);
            }
            Ok(None) => {
                panic!("Expected Some(publisher) but got None");
            }
            Err(_) => {
                // Expected if Redis is not available
                println!("Redis not available for testing - skipping");
            }
        }
    }

    #[test]
    fn test_event_type_defaults() {
        // Test that event_type defaults to "redis_to_kafka" when not specified
        let yaml_content = r#"
            subscribe_channel: "test"
            publish_channel: "test"
            kafka_topic: "test"
            kafka_event: "Test"
        "#;

        let mapping: Result<PubSubEventMapping, _> = serde_yaml::from_str(yaml_content);
        assert!(mapping.is_ok());

        let mapping = mapping.unwrap();
        assert_eq!(mapping.event_type, "redis_to_kafka");

        // Test that explicit event_type is respected
        let yaml_content_explicit = r#"
            event_type: "kafka_to_redis"
            subscribe_channel: "test"
            publish_channel: "test"
            kafka_topic: "test"
            kafka_event: "Test"
        "#;

        let mapping_explicit: Result<PubSubEventMapping, _> =
            serde_yaml::from_str(yaml_content_explicit);
        assert!(mapping_explicit.is_ok());

        let mapping_explicit = mapping_explicit.unwrap();
        assert_eq!(mapping_explicit.event_type, "kafka_to_redis");
    }

    #[test]
    fn test_config_without_pubsub() {
        let mut config = create_test_config();
        config.pubsub = None;

        // Should return Ok(None) when no pubsub config
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let result = RedisPublisher::new(&config).await;
            assert!(result.is_ok());
            assert!(result.unwrap().is_none());
        });
    }
}
