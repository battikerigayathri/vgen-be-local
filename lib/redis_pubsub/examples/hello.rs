use redis_pubsub::{PubSubClient, PubSubMessage, RedisPubSubClient};
use std::time::Duration;
use tokio::time::sleep;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    println!("Hello from Redis Pub/Sub library!");

    // Try to connect to Redis
    match RedisPubSubClient::new_with_default_config().await {
        Ok(client) => {
            // Example 4: Subscribe to a channel
            println!("Subscribing to 'hello' channel...");
            let mut chat_receiver = client.subscribe("hello").await?;

            // Spawn a task to listen for messages
            let _listener_handle = tokio::spawn(async move {
                while let Some(message) = chat_receiver.recv().await {
                    println!("Received message: {:?}", message);

                    // Try to deserialize back to ChatMessage
                    if let Ok(chat_msg) = serde_json::from_value::<String>(message.payload) {
                        println!("Event from hello channel {}", chat_msg);
                    }
                }
            });
            println!("✅ Successfully connected to Redis");

            // Test health check
            match client.health_check().await {
                Ok(true) => println!("✅ Redis health check passed"),
                Ok(false) => println!("❌ Redis health check failed"),
                Err(e) => println!("❌ Health check error: {}", e),
            }

            // Send a simple message
            let message =
                PubSubMessage::new("hello".to_string(), serde_json::json!("Hello World!"));

            match client.publish("hello", &message).await {
                Ok(()) => println!("✅ Message published successfully"),
                Err(e) => println!("❌ Failed to publish message: {}", e),
            }
            sleep(Duration::from_millis(500)).await;
        }
        Err(e) => {
            println!("❌ Failed to connect to Redis: {}", e);
            println!("Make sure Redis is running on localhost:6379");
        }
    }

    println!("Hello example completed!");
    Ok(())
}
