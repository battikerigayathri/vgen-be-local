# Redis Pub/Sub Library

A generic, async Redis publish-subscribe library for Rust applications, designed for reliable message passing between services.

## Features

- **Async/Await Support**: Built with Tokio for high-performance async operations
- **Generic Message Types**: Support for any serializable data structure
- **Connection Management**: Automatic connection retry with configurable parameters
- **Health Checking**: Built-in health check functionality
- **Subscription Management**: Easy subscribe/unsubscribe with proper cleanup
- **Type Safety**: Strongly typed messages with serde serialization
- **Logging**: Comprehensive logging with tracing

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
redis_pubsub = { path = "path/to/redis_pubsub" }
tokio = { version = "1.0", features = ["full"] }
serde = { version = "1.0", features = ["derive"] }
```

## Quick Start

```rust
use redis_pubsub::{PubSubClient, PubSubMessage, RedisPubSubClient};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct MyMessage {
    id: String,
    content: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Create client with default config (reads REDIS_URL env var)
    let client = RedisPubSubClient::new_with_default_config().await?;

    // Create and publish a message
    let data = MyMessage {
        id: "123".to_string(),
        content: "Hello, World!".to_string(),
    };
    let message = PubSubMessage::from_serializable("my_channel".to_string(), &data)?;
    client.publish("my_channel", &message).await?;

    // Subscribe to receive messages
    let mut receiver = client.subscribe("my_channel").await?;
    
    // Listen for messages
    while let Some(message) = receiver.recv().await {
        if let Ok(my_msg) = serde_json::from_value::<MyMessage>(message.payload) {
            println!("Received: {} - {}", my_msg.id, my_msg.content);
        }
    }

    Ok(())
}
```

## Configuration

### Environment Variables

- `REDIS_URL`: Redis connection URL (default: `redis://localhost:6379`)

### Custom Configuration

```rust
use redis_pubsub::{RedisConfig, RedisPubSubClient};

let config = RedisConfig {
    url: "redis://localhost:6379".to_string(),
    connection_pool_size: 10,
    retry_attempts: 3,
    retry_delay_ms: 1000,
};

let client = RedisPubSubClient::new(config).await?;
```

## API Reference

### PubSubMessage

The core message structure used for all pub/sub operations.

```rust
pub struct PubSubMessage {
    pub id: String,           // Unique message ID (UUID)
    pub channel: String,      // Channel name
    pub payload: serde_json::Value,  // Message payload
    pub timestamp: u64,       // Unix timestamp
}
```

#### Methods

- `new(channel: String, payload: serde_json::Value) -> Self`
- `from_serializable<T: Serialize>(channel: String, data: &T) -> anyhow::Result<Self>`

### PubSubClient Trait

The main interface for pub/sub operations.

```rust
#[async_trait]
pub trait PubSubClient: Send + Sync {
    async fn publish(&self, channel: &str, message: &PubSubMessage) -> anyhow::Result<()>;
    async fn subscribe(&self, channel: &str) -> anyhow::Result<mpsc::Receiver<PubSubMessage>>;
    async fn unsubscribe(&self, channel: &str) -> anyhow::Result<()>;
    async fn health_check(&self) -> anyhow::Result<bool>;
}
```

### RedisPubSubClient

The concrete implementation of the PubSubClient trait.

#### Methods

- `new(config: RedisConfig) -> anyhow::Result<Self>`
- `new_with_default_config() -> anyhow::Result<Self>`

## Examples

### Basic Usage

See `examples/basic_usage.rs` for a comprehensive example showing:
- Publishing different types of messages
- Subscribing to channels
- Handling structured data
- Proper cleanup and unsubscription

Run the example:

```bash
cargo run --example basic_usage
```

### Custom Message Types

```rust
#[derive(Serialize, Deserialize, Debug)]
struct ChatMessage {
    user: String,
    message: String,
    room: String,
}

// Create and publish
let chat_msg = ChatMessage {
    user: "alice".to_string(),
    message: "Hello everyone!".to_string(),
    room: "general".to_string(),
};

let message = PubSubMessage::from_serializable("chat".to_string(), &chat_msg)?;
client.publish("chat", &message).await?;

// Receive and deserialize
let mut receiver = client.subscribe("chat").await?;
while let Some(message) = receiver.recv().await {
    if let Ok(chat_msg) = serde_json::from_value::<ChatMessage>(message.payload) {
        println!("Chat from {}: {}", chat_msg.user, chat_msg.message);
    }
}
```

## Error Handling

The library uses `anyhow::Result` for error handling. Common error scenarios:

- **Connection failures**: Automatic retry with exponential backoff
- **Serialization errors**: Invalid data structure serialization
- **Channel errors**: Issues with subscription/publishing

```rust
match client.publish("my_channel", &message).await {
    Ok(()) => println!("Message published successfully"),
    Err(e) => eprintln!("Failed to publish: {}", e),
}
```

## Logging

The library uses `tracing` for logging. Initialize tracing in your application:

```rust
tracing_subscriber::fmt::init();
```

Log levels:
- `INFO`: Connection events, subscription changes
- `DEBUG`: Message details, subscription lifecycle
- `WARN`: Retry attempts, unsubscribe from non-existent channels
- `ERROR`: Connection failures, serialization errors

## Testing

Run the test suite:

```bash
cargo test -p redis_pubsub
```

Note: Tests require a running Redis instance. If Redis is not available, connection tests will be skipped.

## Performance Considerations

- **Connection Pooling**: The library manages connections efficiently with configurable pool size
- **Message Batching**: Consider batching messages for high-throughput scenarios
- **Channel Cleanup**: Always unsubscribe from channels when done to prevent memory leaks
- **Serialization**: Use efficient serialization formats for large payloads

## Thread Safety

The library is fully thread-safe and can be used across multiple async tasks:

```rust
let client = Arc::new(RedisPubSubClient::new_with_default_config().await?);

// Share client across tasks
let client_clone = Arc::clone(&client);
tokio::spawn(async move {
    // Use client_clone in this task
});
```

## License

[Add your license information here]