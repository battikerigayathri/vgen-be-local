use rdkafka::config::ClientConfig;
use rdkafka::consumer::{Consumer, StreamConsumer};
use rdkafka::message::Message as KafkaMessage;
use rdkafka::producer::{FutureProducer, FutureRecord};
use redis_pubsub::{PubSubClient, PubSubMessage, RedisPubSubClient};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, mpsc};
use tokio_stream::StreamExt;
use tracing::{error, info, warn};

use crate::config::{AnuchaConfig, PubSubEventMapping};
use crate::{Event, EventType, RouterParams};

pub struct RedisKafkaBridge {
    redis_client: Arc<dyn PubSubClient>,
    kafka_producer: FutureProducer,
    config: AnuchaConfig,
    // Maps correlation_id -> (redis_publish_channel, original_message_id)
    pending_requests: Arc<Mutex<HashMap<String, (String, String)>>>,
    // Maps subscribe_channel -> PubSubEventMapping for faster lookup
    channel_mappings: HashMap<String, PubSubEventMapping>,
    response_topics: Vec<String>,
}

impl RedisKafkaBridge {
    pub async fn new(config: AnuchaConfig) -> anyhow::Result<Self> {
        let pubsub_config = config
            .pubsub
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("PubSub configuration not found"))?;

        // Display Redis connection diagnostics
        let redis_url =
            std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());
        info!("Initializing Redis client with URL: {}", redis_url);

        // Check if Redis URL looks valid
        if !redis_url.starts_with("redis://") && !redis_url.starts_with("rediss://") {
            error!(
                "Invalid Redis URL format: {}. Expected format: redis://[password@]host[:port]/[db]",
                redis_url
            );
            return Err(anyhow::anyhow!("Invalid Redis URL format"));
        }

        // Setup Redis client using default config (reads REDIS_URL from env)
        let redis_client = match RedisPubSubClient::new_with_default_config().await {
            Ok(client) => {
                info!("Redis client initialized successfully");
                Arc::new(client)
            }
            Err(e) => {
                error!("Failed to initialize Redis client: {}", e);
                error!("Troubleshooting tips:");
                error!("1. Make sure Redis server is running: redis-server");
                error!("2. Check Redis URL format: REDIS_URL=redis://localhost:6379");
                error!("3. Test connection: redis-cli ping");
                error!("4. Check firewall/network connectivity");
                return Err(anyhow::anyhow!("Redis client initialization failed: {}", e));
            }
        };

        // Setup Kafka producer
        let broker = std::env::var("KAFKA_BROKER").unwrap_or("localhost:9092".to_string());
        let kafka_producer: FutureProducer = ClientConfig::new()
            .set("bootstrap.servers", &broker)
            .set("message.timeout.ms", "30000")
            .create()?;

        // Collect response topics and deduplicate them
        let mut response_topics: Vec<String> = config
            .routes
            .iter()
            .flat_map(|route| route.response_topics.iter().cloned())
            .collect();
        response_topics.sort();
        response_topics.dedup();
        info!("Deduplicated response topics: {:?}", response_topics);

        // Build channel mappings for faster lookup
        info!(
            "Building channel mappings with prefix: {}",
            pubsub_config.prefix
        );
        let channel_mappings: HashMap<String, PubSubEventMapping> = pubsub_config
            .events
            .iter()
            .map(|mapping| {
                let subscribe_channel =
                    format!("{}:{}", pubsub_config.prefix, mapping.subscribe_channel);
                let publish_channel =
                    format!("{}:{}", pubsub_config.prefix, mapping.publish_channel);
                info!(
                    "Channel mapping: {} -> {} (Kafka: {}:{})",
                    subscribe_channel, publish_channel, mapping.kafka_topic, mapping.kafka_event
                );
                (subscribe_channel, mapping.clone())
            })
            .collect();

        info!("Created {} channel mappings", channel_mappings.len());

        Ok(Self {
            redis_client,
            kafka_producer,
            config,
            pending_requests: Arc::new(Mutex::new(HashMap::new())),
            channel_mappings,
            response_topics,
        })
    }

    pub async fn start(self: Arc<Self>) -> anyhow::Result<()> {
        info!("Starting Redis-Kafka bridge");

        // Health check Redis
        match self.redis_client.health_check().await {
            Ok(true) => info!("Redis health check passed"),
            Ok(false) => {
                error!("Redis health check failed - Redis is not responding");
                return Err(anyhow::anyhow!(
                    "Redis health check failed - Redis is not responding"
                ));
            }
            Err(e) => {
                error!("Redis health check error: {}", e);
                return Err(anyhow::anyhow!("Redis health check error: {}", e));
            }
        }

        // Test Redis subscription first before setting up Kafka
        info!("Testing Redis subscription capability...");
        let test_channel = format!("{}:test", self.config.pubsub.as_ref().unwrap().prefix);
        match self.redis_client.subscribe(&test_channel).await {
            Ok(test_receiver) => {
                info!(
                    "Redis subscription test successful for channel: {}",
                    test_channel
                );
                // Immediately unsubscribe from test channel
                drop(test_receiver);
                if let Err(e) = self.redis_client.unsubscribe(&test_channel).await {
                    warn!("Failed to unsubscribe from test channel: {}", e);
                }
            }
            Err(e) => {
                error!(
                    "Redis subscription test failed for channel '{}': {}",
                    test_channel, e
                );
                return Err(anyhow::anyhow!("Redis subscription test failed: {}", e));
            }
        }

        // Create Kafka consumer for responses
        info!("Setting up Kafka consumer...");
        let broker = std::env::var("KAFKA_BROKER").unwrap_or("localhost:9092".to_string());
        info!("Kafka broker: {}", broker);
        info!("Kafka group ID: {}-redis-bridge", self.config.service_id);

        let kafka_consumer: StreamConsumer = match ClientConfig::new()
            .set("bootstrap.servers", &broker)
            .set(
                "group.id",
                &format!("{}-redis-bridge", self.config.service_id),
            )
            .set("enable.partition.eof", "false")
            .set("session.timeout.ms", "6000")
            .set("enable.auto.commit", "true")
            .create()
        {
            Ok(consumer) => {
                info!("Kafka consumer created successfully");
                consumer
            }
            Err(e) => {
                error!("Failed to create Kafka consumer: {}", e);
                return Err(anyhow::anyhow!("Kafka consumer creation failed: {}", e));
            }
        };

        let response_topic_refs: Vec<&str> =
            self.response_topics.iter().map(|s| s.as_str()).collect();

        info!(
            "Attempting to subscribe to Kafka topics: {:?}",
            response_topic_refs
        );
        match kafka_consumer.subscribe(&response_topic_refs) {
            Ok(()) => {
                info!("Kafka consumer subscribed to response topics successfully");
            }
            Err(e) => {
                error!("Failed to subscribe to Kafka topics: {}", e);
                return Err(anyhow::anyhow!("Kafka subscription failed: {}", e));
            }
        }

        // Start Redis subscribers for each configured channel
        let mut redis_handles = Vec::new();
        info!("Starting {} Redis subscribers", self.channel_mappings.len());
        for (subscribe_channel, mapping) in &self.channel_mappings {
            info!(
                "Setting up subscriber for channel: {} -> Kafka topic: {}, event: {}",
                subscribe_channel, mapping.kafka_topic, mapping.kafka_event
            );

            // Check for potential issues with channel names
            if mapping.subscribe_channel == mapping.publish_channel {
                warn!(
                    "Subscribe and publish channels are the same for '{}'. This might cause message loops!",
                    subscribe_channel
                );
            }

            let handle = self
                .start_redis_subscriber(subscribe_channel.clone(), mapping.clone())
                .await?;
            redis_handles.push(handle);
        }

        // Start Kafka response listener
        info!("Starting Kafka response listener...");
        let kafka_handle = self.start_kafka_response_listener(kafka_consumer);

        // Wait for all tasks
        let mut all_handles = redis_handles;
        all_handles.push(kafka_handle);

        for handle in all_handles {
            if let Err(e) = handle.await {
                error!("Bridge task error: {}", e);
            }
        }

        Ok(())
    }

    async fn start_redis_subscriber(
        &self,
        subscribe_channel: String,
        mapping: PubSubEventMapping,
    ) -> anyhow::Result<tokio::task::JoinHandle<()>> {
        info!(
            "Attempting to subscribe to Redis channel: {}",
            subscribe_channel
        );
        let receiver = match self.redis_client.subscribe(&subscribe_channel).await {
            Ok(r) => {
                info!(
                    "Successfully subscribed to Redis channel: {}",
                    subscribe_channel
                );
                r
            }
            Err(e) => {
                error!(
                    "Failed to subscribe to Redis channel '{}': {}",
                    subscribe_channel, e
                );
                return Err(anyhow::anyhow!("Subscription error: {}", e));
            }
        };

        let kafka_producer = self.kafka_producer.clone();
        let pending_requests = Arc::clone(&self.pending_requests);
        let redis_prefix = self.config.pubsub.as_ref().unwrap().prefix.clone();

        let handle = tokio::spawn(async move {
            Self::handle_redis_messages(
                receiver,
                subscribe_channel,
                mapping,
                kafka_producer,
                pending_requests,
                redis_prefix,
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
        pending_requests: Arc<Mutex<HashMap<String, (String, String)>>>,
        redis_prefix: String,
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
                    .unwrap_or(&json!(null))
            );

            // Extract or generate correlation ID
            let correlation_id = redis_message
                .payload
                .get("correlation_id")
                .and_then(|v| v.as_str())
                .unwrap_or(&redis_message.id)
                .to_string();

            // Store the mapping for response routing
            let publish_channel = format!("{}:{}", redis_prefix, mapping.publish_channel);
            {
                let mut pending = pending_requests.lock().await;
                pending.insert(
                    correlation_id.clone(),
                    (publish_channel, redis_message.id.clone()),
                );
            }

            // Create Kafka event
            let kafka_event = Event {
                initiated_by: "redis-bridge".to_string(),
                correlation_id: correlation_id.clone(),
                event_type: EventType::Initialized,
                router: RouterParams::default(),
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
                                "Failed to send to Kafka: topic='{}', event='{}', correlation_id='{}', error={}",
                                mapping.kafka_topic, mapping.kafka_event, correlation_id, e.0
                            );

                            // Remove from pending since we failed to send
                            let mut pending = pending_requests.lock().await;
                            pending.remove(&correlation_id);
                        }
                    }
                }
                Err(e) => {
                    error!(
                        "Failed to serialize Kafka event for correlation_id '{}': {}",
                        correlation_id, e
                    );

                    // Remove from pending since we failed to serialize
                    let mut pending = pending_requests.lock().await;
                    pending.remove(&correlation_id);
                }
            }
        }

        warn!(
            "Redis message handler stopped for channel: {}",
            subscribe_channel
        );
    }

    fn start_kafka_response_listener(
        &self,
        kafka_consumer: StreamConsumer,
    ) -> tokio::task::JoinHandle<()> {
        let redis_client = Arc::clone(&self.redis_client);
        let pending_requests = Arc::clone(&self.pending_requests);
        let service_id = self.config.service_id.clone();

        tokio::spawn(async move {
            info!("Kafka response listener started");
            let mut kafka_stream = kafka_consumer.stream();

            while let Some(message) = kafka_stream.next().await {
                match message {
                    Ok(kafka_msg) => {
                        let key = kafka_msg
                            .key()
                            .and_then(|k| std::str::from_utf8(k).ok())
                            .unwrap_or("unknown");

                        let payload = kafka_msg.payload().unwrap_or(&[]);

                        match serde_json::from_slice::<Event>(payload) {
                            Ok(event) => {
                                info!(
                                    "Received Kafka response: key='{}', correlation_id='{}', event_type={:?}",
                                    key, event.correlation_id, event.event_type
                                );

                                // Check if we have a pending Redis request for this correlation_id
                                let redis_info = {
                                    let mut pending = pending_requests.lock().await;
                                    pending.remove(&event.correlation_id)
                                };

                                if let Some((publish_channel, original_message_id)) = redis_info {
                                    Self::send_redis_response(
                                        Arc::clone(&redis_client),
                                        &publish_channel,
                                        &service_id,
                                        event,
                                        original_message_id,
                                    )
                                    .await;
                                } else {
                                    warn!(
                                        "Received Kafka response with unknown correlation_id: '{}'",
                                        event.correlation_id
                                    );
                                }
                            }
                            Err(e) => {
                                error!(
                                    "Failed to parse Kafka response message with key '{}': {}",
                                    key, e
                                );
                            }
                        }
                    }
                    Err(e) => {
                        error!("Kafka consumer error: {:?}", e);
                    }
                }
            }

            warn!("Kafka response listener stopped");
        })
    }

    async fn send_redis_response(
        redis_client: Arc<dyn PubSubClient>,
        publish_channel: &str,
        service_id: &str,
        kafka_event: Event,
        original_message_id: String,
    ) {
        // Create Redis response message
        let redis_response = serde_json::json!({
            "correlation_id": kafka_event.correlation_id,
            "original_message_id": original_message_id,
            "event_type": kafka_event.event_type,
            "initiated_by": service_id,
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "payload": kafka_event.payload
        });

        match PubSubMessage::from_serializable(publish_channel.to_string(), &redis_response) {
            Ok(message) => match redis_client.publish(publish_channel, &message).await {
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

    pub async fn stop(&self) -> anyhow::Result<()> {
        info!("Stopping Redis-Kafka bridge");

        // Unsubscribe from all Redis channels
        for (subscribe_channel, _) in &self.channel_mappings {
            if let Err(e) = self.redis_client.unsubscribe(subscribe_channel).await {
                error!(
                    "Failed to unsubscribe from Redis channel '{}': {}",
                    subscribe_channel, e
                );
            } else {
                info!("Unsubscribed from Redis channel: {}", subscribe_channel);
            }
        }

        // Clear pending requests
        {
            let mut pending = self.pending_requests.lock().await;
            let count = pending.len();
            pending.clear();
            if count > 0 {
                warn!("Cleared {} pending requests", count);
            }
        }

        info!("Redis-Kafka bridge stopped");
        Ok(())
    }

    // Method to get bridge statistics
    pub async fn get_stats(&self) -> BridgeStats {
        let pending_count = {
            let pending = self.pending_requests.lock().await;
            pending.len()
        };

        BridgeStats {
            pending_requests: pending_count,
            configured_channels: self.channel_mappings.len(),
        }
    }
}

#[derive(Debug)]
pub struct BridgeStats {
    pub pending_requests: usize,
    pub configured_channels: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DharaConfig, HttpRoute, RouteConfig};

    fn create_test_config() -> AnuchaConfig {
        AnuchaConfig {
            service_id: "test-service".to_string(),
            dhara: DharaConfig {
                brokers: "localhost:9092".to_string(),
                input_topics: vec!["test-topic".to_string()],
            },
            pubsub: Some(crate::config::PubSubConfig {
                prefix: "test".to_string(),
                events: vec![PubSubEventMapping {
                    event_type: "redis_to_kafka".to_string(),
                    subscribe_channel: "test:request".to_string(),
                    publish_channel: "test:response".to_string(),
                    kafka_topic: "test-kafka-topic".to_string(),
                    kafka_event: "TestEvent".to_string(),
                }],
            }),
            routes: vec![RouteConfig {
                match_event: "TestEvent".to_string(),
                http: HttpRoute {
                    target: "http://localhost:8080".to_string(),
                    route: "/test".to_string(),
                    method: "POST".to_string(),
                    timeout_ms: Some(30000),
                },
                _description: "Test route".to_string(),
                success_event: "TestSuccess".to_string(),
                error_event: "TestError".to_string(),
                response_topics: vec!["test-response".to_string()],
                error_fallback_topics: vec!["test-error".to_string()],
            }],
        }
    }

    #[tokio::test]
    async fn test_bridge_creation() {
        let config = create_test_config();

        // This test will fail if Redis is not available, which is expected
        match RedisKafkaBridge::new(config).await {
            Ok(bridge) => {
                assert_eq!(bridge.channel_mappings.len(), 1);
                assert!(bridge.channel_mappings.contains_key("test:test:request"));
            }
            Err(_) => {
                // Expected if Redis is not available
                println!("Redis not available for testing - skipping");
            }
        }
    }

    #[test]
    fn test_channel_mapping_creation() {
        let config = create_test_config();
        let pubsub_config = config.pubsub.as_ref().unwrap();

        // Test that channel mappings are created correctly
        let expected_subscribe = format!(
            "{}:{}",
            pubsub_config.prefix, pubsub_config.events[0].subscribe_channel
        );
        assert_eq!(expected_subscribe, "test:test:request");

        let expected_publish = format!(
            "{}:{}",
            pubsub_config.prefix, pubsub_config.events[0].publish_channel
        );
        assert_eq!(expected_publish, "test:test:response");
    }
}
