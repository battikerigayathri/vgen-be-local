# Query Records Polyfill Documentation

## Overview

The `query_records` polyfill provides a JavaScript API for querying and searching records from collections using Redis pub/sub messaging. It follows the same architectural patterns as the existing `vector_query` polyfill and integrates seamlessly with the V8 JavaScript runtime.

## Features

- **Promise-based API**: Returns promises for async operation handling
- **Comprehensive validation**: Input parameter validation with meaningful error messages
- **Redis integration**: Uses Redis pub/sub for request/response communication
- **Flexible querying**: Supports both text and object-based queries
- **Advanced filtering**: Complex filter support with nested objects and arrays
- **Pagination**: Built-in limit and offset parameters
- **Sorting**: Configurable sort field and order
- **Error handling**: Robust error handling with timeout support

## API Reference

### Function Signature

```javascript
queryRecords(documentQueries) -> Promise<Object>
```

### Parameters

#### `documentQueries` (required)
- **Type**: `Array`
- **Description**: Array of document query objects
- **Structure**: Each query object must contain:
  - **`collectionName`** (String): Name of the collection to search
    - Cannot be empty
    - Must be a valid string
  - **`query`** (Object): MongoDB-style query object
    - Can be an empty object `{}` to match all documents
    - Supports all MongoDB query operators
- **Examples**:
  ```javascript
  // Single collection query
  [
    {
      collectionName: "documents",
      query: { $text: { $search: "artificial intelligence" } }
    }
  ]
  
  // Multiple collection queries
  [
    {
      collectionName: "skillConfig",
      query: {}
    },
    {
      collectionName: "chat",
      query: { "_id": "682cc6d8bf339bb8e9ea4258" }
    }
  ]
  
  // Complex query with filters
  [
    {
      collectionName: "research_papers",
      query: {
        $text: { $search: "machine learning" },
        status: "published",
        year: { $gte: 2020 },
        category: { $in: ["AI", "ML"] }
      }
    }
  ]
  ```

## Usage Examples

### Single Collection Query

```javascript
const result = await queryRecords([
  {
    collectionName: "documents",
    query: { $text: { $search: "search term" } }
  }
]);
```

### Multiple Collection Queries

```javascript
const result = await queryRecords([
  {
    collectionName: "skillConfig",
    query: {}
  },
  {
    collectionName: "chat",
    query: { "_id": "682cc6d8bf339bb8e9ea4258" }
  }
]);
```

### Advanced Query with Filters

```javascript
const result = await queryRecords([
  {
    collectionName: "research_papers",
    query: {
      $text: { $search: "AI research" },
      year: { $gte: 2020, $lte: 2024 },
      peer_reviewed: true,
      language: "en",
      subject_areas: { $all: ["Computer Science", "AI"] }
    }
  }
]);
```

### Complex Object Query

```javascript
const result = await queryRecords([
  {
    collectionName: "articles",
    query: {
      title: { $regex: "neural networks", $options: "i" },
      status: "published",
      tags: { $all: ["deep-learning", "AI"] },
      rating: { $gte: 4.0 }
    }
  }
]);
```

## Response Format

The polyfill returns a Promise that resolves to an object with the following structure:

### Success Response
```javascript
{
  // Response data from the backend service
  data: [...],
  total: 1234,
  limit: 50,
  offset: 0,
  // ... other fields from the service response
}
```

### Error Response
```javascript
{
  error: "Error message",
  correlation_id: "uuid-string",
  query: "original query",
  collection_name: "collection_name",
  limit: 50,
  offset: 0
}
```

## Error Handling

The polyfill performs comprehensive validation and throws meaningful errors:

### Parameter Validation Errors

```javascript
// Missing arguments
TypeError: queryRecords requires 1 argument: array of document queries

// Invalid input type
TypeError: First argument must be an array of document queries

// Empty array
TypeError: Document queries array cannot be empty

// Missing collection name
TypeError: collectionName is required at index 0

// Empty collection name
TypeError: collectionName at index 0 cannot be empty

// Missing query field
TypeError: query field is required at index 0
```

### Runtime Errors

```javascript
try {
  const result = await queryRecords([
    { collectionName: "test", query: { $text: { $search: "test" } } }
  ]);
} catch (error) {
  console.error("Query failed:", error.message);
}
```

## Redis Integration

The polyfill uses Redis pub/sub for communication:

- **Request Channel**: `kriya:tool:smriti:records:query:request`
- **Response Channel**: `kriya:tool:smriti:records:query:response`

### Request Payload Format

```javascript
{
  correlation_id: "uuid-v4",
  payload: {
    documentQueries: [
      {
        collectionName: "collection_name",
        query: { $text: { $search: "search query" } }
      },
      {
        collectionName: "other_collection",
        query: { _id: "specific_id" }
      }
    ]
  },
  timestamp: 1234567890
}
```

## Performance Considerations

- **Timeout**: Requests timeout after 30 seconds
- **Concurrency**: Multiple requests are handled concurrently using correlation IDs
- **Memory**: Pending requests are stored in memory until resolved
- **Redis Connection**: Uses connection pooling for Redis operations

## Integration

### Setup

The polyfill is automatically registered when the V8 context is created:

```rust
// In Rust code
utils.setup_polyfills(scope, global);
// This includes setup_query_records(scope, global);
```

### JavaScript Availability

Once set up, the `queryRecords` function is available globally:

```javascript
// Direct usage in JavaScript
const results = await queryRecords([
  { collectionName: "docs", query: { $text: { $search: "search" } } }
]);
```

## Testing

The polyfill includes comprehensive test coverage:

- Basic functionality tests
- Parameter validation tests
- Numeric validation tests
- Type validation tests
- Edge case handling
- Redis integration tests
- Complex filter tests
- Comprehensive scenario tests

Run tests with:
```bash
cargo test query_records -p kriya -- --nocapture
```

## Architecture

### Components

1. **Global State Management**: Thread-safe storage for pending requests
2. **Redis Listener**: Background thread listening for responses
3. **V8 Function**: JavaScript function implementation
4. **Promise Handling**: Async/await support with proper error handling
5. **Validation Layer**: Comprehensive input validation

### Threading Model

- Main thread: Handles JavaScript execution and validation
- Background thread: Redis pub/sub operations and response handling
- Tokio runtime: Async Redis operations

### Error Recovery

- Automatic cleanup of timed-out requests
- Connection retry logic for Redis failures
- Graceful degradation with meaningful error messages

## Best Practices

### Query Design
- Use specific collection names
- Implement pagination for large result sets
- Use appropriate limits to avoid memory issues
- Structure object queries efficiently

### Error Handling
- Always wrap calls in try-catch blocks
- Check for error fields in responses
- Implement retry logic for network failures

### Performance
- Use filters to reduce result sets
- Implement client-side caching when appropriate
- Monitor timeout behavior and adjust as needed

## Comparison with vector_query

| Feature | query_records | vector_query |
|---------|---------------|--------------|
| Query Type | MongoDB queries | Vector + Text |
| Primary Use | Document search | Semantic search |
| Redis Channel | `records:query` | `vector:query` |
| Required Params | documentQueries array | queryVector, collectionName |
| Multiple Collections | Supported | Single collection |
| Pagination | Not supported | topK |
| Sorting | Not supported | Relevance-based |
| Filters | MongoDB query operators | Basic filtering |

## Migration Guide

If migrating from other query systems:

1. Wrap queries in `documentQueries` array format
2. Move `collectionName` into each query object
3. Convert filters to MongoDB query operators within `query` field
4. Update error handling to use Promise-based approach
5. Test with comprehensive validation scenarios

## Troubleshooting

### Common Issues

1. **Timeout errors**: Check Redis connectivity and service availability
2. **Validation errors**: Review parameter types and ranges
3. **Empty results**: Verify collection name and query syntax
4. **Connection failures**: Check Redis configuration and network connectivity

### Debug Logging

Enable debug logging to trace request/response flow:
```rust
RUST_LOG=debug cargo run
```

This will show:
- Request publishing to Redis
- Response reception
- Correlation ID matching
- Error conditions