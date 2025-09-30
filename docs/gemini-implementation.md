# Gemini Implementation for LLM Trait

This document describes the Gemini implementation that follows the same `Llm` trait as OpenAI.

## Overview

The `Gemini` struct implements the `Llm` trait using Google's Gemini API via direct HTTP calls. This provides the same interface as the OpenAI implementation, allowing for easy switching between LLM providers.

## Features Implemented

### 1. `answer_question`
- Supports conversation history
- Uses Gemini 1.5 Flash model
- Handles context and question processing

### 2. `get_embedding`
- Supports text-embedding-004 and embedding-001 models
- Returns embedding vectors as Vec<f32>
- Configurable dimensions (though Gemini may not support all dimension sizes)

### 3. `structured_output`
- Uses prompt-based approach for JSON generation
- Includes schema validation and parsing
- Handles JSON extraction from response

### 4. `orchestrator`
- Implements the same orchestration logic as OpenAI
- Analyzes conversation history for previous tool results
- Determines user intent for reusing vs. executing new tools

### 5. `voice_to_text`
- Supports multimodal audio processing
- Handles base64 audio data
- Uses Gemini's vision/audio capabilities

## Environment Setup

Set your Google API key:
```bash
export GOOGLE_API_KEY=your_api_key_here
```

## Usage Example

```rust
use prajna::llm::{Llm, Gemini};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create Gemini client
    let gemini = Gemini::new();
    
    // Answer a question
    let response = gemini.answer_question(
        "What is the capital of France?",
        "You are a helpful assistant.",
        None
    ).await?;
    
    println!("Response: {}", response);
    
    // Get embeddings
    let embeddings = gemini.get_embedding(
        "Hello world",
        "text-embedding-004",
        768
    ).await?;
    
    println!("Embeddings: {:?}", embeddings.len());
    
    Ok(())
}
```

## API Differences from OpenAI

1. **Models**: Uses Gemini models (gemini-1.5-flash, text-embedding-004)
2. **API Format**: Uses Google's REST API format
3. **Error Handling**: Different error response formats
4. **Rate Limits**: Different rate limiting compared to OpenAI

## Implementation Details

### HTTP Client Approach
The implementation uses `reqwest` for HTTP calls instead of a dedicated SDK, providing:
- Direct control over API requests
- Better error handling
- Flexibility in request customization

### JSON Schema Handling
For structured output, the implementation:
- Uses prompt engineering to guide JSON generation
- Includes robust JSON parsing with fallback extraction
- Validates response format

### Conversation History
The implementation maintains compatibility with the existing history format:
```json
[
  {
    "userMessage": "Previous question",
    "agentResponse": "Previous response",
    "functions": [
      {
        "result": "Tool result",
        "skill_id": "tool_id"
      }
    ]
  }
]
```

## Testing

The implementation includes comprehensive tests that:
- Skip execution if API key is not available
- Test all major functionality
- Handle expected errors gracefully
- Validate response formats

Run tests with:
```bash
cargo test -p prajna gemini
```

## Error Handling

The implementation provides detailed error messages for:
- API authentication failures
- Network issues
- Invalid response formats
- JSON parsing errors
- Missing data in responses

## Limitations

1. **Embedding Models**: Limited to Gemini's available embedding models
2. **Voice Processing**: Depends on Gemini's multimodal capabilities
3. **Function Calling**: Uses prompt-based structured output instead of native function calling
4. **Rate Limits**: Subject to Google's API rate limits

## Future Improvements

1. Add native function calling when supported by Gemini API
2. Implement streaming responses
3. Add more embedding model options
4. Optimize prompt engineering for better structured outputs
5. Add caching for frequently used prompts
