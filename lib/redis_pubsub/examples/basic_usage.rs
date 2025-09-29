use redis_pubsub::{PubSubClient, PubSubMessage, RedisPubSubClient};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::sleep;

#[derive(Debug, Serialize, Deserialize)]
struct ChatMessage {
    user: String,
    message: String,
    room: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct SystemNotification {
    event_type: String,
    data: serde_json::Value,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt::init();

    // Create Redis client with default configuration
    let client = RedisPubSubClient::new_with_default_config().await?;

    // Check health
    println!("Redis health check: {}", client.health_check().await?);

    // Example 1: Simple string message
    let simple_message = PubSubMessage::new(
        "notifications".to_string(),
        serde_json::json!("Hello, World!"),
    );
    client.publish("notifications", &simple_message).await?;
    println!("Published simple message");

    // Example 2: Structured message using from_serializable
    let chat_msg = ChatMessage {
        user: "alice".to_string(),
        message: "Hello everyone!".to_string(),
        room: "general".to_string(),
    };
    let chat_message = PubSubMessage::from_serializable("chat".to_string(), &chat_msg)?;
    client.publish("chat", &chat_message).await?;
    println!("Published chat message");

    // Example 3: System notification
    let system_notif = SystemNotification {
        event_type: "user_joined".to_string(),
        data: serde_json::json!({
            "user_id": "123",
            "username": "bob",
            "timestamp": chrono::Utc::now().to_rfc3339()
        }),
    };
    let system_message = PubSubMessage::from_serializable("system".to_string(), &system_notif)?;
    client.publish("system", &system_message).await?;
    println!("Published system notification");

    // Example 4: Subscribe to a channel
    println!("Subscribing to 'chat' channel...");
    let mut chat_receiver = client.subscribe("chat").await?;

    // Spawn a task to listen for messages
    let listener_handle = tokio::spawn(async move {
        while let Some(message) = chat_receiver.recv().await {
            println!("Received message: {:?}", message);

            // Try to deserialize back to ChatMessage
            if let Ok(chat_msg) = serde_json::from_value::<ChatMessage>(message.payload) {
                println!("Chat from {}: {}", chat_msg.user, chat_msg.message);
            }
        }
    });

    // Send a few more messages
    sleep(Duration::from_millis(100)).await;

    let msg2 = ChatMessage {
        user: "charlie".to_string(),
        message: "How's everyone doing?".to_string(),
        room: "general".to_string(),
    };
    let chat_message2 = PubSubMessage::from_serializable("chat".to_string(), &msg2)?;
    client.publish("chat", &chat_message2).await?;

    let msg3 = ChatMessage {
        user: "diana".to_string(),
        message: "Great! Working on some Redis pub/sub examples.".to_string(),
        room: "general".to_string(),
    };
    let chat_message3 = PubSubMessage::from_serializable("chat".to_string(), &msg3)?;
    client.publish("chat", &chat_message3).await?;

    // Let messages process
    sleep(Duration::from_millis(500)).await;

    // Unsubscribe
    client.unsubscribe("chat").await?;
    println!("Unsubscribed from chat");

    // Give a moment for cleanup
    sleep(Duration::from_millis(100)).await;

    // Cancel the listener task
    listener_handle.abort();

    println!("Example completed successfully!");
    Ok(())
}
