# Generate Embedding Polyfill Documentation

This document provides comprehensive documentation for the `generateEmbedding` polyfill in Kriya's V8 JavaScript runtime, which enables text embedding generation through integration with the Prajna service via Redis PubSub.

## Overview

The `generateEmbedding` polyfill allows JavaScript code running in Kriya's V8 runtime to generate embeddings for text content. It provides a seamless interface to the Prajna embedding service through the Redis PubSub bridge implemented in Anucha.

### Key Features

- **Asynchronous Operation**: Returns a Promise that resolves with actual embedding results
- **Text Chunking**: Automatically chunks large text into manageable pieces
- **Metadata Support**: Allows custom metadata to be attached to embeddings
- **Real-time Processing**: Integrates with live Prajna service via Kafka/Redis bridge
- **Parameter Validation**: Comprehensive input validation and error handling
- **Correlation Tracking**: Maintains request-response correlation across async operations

## Function Signature

```javascript
generateEmbedding(content, options) -> Promise<Array>
```

### Parameters

#### `content` (string, required)
The text content to generate embeddings for.

**Validation:**
- Must be a non-empty string
- Whitespace-only content is rejected

**Example:**
```javascript
const content = "This is a document that needs to be embedded for semantic search.";
```

#### `options` (object, required)
Configuration object containing embedding parameters.

**Required Properties:**

- **`collectionName`** (string): Target collection name for the embeddings
  - Cannot be empty or whitespace-only
  - Used for organizing embeddings in the vector database

**Optional Properties:**

- **`chunkSize`** (number): Maximum size of text chunks (default: 1000)
  - Must be an integer between 1 and 10,000
  - Larger chunks may contain more context but use more memory
  
- **`overlap`** (number): Overlap between consecutive chunks (default: 200)
  - Must be an integer between 0 and 5,000
  - Must be smaller than `chunkSize`
  - Helps maintain context across chunk boundaries
  
- **`metadata`** (object): Custom metadata to attach to embeddings (default: {})
  - Can contain any JSON-serializable data
  - Useful for filtering and organizing embeddings

### Return Value

Returns a `Promise` that resolves to an array of embedding objects:

```javascript
[
  {
    "vector": [0.1, 0.2, 0.3, ...], // Embedding vector (array of floats)
    "payload": {
      "chunk_id": 0,              // Sequential chunk identifier
      "start_index": 0,           // Starting character position
      "end_index": 49,            // Ending character position
      "text": "chunk text...",    // Original text chunk
      "file_name": "unknown_file" // Source file identifier
    }
  },
  // ... more embedding objects for additional chunks
]
```

## Usage Examples

### Basic Usage

```javascript
try {
  const result = await generateEmbedding("This is a test document.", {
    collectionName: "my-documents"
  });
  
  console.log("Generated embeddings:", result);
  console.log("Number of chunks:", result.length);
} catch (error) {
  console.error("Embedding generation failed:", error.message);
}
```

### Advanced Usage with Custom Options

```javascript
const result = await generateEmbedding(`
  This is a longer document that will be chunked into smaller pieces.
  Each chunk will be processed separately to generate embeddings.
  The overlap parameter ensures context is maintained across chunks.
`, {
  collectionName: "research-papers",
  chunkSize: 500,
  overlap: 100,
  metadata: {
    title: "Research Paper Title",
    author: "John Doe",
    category: "machine-learning",
    timestamp: new Date().toISOString(),
    tags: ["nlp", "embeddings", "research"]
  }
});

// Process each embedding
result.forEach((embedding, index) => {
  console.log(`Chunk ${index + 1}:`, {
    text: embedding.payload.text,
    vectorLength: embedding.vector.length,
    startPos: embedding.payload.start_index,
    endPos: embedding.payload.end_index
  });
});
```

### Batch Processing

```javascript
const documents = [
  "First document content...",
  "Second document content...",
  "Third document content..."
];

const embeddings = await Promise.all(
  documents.map((doc, index) => 
    generateEmbedding(doc, {
      collectionName: "batch-documents",
      metadata: { docId: index, batchId: "batch-001" }
    })
  )
);

console.log(`Processed ${embeddings.length} documents`);
```

## Architecture Integration

### Data Flow

1. **JavaScript Call**: `generateEmbedding()` called in V8 runtime
2. **Redis Publish**: Request published to `kriya:tool:prajna:generate:embedding:request`
3. **Anucha Bridge**: Forwards Redis message to Kafka topic `prajna` with event `ToolGenerateEmbedding`
4. **Prajna Processing**: Prajna service processes embedding request
5. **Kafka Response**: Prajna publishes result to Kafka topic `kriya` with event `ToolGenerateEmbeddingSuccess`
6. **Anucha Bridge**: Forwards Kafka response to Redis channel `kriya:tool:prajna:generate:embedding:response`
7. **Promise Resolution**: JavaScript promise resolves with actual embedding data

### Request Format

The polyfill constructs a request matching the `GetEmbeddingRequest` structure:

```json
{
  "correlation_id": "uuid-v4",
  "content": "text content",
  "payload": {
    "content": "text content",
    "collectionName": "collection-name",
    "metadata": { /* custom metadata */ },
    "chunkSize": 1000,
    "overlap": 200
  },
  "timestamp": 1234567890
}
```

### Response Format

The polyfill receives and returns the processed embedding data:

```json
{
  "collectionName": "collection-name",
  "vectors": [
    {
      "vector": [0.1, 0.2, 0.3, ...],
      "payload": {
        "chunk_id": 0,
        "start_index": 0,
        "end_index": 49,
        "text": "chunk text",
        "file_name": "unknown_file"
      }
    }
  ]
}
```

## Error Handling

### Common Errors

#### Missing Arguments
```javascript
// Error: generateEmbedding requires 2 arguments
await generateEmbedding();
await generateEmbedding("content only");
```

#### Empty Content
```javascript
// Error: Content cannot be empty
await generateEmbedding("", { collectionName: "test" });
await generateEmbedding("   ", { collectionName: "test" });
```

#### Missing Collection Name
```javascript
// Error: options.collectionName is required
await generateEmbedding("content", {});
await generateEmbedding("content", { collectionName: "" });
```

#### Invalid Parameters
```javascript
// Error: chunkSize must be an integer between 1 and 10000
await generateEmbedding("content", {
  collectionName: "test",
  chunkSize: 0
});

// Error: overlap must be smaller than chunkSize
await generateEmbedding("content", {
  collectionName: "test",
  chunkSize: 100,
  overlap: 150
});
```

### Error Response Structure

When errors occur, the promise is rejected with descriptive error messages:

```javascript
try {
  await generateEmbedding(invalidInput);
} catch (error) {
  console.error("Error details:", {
    message: error.message,
    // Additional context may be available depending on error type
  });
}
```

## Performance Considerations

### Chunking Strategy

- **Smaller chunks**: Faster processing, less context
- **Larger chunks**: More context, higher memory usage
- **Optimal range**: 500-2000 characters per chunk

### Overlap Considerations

- **No overlap**: Risk of losing context at boundaries
- **High overlap**: Redundant processing, increased storage
- **Recommended**: 10-20% of chunk size

### Timeout Configuration

- Default timeout: 60 seconds
- Longer documents may require more processing time
- Network latency affects total response time

## Best Practices

### 1. Chunk Size Optimization

```javascript
// Good: Balanced chunk size for most content
const result = await generateEmbedding(content, {
  collectionName: "documents",
  chunkSize: 1000,
  overlap: 200
});
```

### 2. Meaningful Metadata

```javascript
// Good: Rich metadata for better organization
const result = await generateEmbedding(content, {
  collectionName: "articles",
  metadata: {
    source: "website.com",
    category: "technology",
    publishDate: "2024-01-01",
    language: "en",
    quality: "high"
  }
});
```

### 3. Error Handling

```javascript
// Good: Comprehensive error handling
async function generateEmbeddingsSafely(content, options) {
  try {
    const result = await generateEmbedding(content, options);
    return { success: true, data: result };
  } catch (error) {
    console.error("Embedding generation failed:", error.message);
    return { success: false, error: error.message };
  }
}
```

### 4. Batch Processing

```javascript
// Good: Process documents in manageable batches
async function processBatch(documents, batchSize = 5) {
  const results = [];
  
  for (let i = 0; i < documents.length; i += batchSize) {
    const batch = documents.slice(i, i + batchSize);
    const batchResults = await Promise.all(
      batch.map(doc => generateEmbedding(doc.content, {
        collectionName: "batch-docs",
        metadata: { ...doc.metadata, batchIndex: Math.floor(i / batchSize) }
      }))
    );
    results.push(...batchResults);
    
    // Optional: Add delay between batches to avoid overwhelming the service
    if (i + batchSize < documents.length) {
      await new Promise(resolve => setTimeout(resolve, 1000));
    }
  }
  
  return results;
}
```

## Testing

### Unit Tests

The polyfill includes comprehensive test coverage:

- `test_generate_embedding_basic_functionality`
- `test_generate_embedding_with_custom_options`
- `test_generate_embedding_parameter_validation`
- `test_generate_embedding_comprehensive_options`
- `test_generate_embedding_redis_publish_verification`

### Integration Tests

Tests verify end-to-end functionality:

- Redis PubSub communication
- Kafka bridge integration
- Prajna service interaction
- Response correlation tracking

### Running Tests

```bash
cd kriya
cargo test test_generate_embedding -- --nocapture
```

## Troubleshooting

### Common Issues

#### Redis Connection Problems
```
Error: Failed to create Redis client
```
- Verify Redis is running on default port (6379)
- Check REDIS_URL environment variable
- Ensure network connectivity

#### Kafka Bridge Issues
```
Error: Timeout waiting for response
```
- Verify Anucha service is running with correct configuration
- Check that `kriya.anucha.yaml` includes embedding event mappings
- Ensure Kafka is accessible

#### Prajna Service Issues
```
Error: No response from embedding service
```
- Verify Prajna service is running and healthy
- Check Prajna logs for processing errors
- Ensure Prajna is subscribed to correct Kafka topics

### Debugging Steps

1. **Check Service Status**:
   ```bash
   # Redis
   docker ps | grep redis
   docker exec redis redis-cli ping
   
   # Kafka
   docker ps | grep kafka
   
   # Anucha
   ps aux | grep anucha
   
   # Prajna
   ps aux | grep prajna
   ```

2. **Monitor Redis Channels**:
   ```bash
   # Subscribe to request channel
   docker exec redis redis-cli SUBSCRIBE "kriya:tool:prajna:generate:embedding:request"
   
   # Subscribe to response channel
   docker exec redis redis-cli SUBSCRIBE "kriya:tool:prajna:generate:embedding:response"
   ```

3. **Check Anucha Configuration**:
   - Verify `kriya.anucha.yaml` contains embedding event mappings
   - Ensure `pubsub.events` includes both `redis_to_kafka` and `kafka_to_redis` entries
   - Check that topic names match across services

## API Compliance

The polyfill implements the `GetEmbeddingRequest` structure expected by Prajna:

```rust
pub struct GetEmbeddingRequest {
    pub content: String,
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    pub metadata: serde_json::Value,
    #[serde(rename = "chunkSize")]
    pub chunk_size: usize,
    pub overlap: usize,
}
```

This ensures compatibility with the Prajna embedding service and maintains consistent data structures across the system.

## Security Considerations

- **Input Validation**: All parameters are validated before processing
- **Content Sanitization**: Text content is processed safely
- **Metadata Filtering**: Metadata objects are validated for JSON compatibility
- **Timeout Protection**: Requests are automatically timed out to prevent hanging
- **Error Disclosure**: Error messages are informative but don't expose internal details

## Future Enhancements

- **Text-to-Vector Conversion**: Direct text embedding without requiring pre-computed vectors
- **Batch Processing**: Native support for multiple documents in a single request
- **Streaming**: Support for processing large documents in chunks with streaming responses
- **Caching**: Intelligent caching of frequently requested embeddings
- **Model Selection**: Allow selection of different embedding models
- **Progress Tracking**: Real-time progress updates for long-running operations
```

Now I'll update the context.txt file:

```
Project Context: Event-Driven Microservices with Tantra, Anucha, and Prajna

This Rust-based system implements an event-driven microservices architecture built around Kafka. It consists of three main components:

1. Tantra (API Gateway)
- Uses Axum for HTTP APIs.
- Handles client requests, performs HMAC-based API key authentication.
- Converts API requests into JSON events and sends them to a Kafka topic.
- Maintains a correlation_id to track responses and route them back to clients.
- Reads API definitions from a config file and supports dynamic route creation.

2. Anucha (Sidecar Service)
- Listens to Kafka events (event_topic).
- Processes each event's business logic generically.
- Sends responses back to a designated response_topic.
- Designed to be lightweight and reusable across multiple services.

3. Prajna (Orchestrator - Planned)
- Future component to handle orchestration, decisioning, or LLM-based workflows.
- Will manage routing, rules, and possibly service state/context.


4. Smriti (DB + Vector Service)
- Handles both traditional database and vector database operations.
- Provides a unified abstraction layer to persist and retrieve structured data and semantic embeddings.
- Integrates with vector databases like Qdrant, and optionally with SQL/NoSQL databases.
- Designed for modularity so it can evolve to support multiple storage backends and embed use-cases.

5. Kriya (Agent Execution Service)
- Subscribes to agent-related events from Dhaara (Kafka).
- Responsible for executing tasks as described in the Agent Design Protocol.
- Based on the Google A2A (Agent-to-Agent) execution model, enabling structured, autonomous task delegation.
- Executes agent workflows and sends responses or updates back via the event bus.
- Works in coordination with Prajna (orchestrator) to fulfill multi-agent or complex interaction flows.
- Includes V8 JavaScript runtime with polyfills for vector queries and embedding generation that integrate with Redis PubSub.

Technical Highlights:
- JSON is used for serialization for flexibility and ease of use.
- Kafka is used for async messaging between services.
- Redis PubSub bridge in Anucha enables bidirectional communication between Kafka and Redis channels.
- V8 JavaScript runtime provides polyfills for vector search (queryVector) and embedding generation (generateEmbedding).
- HMAC-based authentication with x-api-key and Authorization header:
  Clients sign a base64url-encoded JWT-like message using HS256 with their API secret.
  The server verifies this signature and parses the payload if valid and within time bounds.
- Middleware in Axum is used to apply authentication globally.
- Tantra APIs can be defined and driven from a config file (e.g., for POST /greet, send "test_event" to Kafka).
- Smriti enables unified DB access and similarity search by bridging structured and semantic storage needs.

Goals:
- Decoupled, pluggable, observable architecture.
- Allow dynamic event-driven flows without changing code for each route.
- Ensure secure access via HMAC auth and structured message passing.
- Provide JavaScript runtime capabilities for agent execution with seamless service integration.

Used Crates: axum, serde, tokio, uuid, rdkafka, hmac, sha2, base64, anyhow, redis, redis_pubsub, rusty_v8