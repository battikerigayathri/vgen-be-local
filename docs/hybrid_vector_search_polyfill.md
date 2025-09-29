# Hybrid Vector Search Polyfill

## Overview

The `hybridVectorSearch` polyfill provides JavaScript-accessible hybrid vector search functionality that combines vector similarity search with metadata filtering. This polyfill enables V8 JavaScript contexts to perform sophisticated search operations that blend semantic similarity with metadata-based filtering.

## Function Signature

```javascript
hybridVectorSearch(options) -> Promise<SearchResult>
```

## Parameters

The function takes a single `options` object with the following required parameters:

### Required Parameters

| Parameter | Type | Description |
|-----------|------|-------------|
| `collectionName` | `string` | Name of the collection to search in. Cannot be empty. |
| `queryVector` | `float[]` | Array of floating-point numbers representing the query vector. Cannot be empty. |
| `vectorWeight` | `float` | Weight assigned to the vector similarity component of the search. |
| `metadataQuery` | `object \| null` | JSON object representing the metadata query. Can be `null` for no metadata filtering. |
| `metadataWeight` | `float` | Weight assigned to the metadata filtering component of the search. |
| `topK` | `number` | Maximum number of results to return. Must be an integer between 1 and 1000. |

## Usage Examples

### Basic Hybrid Search

```javascript
const result = await hybridVectorSearch({
    collectionName: "research_papers",
    queryVector: [0.1, 0.2, 0.3, 0.4, 0.5],
    vectorWeight: 0.8,
    metadataQuery: {
        "category": "technical",
        "author": "john_doe"
    },
    metadataWeight: 0.3,
    topK: 5
});
```

### Search with No Metadata Filtering

```javascript
const result = await hybridVectorSearch({
    collectionName: "vectors",
    queryVector: [0.5, 0.5, 0.5],
    vectorWeight: 1.0,
    metadataQuery: null,
    metadataWeight: 0.0,
    topK: 10
});
```

### Complex Metadata Query

```javascript
const result = await hybridVectorSearch({
    collectionName: "research_papers",
    queryVector: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8],
    vectorWeight: 0.6,
    metadataQuery: {
        "year": { "$gte": 2020, "$lte": 2024 },
        "citations": { "$gt": 100 },
        "keywords": { "$in": ["machine learning", "AI"] },
        "status": "published"
    },
    metadataWeight: 0.4,
    topK: 20
});
```

## Implementation Details

### Redis Communication

The polyfill communicates with the Smriti service via Redis pub/sub:
- **Request Channel**: `kriya:tool:smriti:hybrid:search:request`
- **Response Channel**: `kriya:tool:smriti:hybrid:search:response`

### Request Payload Structure

```json
{
    "correlation_id": "uuid-v4-string",
    "payload": {
        "collectionName": "string",
        "queryVector": [0.1, 0.2, 0.3],
        "vectorWeight": 0.8,
        "metadataQuery": { /* metadata query object */ },
        "metadataWeight": 0.3,
        "topK": 10
    },
    "timestamp": 1693689600
}
```

### Error Handling

The polyfill performs comprehensive parameter validation:

- **Missing Parameters**: Throws `TypeError` for any missing required parameter
- **Invalid Types**: Validates data types for all parameters
- **Empty Vectors**: Rejects empty `queryVector` arrays
- **Invalid Vector Elements**: Ensures all vector elements are numbers
- **TopK Bounds**: Validates `topK` is between 1 and 1000
- **Collection Name**: Ensures `collectionName` is a non-empty string

### Timeout and Response Handling

- **Timeout**: 30-second timeout for Redis responses
- **Response Correlation**: Uses UUID correlation IDs to match requests with responses
- **Promise Resolution**: Returns a Promise that resolves with the search results or rejects with an error

## Testing

The polyfill includes comprehensive tests covering:

1. **Basic Functionality**: Standard hybrid search operations
2. **Null Metadata**: Searches without metadata filtering
3. **Complex Metadata**: Advanced metadata query structures
4. **Parameter Validation**: Error handling for invalid inputs
5. **Vector Validation**: Proper handling of empty or invalid vectors
6. **Boundary Conditions**: Edge cases and error scenarios

## Architecture Integration

The hybrid vector search polyfill integrates with:

- **V8 Runtime**: Provides JavaScript-accessible functionality
- **Redis Pub/Sub**: Asynchronous communication with Smriti service
- **Smriti Service**: Backend vector database service
- **Correlation Management**: Thread-safe request/response correlation

## Performance Considerations

- **Async Operations**: Non-blocking Redis communication
- **Memory Management**: Efficient vector data handling
- **Connection Pooling**: Reuses Redis connections
- **Response Listener**: Single persistent listener for all responses
- **Timeout Management**: Prevents resource leaks from stalled requests
