# Redis PubSub Bridge Implementation

This document provides a comprehensive guide for the Redis PubSub bridge functionality in Anucha, enabling bidirectional communication between Kafka and Redis channels.

## Overview

The Redis PubSub bridge allows Anucha to act as a translator between Kafka events and Redis pub/sub messages. This enables services that use Redis PubSub to seamlessly integrate with the Kafka-based event-driven architecture.

### Key Features
- **Bidirectional Communication**: Both `redis_to_kafka` and `kafka_to_redis` event flows
- **Correlation ID Tracking**: Maintains request-response correlation across Redis and Kafka
- **Configurable Mappings**: Flexible event routing configuration
- **Real-time Processing**: Low-latency event forwarding without HTTP overhead

## Architecture

### Components
1. **Redis Subscriber**: Listens to Redis channels and forwards to Kafka
2. **Redis Publisher**: Receives Kafka events and publishes to Redis channels
3. **Pending Requests Map**: Tracks correlation IDs for request-response matching
4. **Event Mappings**: Configuration-driven routing between Redis and Kafka

### Flow Types

#### Redis → Kafka (redis_to_kafka)
1. Client publishes request to Redis channel
2. Anucha Redis Subscriber receives message
3. Message is forwarded to Kafka topic
4. Correlation ID is tracked for response handling
5. Service processes Kafka event and responds

#### Kafka → Redis (kafka_to_redis)
1. Service publishes response to Kafka topic
2. Anucha receives Kafka event
3. Event is published to Redis channel
4. Client receives response via Redis subscription

## Configuration

The functionality is configured in the `pubsub.events` section of the Anucha config file:

```yaml
pubsub:
  prefix: "kriya"  # Redis channel prefix
  events:
    # Redis -> Kafka: Subscribe from Redis, publish to Kafka
    - event_type: "redis_to_kafka"
      subscribe_channel: "tool:smriti:vector:query:request"
      publish_channel: "tool:smriti:vector:query:response"
      kafka_topic: "smriti"
      kafka_event: "ToolVectorQuery"

    # Kafka -> Redis: Subscribe from Kafka, publish to Redis
    - event_type: "kafka_to_redis"
      subscribe_channel: ""  # Not used for kafka_to_redis
      publish_channel: "tool:smriti:vector:query:response"
      kafka_topic: "kriya"  # Must match one of the input_topics
      kafka_event: "QueryVectorSuccess"
```

### Configuration Fields
- `event_type`: Either "redis_to_kafka" or "kafka_to_redis"
- `subscribe_channel`: Redis channel to listen on (for redis_to_kafka)
- `publish_channel`: Redis channel to publish to
- `kafka_topic`: Kafka topic involved in the mapping
- `kafka_event`: Kafka event key for routing

## Implementation Details

### Redis Subscriber (redis_to_kafka)
- Creates Redis client and subscribes to configured channels
- Extracts correlation ID from incoming messages
- Registers pending requests for response tracking
- Converts Redis message to Kafka event format
- Forwards to designated Kafka topic

### Redis Publisher (kafka_to_redis)
- Maintains mappings for direct Kafka→Redis event routing
- Tracks pending requests with correlation IDs
- Handles both pending responses and direct event forwarding
- Publishes formatted responses to Redis channels

### Event Processing Order
1. **Priority Check**: kafka_to_redis events are processed first in main event loop
2. **Route Processing**: If not handled by Redis, proceeds to HTTP route processing
3. **Response Handling**: Route responses also check for Redis publishing

### Message Format

#### Redis Request Message
```json
{
  "correlation_id": "uuid-v4",
  "payload": {
    "collectionName": "test-collection",
    "query_vector": [0.1, 0.2, ...],
    "top_k": 10
  },
  "path_params": {"agent_id": "123"},
  "query_params": {"limit": "10"}
}
```

#### Redis Response Message
```json
{
  "correlation_id": "uuid-v4",
  "original_message_id": "redis-message-id",
  "event_type": "ResponseSuccess",
  "initiated_by": "service-name",
  "timestamp": "2024-01-01T12:00:00.000Z",
  "status": "success",
  "payload": {
    // Actual response data
  }
}
```

## Use Cases

### Vector Query Integration
- Kriya V8 polyfills publish vector queries to Redis
- Anucha forwards to Smriti via Kafka
- Results return through Kafka→Redis bridge
- JavaScript receives actual vector search results

### Tool Execution
- Agent tools communicate via Redis for real-time interaction
- Background processing via Kafka for heavy operations
- Seamless bridging between sync and async patterns

## Debug Steps

### 1. Check Anucha Startup Logs

When Anucha starts, it should log the loaded mappings:

```
INFO Created Redis publisher with 0 pending request mappings and 1 kafka_to_redis mappings
INFO Kafka-to-Redis (direct) mappings:
INFO   QueryVectorSuccess -> kriya:tool:smriti:vector:query:response
```

**If you don't see this:**
- Check that the config file is being loaded correctly
- Verify the YAML syntax is correct
- Ensure `pubsub` section is present and properly configured

### 2. Verify Kafka Subscription

Anucha should subscribe to the topics listed in `dhara.input_topics`:

```
INFO Subscribing to topics: ["general", "kriya"]
```

**If the topic is missing:**
- Add the topic to `dhara.input_topics` in your config
- Restart Anucha

### 3. Test Event Reception

When a matching event arrives, you should see:

```
INFO Event parsed Event { initiated_by: "...", correlation_id: "...", ... }
INFO Checking if event 'QueryVectorSuccess' matches kafka_to_redis mapping
INFO ✅ Found direct Kafka-to-Redis mapping for event 'QueryVectorSuccess' -> channel: kriya:tool:smriti:vector:query:response
INFO Event 'QueryVectorSuccess' (correlation_id: ...) was handled by direct kafka_to_redis mapping
```

**If you see "No direct Kafka-to-Redis mapping found":**
- Check that the event key exactly matches the `kafka_event` in your config
- Verify the event is coming on the correct topic

### 4. Check Redis Publishing

Successful Redis publishing should show:

```
INFO Published response to Redis: channel='kriya:tool:smriti:vector:query:response', correlation_id='...'
```

**If publishing fails:**
- Check Redis connectivity (REDIS_URL environment variable)
- Verify Redis is running and accessible
- Check Redis logs for any errors

## Testing Tools

### Manual Testing with Command Line

Use the provided test script:

```bash
./test_kafka_to_redis.sh
```

### Using kafkacat/kcat

Publish a test event:

```bash
echo '{"initiated_by":"test","correlation_id":"test-123","event_type":"ResponseSuccess","router":{"path_params":{},"query_params":{}},"payload":{"test":"data"}}' | \
kcat -P -b localhost:9092 -t kriya -k QueryVectorSuccess
```

### Using Redis CLI

Subscribe to the Redis channel:

```bash
redis-cli SUBSCRIBE kriya:tool:smriti:vector:query:response
```

## Common Issues

### 1. Event Not Matched

**Symptoms:**
```
INFO Event 'SomeOtherEvent' was not handled by kafka_to_redis mapping, proceeding to route processing
INFO No route configuration found for event 'SomeOtherEvent'
```

**Solutions:**
- Verify the event key exactly matches the `kafka_event` in your config
- Check that the event is being published with the correct key
- Ensure case sensitivity is correct

### 2. Redis Connection Issues

**Symptoms:**
```
ERROR Failed to initialize Redis publisher client: Connection refused
```

**Solutions:**
- Check Redis is running: `redis-cli ping`
- Verify REDIS_URL environment variable (default: `redis://localhost:6379`)
- Check network connectivity to Redis server

### 3. Kafka Subscription Issues

**Symptoms:**
```
ERROR Kafka error: Consumer error: Local: Broker transport failure
```

**Solutions:**
- Check Kafka is running: `nc -z localhost 9092`
- Verify KAFKA_BROKER environment variable (default: `0.0.0.0:9092`)
- Check that the topic exists: `kafka-topics --list --bootstrap-server localhost:9092`

### 4. Missing Events

**Symptoms:** Events are published to Kafka but not appearing in Redis

**Debug Steps:**
1. Check Anucha is running and connected to both Kafka and Redis
2. Verify the event key matches exactly (case-sensitive)
3. Check the topic is in the `input_topics` list
4. Monitor Anucha logs for any error messages
5. Use Redis MONITOR command to see all Redis activity

### 5. Wrong Redis Channel

**Symptoms:** Events appear in Redis but on the wrong channel

**Solutions:**
- Check the `prefix` configuration
- Verify the `publish_channel` setting
- Remember the final channel is `{prefix}:{publish_channel}`

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `REDIS_URL` | `redis://localhost:6379` | Redis connection string |
| `KAFKA_BROKER` | `0.0.0.0:9092` | Kafka broker address |

## Event Format

The event published to Redis will have this structure:

```json
{
  "correlation_id": "original-correlation-id",
  "original_message_id": "correlation-id-or-generated",
  "event_type": "ResponseSuccess",
  "initiated_by": "service-name",
  "timestamp": "2024-01-01T12:00:00.000Z",
  "status": "success",
  "payload": {
    // Original Kafka event payload
  }
}
```

## Performance Considerations

- kafka_to_redis events are processed immediately and skip HTTP route processing
- This provides lower latency than route-based processing
- Multiple kafka_to_redis mappings can be configured simultaneously
- Events are processed asynchronously and won't block other Kafka message processing

## Implementation Notes

### Thread Safety
- Uses `Arc<Mutex<HashMap>>` for pending requests tracking
- Global static variables for cross-request coordination
- Separate tokio runtimes for V8 integration

### Performance Optimizations
- Direct kafka_to_redis events skip HTTP route processing
- Async message handling prevents blocking
- Connection pooling for Redis clients
- Efficient correlation ID cleanup

### Error Handling
- Timeout mechanisms for pending requests
- Graceful degradation when Redis/Kafka unavailable
- Detailed logging for debugging
- Automatic cleanup of stale requests

## Troubleshooting Checklist

- [ ] Anucha service is running with pubsub configuration
- [ ] Redis and Kafka are both accessible
- [ ] Config file has correct event mappings
- [ ] Topic is listed in `dhara.input_topics`
- [ ] Event keys match exactly (case-sensitive)
- [ ] Redis channel names use correct prefix format
- [ ] Correlation IDs are properly generated and tracked
- [ ] No errors in Anucha logs
- [ ] Services are publishing events with correct keys