# Prajna API - Multimedia Structured Output Endpoints

This document describes the newly implemented multimedia structured output API endpoints in Prajna.

## Endpoints

### 1. Gemini Multimedia Structured Output

**POST** `/gemini-multimedia-structured-output`

Uses Google's Gemini model for multimedia analysis with structured JSON output.

#### Request Body

```json
{
    "prompt": "Tell me in detail about the pdf, explain about images if any, also return the exact content from the document",
    "multimediaData": [
        {"data": "<base64_encoded_data>", "mimeType": "application/pdf"},
        {"data": "<base64_encoded_image>", "mimeType": "image/png"}
    ],
    "schema": {
        "type": "object",
        "properties": {
            "documentContent": {
                "type": "string",
                "description": "Complete document content exactly"
            },
            "description": {
                "type": "string",
                "description": "A short one-sentence description."
            },
            "hasImages": {
                "type": "boolean",
                "description": "Whether the document contains images"
            }
        },
        "required": ["documentContent", "description"]
    }
}
```

#### Response

```json
{
    "data": {
        "documentContent": "Hello World!",
        "description": "A simple PDF document with greeting text.",
        "hasImages": false
    },
    "routing": null
}
```

#### Features

- ✅ Full PDF support with text and image extraction
- ✅ Image analysis (PNG, JPEG, GIF, WebP, etc.)
- ✅ Multiple files in single request
- ✅ Custom JSON schema validation
- ✅ Native Gemini structured output

### 2. OpenAI Multimedia Structured Output

**POST** `/openai-multimedia-structured-output`

Uses OpenAI's models for multimedia analysis with structured JSON output.

#### Request Body

Same format as Gemini endpoint.

#### Response

For multimedia content:
```json
{
    "data": {
        "error": "Multimedia structured output is not yet implemented for OpenAI. Received 1 multimedia items with types: [\"application/pdf\"]. This feature is fully supported in the Gemini implementation. For OpenAI, please use text-only structured output for now."
    },
    "routing": null
}
```

For text-only requests (empty `multimediaData`):
```json
{
    "data": {
        "result": "JSON response matching your schema"
    },
    "routing": null
}
```

## Usage Examples

### Example 1: PDF Document Analysis with Gemini

```bash
curl -X POST http://127.0.0.1:5331/gemini-multimedia-structured-output \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Analyze this PDF document and extract all content",
    "multimediaData": [
      {"data": "JVBERi0xLjQKJdPr6eEK...", "mimeType": "application/pdf"}
    ],
    "schema": {
      "type": "object",
      "properties": {
        "documentContent": {"type": "string", "description": "Complete document content"},
        "description": {"type": "string", "description": "Brief description"},
        "pageCount": {"type": "integer", "description": "Number of pages"}
      },
      "required": ["documentContent", "description"]
    }
  }'
```

### Example 2: Image Analysis with Gemini

```bash
curl -X POST http://127.0.0.1:5331/gemini-multimedia-structured-output \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Describe this image in detail",
    "multimediaData": [
      {"data": "iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB...", "mimeType": "image/png"}
    ],
    "schema": {
      "type": "object", 
      "properties": {
        "description": {"type": "string", "description": "Image description"},
        "colors": {"type": "array", "items": {"type": "string"}, "description": "Primary colors"},
        "objects": {"type": "array", "items": {"type": "string"}, "description": "Objects in image"}
      },
      "required": ["description"]
    }
  }'
```

### Example 3: Multiple Files Analysis

```bash
curl -X POST http://127.0.0.1:5331/gemini-multimedia-structured-output \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Compare and analyze these documents",
    "multimediaData": [
      {"data": "<pdf_base64>", "mimeType": "application/pdf"},
      {"data": "<image_base64>", "mimeType": "image/jpeg"}
    ],
    "schema": {
      "type": "object",
      "properties": {
        "summary": {"type": "string", "description": "Overall summary"},
        "documents": {
          "type": "array",
          "items": {
            "type": "object",
            "properties": {
              "type": {"type": "string"},
              "content": {"type": "string"},
              "analysis": {"type": "string"}
            }
          }
        }
      }
    }
  }'
```

## Error Handling

### Bad Request (400)

```json
{
    "data": {
        "error": "Failed to parse body: missing field `schema`"
    },
    "routing": null
}
```

### Internal Server Error (500)

```json
{
    "data": {
        "error": "Multimedia analysis failed: Invalid base64 data"
    },
    "routing": null
}
```

## Request Validation

### Required Fields

- `prompt`: String describing the analysis task
- `multimediaData`: Array of [base64_data, mime_type] tuples
- `schema`: JSON schema object defining expected response structure

### Supported MIME Types (Gemini)

- `application/pdf` - PDF documents
- `image/png` - PNG images
- `image/jpeg` - JPEG images
- `image/gif` - GIF images
- `image/webp` - WebP images
- Other image formats supported by Gemini

### File Size Limits

- Maximum request body: 100MB (configured in main.rs)
- Individual files: Up to 20MB for inline data
- Larger files require the upload API

## Testing

### Test Script

Use the provided test script:

```bash
cd /Users/praveen.vuddagiri/Desktop/Personal/vgenai
./test_multimedia_api.sh
```

### Manual Testing

1. Start the Prajna server:
```bash
cd prajna
cargo run
```

2. Test the endpoint:
```bash
curl -X POST http://127.0.0.1:5331/gemini-multimedia-structured-output \
  -H "Content-Type: application/json" \
  -d @test_request.json
```

## Implementation Details

### Route Handlers

- `gemini_multimedia_structured_output`: Full implementation using Gemini API
- `openai_multimedia_structured_output`: Limited implementation with informative errors

### AppState Structure

```rust
struct AppState {
    llm: Arc<dyn Llm + Send + Sync>,     // OpenAI implementation
    gemini: Arc<dyn Llm + Send + Sync>,  // Gemini implementation
    redis: Pool,
    guard_rails_server: String,
}
```

### Request/Response Types

```rust
#[derive(Serialize, Deserialize)]
pub struct MultimediaItem {
    #[serde(rename = "data")]
    pub base64_data: String,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
}

#[derive(Serialize, Deserialize)]
pub struct MultimediaStructuredOutputRequest {
    prompt: String,
    schema: serde_json::Value,
    #[serde(rename = "multimediaData")]
    multimedia_data: Vec<MultimediaItem>,
}

#[derive(Serialize)]
pub struct PayloadResponse {
    pub data: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routing: Option<serde_json::Value>,
}
```

## Performance Considerations

1. **Large Files**: Files over 20MB should use the upload API (available but not exposed in routes yet)
2. **Concurrent Requests**: Server handles multiple requests concurrently
3. **Memory Usage**: Large base64 data is kept in memory during processing
4. **Rate Limits**: Subject to Gemini/OpenAI API rate limits

## Security Considerations

1. **API Keys**: Ensure GOOGLE_API_KEY and OPENAI_API_KEY are properly set
2. **Input Validation**: Base64 data is validated before sending to APIs
3. **Error Messages**: Avoid exposing sensitive information in error responses
4. **File Size Limits**: Prevent DoS attacks through large file uploads

## Future Enhancements

- [ ] File upload API integration for large files
- [ ] OpenAI Vision API integration
- [ ] Batch processing for multiple files
- [ ] Caching for repeated analysis
- [ ] Webhook support for long-running analysis
- [ ] Progress tracking for large document processing

## Troubleshooting

### Common Issues

1. **Invalid Base64**: Ensure data is properly base64 encoded
2. **Wrong MIME Type**: Verify MIME type matches actual file content
3. **Schema Errors**: Ensure JSON schema is valid and matches expected output
4. **API Key Issues**: Verify environment variables are set correctly

### Debugging

Enable detailed logging:
```bash
RUST_LOG=debug cargo run
```

Check the logs for detailed error information and request/response details.