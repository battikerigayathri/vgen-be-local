# Gemini Implementation for LLM Trait

This document describes the Gemini implementation that follows the same `Llm` trait as OpenAI, now updated to use the latest Gemini 2.5 Flash model and official API format.

## Overview

The `Gemini` struct implements the `Llm` trait using Google's Gemini API via direct HTTP calls. This provides the same interface as the OpenAI implementation, allowing for easy switching between LLM providers. The implementation has been updated to use the official Gemini API format with proper authentication headers and the latest model versions.

## Features Implemented

### 1. `answer_question`
- ✅ **Updated to Gemini 2.5 Flash model**
- ✅ **Official API authentication with `x-goog-api-key` header**
- ✅ Supports conversation history
- ✅ Handles context and question processing
- ✅ Proper error handling and response parsing

### 2. `get_embedding`
- ✅ **Uses official embedContent API**
- ✅ Supports text-embedding-004 and embedding-001 models
- ✅ Returns embedding vectors as Vec<f32>
- ✅ Proper API authentication

### 3. `structured_output`
- ✅ **Native JSON schema support with `responseMimeType: "application/json"`**
- ✅ **Automatic schema conversion from JSON Schema to Gemini format**
- ✅ **No more prompt-based JSON parsing - uses native structured output**
- ✅ Validates response format automatically
- ✅ Better reliability for structured data

### 4. `orchestrator`
- ✅ Implements the same orchestration logic as OpenAI
- ✅ Analyzes conversation history for previous tool results
- ✅ Determines user intent for reusing vs. executing new tools
- ✅ Uses native structured output for better reliability

### 5. `voice_to_text`
- ✅ **Updated to use correct `inlineData` format**
- ✅ Supports multimodal audio processing
- ✅ Handles base64 audio data
- ✅ Uses Gemini 2.5 Flash multimodal capabilities

### 6. **NEW: File Upload Support**
- ✅ **`upload_file()` - Upload large files for multimodal processing**
- ✅ **`generate_content_with_files()` - Process uploaded videos, images, documents**
- ✅ **Resumable upload API for large files (>20MB)**
- ✅ **Inline data for smaller files (<20MB)**

## Environment Setup

Set your Google API key (you can get one from Google AI Studio):
```bash
export GOOGLE_API_KEY=your_api_key_here
# or 
export GEMINI_API_KEY=your_api_key_here  # Alternative name
```

## API Updates

The implementation now uses the **official Gemini 2.5 Flash API format**:

### Authentication
- ✅ Uses `x-goog-api-key` header instead of query parameter
- ✅ Follows official Google API authentication standards

### Model Versions
- ✅ **Gemini 2.5 Flash** for text generation and multimodal processing
- ✅ **text-embedding-004** for embeddings
- ✅ Latest model endpoints without version suffixes

### Structured Output
- ✅ **Native JSON response** with `responseMimeType: "application/json"`
- ✅ **Response schema validation** with `responseSchema`
- ✅ **Automatic schema conversion** from standard JSON Schema format

### API Endpoints
```
# Text Generation
POST https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent

# Embeddings  
POST https://generativelanguage.googleapis.com/v1beta/models/text-embedding-004:embedContent

# File Upload (for large files)
POST https://generativelanguage.googleapis.com/upload/v1beta/files
```

## Usage Examples

### Basic Text Generation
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
    
    Ok(())
}
```

### Native Structured Output
```rust
use serde_json::json;

let schema = json!({
    "type": "object",
    "properties": {
        "benefits": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "name": {"type": "string"},
                    "description": {"type": "string"}
                }
            }
        }
    }
});

let result = gemini.structured_output(
    "renewable-energy".to_string(),
    "List 3 benefits of renewable energy",
    "[]",
    "You are an environmental expert.",
    schema
).await?;

println!("Structured response: {:#}", result);
```

### File Upload and Multimodal Processing
```rust
// Upload a video file
let video_data = std::fs::read("video.mp4")?;
let file_uri = gemini.upload_file(
    video_data,
    "video/mp4",
    "Sample Video"
).await?;

// Generate content from the uploaded video
let response = gemini.generate_content_with_files(
    "Summarize this video and create a quiz based on it.",
    vec![(file_uri, "video/mp4".to_string())]
).await?;

println!("Video analysis: {}", response);
```

### Embeddings
```rust
let embeddings = gemini.get_embedding(
    "Hello world",
    "text-embedding-004",
    768
).await?;

println!("Generated {} dimensional embedding", embeddings.len());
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
