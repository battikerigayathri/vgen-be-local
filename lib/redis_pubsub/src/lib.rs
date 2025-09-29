use async_trait::async_trait;
use redis::{aio::Connection, AsyncCommands, Client, RedisResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};
use tokio_stream::StreamExt;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PubSubMessage {
    pub id: String,
    pub channel: String,
    pub payload: serde_json::Value,
    pub timestamp: u64,
}

impl PubSubMessage {
    pub fn new(channel: String, payload: serde_json::Value) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            channel,
            payload,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        }
    }

    pub fn from_serializable<T: Serialize>(channel: String, data: &T) -> anyhow::Result<Self> {
        let payload = serde_json::to_value(data)?;
        Ok(Self::new(channel, payload))
    }
}

#[derive(Debug, Clone)]
pub struct RedisConfig {
    pub url: String,
    pub connection_pool_size: u32,
    pub retry_attempts: u32,
    pub retry_delay_ms: u64,
}

impl Default for RedisConfig {
    fn default() -> Self {
        Self {
            url: std::env::var("REDIS_URL")
                .unwrap_or_else(|_| "redis://localhost:6379".to_string()),
            connection_pool_size: 10,
            retry_attempts: 3,
            retry_delay_ms: 1000,
        }
    }
}

#[async_trait]
pub trait PubSubClient: Send + Sync {
    async fn publish(&self, channel: &str, message: &PubSubMessage) -> anyhow::Result<()>;
    async fn subscribe(&self, channel: &str) -> anyhow::Result<mpsc::Receiver<PubSubMessage>>;
    async fn unsubscribe(&self, channel: &str) -> anyhow::Result<()>;
    async fn health_check(&self) -> anyhow::Result<bool>;
}

pub struct RedisPubSubClient {
    client: Client,
    config: RedisConfig,
    subscribers: Arc<Mutex<HashMap<String, mpsc::Sender<()>>>>, // For managing subscription cancellation
}

impl RedisPubSubClient {
    pub async fn new(config: RedisConfig) -> anyhow::Result<Self> {
        let client = Client::open(config.url.as_str())?;

        // Test connection
        let mut conn = client.get_async_connection().await?;
        let _: String = redis::cmd("PING").query_async(&mut conn).await?;

        info!("Redis pub/sub client connected to {}", config.url);

        Ok(Self {
            client,
            config,
            subscribers: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub async fn new_with_default_config() -> anyhow::Result<Self> {
        Self::new(RedisConfig::default()).await
    }

    async fn get_connection(&self) -> anyhow::Result<Connection> {
        for attempt in 1..=self.config.retry_attempts {
            match self.client.get_async_connection().await {
                Ok(conn) => return Ok(conn),
                Err(e) => {
                    if attempt == self.config.retry_attempts {
                        return Err(anyhow::anyhow!(
                            "Failed to get Redis connection after {} attempts: {}",
                            self.config.retry_attempts,
                            e
                        ));
                    }
                    warn!(
                        "Failed to get Redis connection (attempt {}): {}",
                        attempt, e
                    );
                    tokio::time::sleep(tokio::time::Duration::from_millis(
                        self.config.retry_delay_ms,
                    ))
                    .await;
                }
            }
        }
        unreachable!()
    }
}

#[async_trait]
impl PubSubClient for RedisPubSubClient {
    async fn publish(&self, channel: &str, message: &PubSubMessage) -> anyhow::Result<()> {
        let mut conn = self.get_connection().await?;
        let serialized = serde_json::to_string(message)?;

        let result: RedisResult<i32> = conn.publish(channel, serialized).await;
        match result {
            Ok(subscriber_count) => {
                debug!(
                    "Published message to channel '{}', reached {} subscribers",
                    channel, subscriber_count
                );
                Ok(())
            }
            Err(e) => {
                error!("Failed to publish message to channel '{}': {}", channel, e);
                Err(anyhow::anyhow!("Redis publish failed: {}", e))
            }
        }
    }

    async fn subscribe(&self, channel: &str) -> anyhow::Result<mpsc::Receiver<PubSubMessage>> {
        let (tx, rx) = mpsc::channel::<PubSubMessage>(100);
        let (cancel_tx, mut cancel_rx) = mpsc::channel::<()>(1);

        // Store the cancel sender for this subscription
        {
            let mut subscribers = self.subscribers.lock().await;
            subscribers.insert(channel.to_string(), cancel_tx);
        }

        let conn = self.get_connection().await?;
        let mut pubsub = conn.into_pubsub();
        pubsub.subscribe(channel).await?;

        info!("Subscribed to Redis channel: {}", channel);

        let channel_name = channel.to_string();
        let subscribers_clone = Arc::clone(&self.subscribers);

        tokio::spawn(async move {
            let mut stream = pubsub.on_message();

            loop {
                tokio::select! {
                    // Handle incoming messages
                    msg_result = stream.next() => {
                        match msg_result {
                            Some(msg) => {
                                let payload: String = match msg.get_payload() {
                                    Ok(p) => p,
                                    Err(e) => {
                                        error!("Failed to get message payload: {}", e);
                                        continue;
                                    }
                                };

                                let parsed_message: PubSubMessage = match serde_json::from_str(&payload) {
                                    Ok(m) => m,
                                    Err(e) => {
                                        error!("Failed to parse message JSON: {}", e);
                                        continue;
                                    }
                                };

                                if let Err(e) = tx.send(parsed_message).await {
                                    error!("Failed to send message to receiver: {}", e);
                                    break;
                                }
                            }
                            None => {
                                debug!("Redis subscription stream ended for channel: {}", channel_name);
                                break;
                            }
                        }
                    }

                    // Handle cancellation
                    _ = cancel_rx.recv() => {
                        debug!("Subscription cancelled for channel: {}", channel_name);
                        break;
                    }
                }
            }

            // Clean up subscriber entry
            let mut subscribers = subscribers_clone.lock().await;
            subscribers.remove(&channel_name);

            debug!(
                "Subscription cleanup completed for channel: {}",
                channel_name
            );
        });

        Ok(rx)
    }

    async fn unsubscribe(&self, channel: &str) -> anyhow::Result<()> {
        let mut subscribers = self.subscribers.lock().await;
        if let Some(cancel_tx) = subscribers.remove(channel) {
            let _ = cancel_tx.send(()).await; // Send cancellation signal
            info!("Unsubscribed from Redis channel: {}", channel);
        } else {
            warn!(
                "Attempted to unsubscribe from channel '{}' that was not subscribed",
                channel
            );
        }
        Ok(())
    }

    async fn health_check(&self) -> anyhow::Result<bool> {
        match self.get_connection().await {
            Ok(mut conn) => {
                let result: RedisResult<String> = redis::cmd("PING").query_async(&mut conn).await;
                match result {
                    Ok(_) => Ok(true),
                    Err(e) => {
                        error!("Redis health check failed: {}", e);
                        Ok(false)
                    }
                }
            }
            Err(e) => {
                error!("Failed to get Redis connection for health check: {}", e);
                Ok(false)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_redis_connection() {
        // Skip test if Redis is not available
        let client = match RedisPubSubClient::new_with_default_config().await {
            Ok(c) => c,
            Err(_) => {
                println!("Skipping test: Redis not available");
                return;
            }
        };

        assert!(client.health_check().await.unwrap());
    }

    #[tokio::test]
    async fn test_message_serialization() {
        let message = PubSubMessage::new(
            "test_channel".to_string(),
            serde_json::json!({"test": "data"}),
        );

        let serialized = serde_json::to_string(&message).unwrap();
        let deserialized: PubSubMessage = serde_json::from_str(&serialized).unwrap();

        assert_eq!(message.id, deserialized.id);
        assert_eq!(message.channel, deserialized.channel);
        assert_eq!(message.payload, deserialized.payload);
    }

    #[tokio::test]
    async fn test_from_serializable() {
        #[derive(Serialize)]
        struct TestData {
            name: String,
            value: i32,
        }

        let test_data = TestData {
            name: "test".to_string(),
            value: 42,
        };

        let message =
            PubSubMessage::from_serializable("test_channel".to_string(), &test_data).unwrap();

        assert_eq!(message.channel, "test_channel");
        assert_eq!(message.payload["name"], "test");
        assert_eq!(message.payload["value"], 42);
    }
}
