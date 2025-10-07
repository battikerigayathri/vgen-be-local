# Multimedia Structured Output API

This document describes the new `multimedia_structured_output` method that allows you to analyze multimedia content (PDFs, images, videos, etc.) with AI models and receive structured JSON responses.

## Overview

The `multimedia_structured_output` method extends the existing LLM capabilities to handle multimedia content while ensuring the response follows a specific JSON schema. This is particularly useful for:

- PDF document analysis and content extraction
- Image recognition and description
- Structured data extraction from visual content
- Multimodal AI applications requiring consistent output formats

## API Signature

```rust
async fn multimedia_structured_output(
    &self,
    prompt: &str,
    multimedia_data: Vec<(String, String)>, // (base64_data, mime_type) pairs
    schema: serde_json::Value,
) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>>
```

### Parameters

- **`prompt`**: Text instruction describing what you want the AI to do with the multimedia content
- **`multimedia_data`**: Vector of tuples containing:
  - `base64_data`: Base64 encoded multimedia content
  - `mime_type`: MIME type of the content (e.g., "application/pdf", "image/png")
- **`schema`**: JSON schema defining the expected structure of the response

### Returns

- **Success**: `serde_json::Value` containing the structured response matching your schema
- **Error**: Detailed error message if the request fails

## Supported Models

### Gemini (Full Support)
- ✅ PDF documents (`application/pdf`)
- ✅ Images (`image/png`, `image/jpeg`, `image/gif`, `image/webp`)
- ✅ Audio files (via separate voice_to_text method)
- ✅ Native structured output with schema validation
- ✅ Multiple multimedia files in single request

### OpenAI (Limited Support)
- ❌ PDF documents (not yet implemented)
- ⚠️ Images (requires vision API - planned)
- ✅ Text-only structured output as fallback
- ⚠️ Returns informative error for multimedia content

## Usage Examples

### Example 1: PDF Document Analysis

```rust
use serde_json::json;

// Create Gemini instance
let gemini = Gemini::new();

// Base64 encoded PDF content
let pdf_base64 = "JVBERi0xLjQ..."; // Your PDF data here

// Define multimedia data
let multimedia_data = vec![(pdf_base64.to_string(), "application/pdf".to_string())];

// Define your prompt
let prompt = "Analyze this PDF document. Extract all text content and describe any visual elements.";

// Define the expected JSON schema
let schema = json!({
    "type": "object",
    "properties": {
        "documentContent": {
            "type": "string",
            "description": "Complete document content exactly as it appears"
        },
        "description": {
            "type": "string", 
            "description": "Brief description of the document"
        },
        "hasImages": {
            "type": "boolean",
            "description": "Whether the document contains images"  
        },
        "pageCount": {
            "type": "integer",
            "description": "Number of pages in the document"
        }
    },
    "required": ["documentContent", "description"]
});

// Make the API call
let result = gemini.multimedia_structured_output(prompt, multimedia_data, schema).await?;

// Access the structured response
println!("Document content: {}", result["documentContent"].as_str().unwrap());
println!("Description: {}", result["description"].as_str().unwrap());
```

### Example 2: Image Analysis

```rust
// Base64 encoded image
let image_base64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAAB...";

let multimedia_data = vec![(image_base64.to_string(), "image/png".to_string())];

let prompt = "Describe this image in detail. Identify any text, objects, or notable features.";

let schema = json!({
    "type": "object",
    "properties": {
        "description": {
            "type": "string",
            "description": "Detailed description of the image"
        },
        "colors": {
            "type": "array",
            "items": { "type": "string" },
            "description": "Primary colors in the image"
        },
        "textContent": {
            "type": "string",
            "description": "Any text found in the image"
        },
        "objects": {
            "type": "array", 
            "items": { "type": "string" },
            "description": "Objects identified in the image"
        }
    },
    "required": ["description"]
});

let result = gemini.multimedia_structured_output(prompt, multimedia_data, schema).await?;
```

### Example 3: Multiple Files

```rust
// Analyze multiple files at once
let multimedia_data = vec![
    (pdf_base64.to_string(), "application/pdf".to_string()),
    (image_base64.to_string(), "image/jpeg".to_string()),
];

let prompt = "Analyze these documents. Compare and contrast their content.";

let schema = json!({
    "type": "object",
    "properties": {
        "summary": { "type": "string" },
        "documents": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "type": { "type": "string" },
                    "content": { "type": "string" },
                    "keyPoints": {
                        "type": "array",
                        "items": { "type": "string" }
                    }
                }
            }
        }
    }
});

let result = gemini.multimedia_structured_output(prompt, multimedia_data, schema).await?;
```

## Schema Guidelines

### Basic Schema Structure

Your schema should follow JSON Schema specifications:

```rust
let schema = json!({
    "type": "object",
    "properties": {
        "field_name": {
            "type": "string|number|boolean|array|object",
            "description": "Clear description of what this field contains"
        }
    },
    "required": ["field1", "field2"]  // Optional: specify required fields
});
```

### Supported Types

- **`string`**: Text content
- **`number`**: Numeric values
- **`integer`**: Whole numbers
- **`boolean`**: true/false values
- **`array`**: Lists of items
- **`object`**: Nested JSON objects

### Best Practices

1. **Clear Descriptions**: Always include meaningful descriptions for each field
2. **Required Fields**: Specify which fields are mandatory
3. **Appropriate Types**: Use the most specific type possible
4. **Reasonable Complexity**: Avoid overly nested or complex schemas

## Error Handling

The method returns detailed error messages for common issues:

```rust
match gemini.multimedia_structured_output(prompt, multimedia_data, schema).await {
    Ok(result) => {
        // Process successful result
        println!("Analysis complete: {:#?}", result);
    }
    Err(e) => {
        eprintln!("Error analyzing multimedia content: {}", e);
        
        // Common error types:
        // - Invalid base64 data
        // - Unsupported MIME type  
        // - Schema validation failures
        // - API rate limits or authentication issues
    }
}
```

## cURL Equivalent

The Rust method corresponds to this cURL request:

```bash
curl --location 'https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent' \
--header "x-goog-api-key: $GOOGLE_API_KEY" \
--header 'Content-Type: application/json' \
--data '{
    "contents": [
        {
            "parts": [
                {
                    "text": "Your prompt here"
                },
                {
                    "inline_data": {
                        "mime_type": "application/pdf",
                        "data": "base64_encoded_data"
                    }
                }
            ]
        }
    ],
    "generationConfig": {
        "responseMimeType": "application/json",
        "responseSchema": {
            "type": "OBJECT",
            "properties": {
                "documentContent": {"type": "STRING", "description": "Complete document content exactly"},
                "description": {"type": "STRING", "description": "A short one-sentence description."}
            }
        }
    }
}'
```

## Limitations

### File Size Limits
- **Gemini**: Up to 20MB for inline data
- Larger files require the upload API (implemented in `upload_file` method)

### Rate Limits
- Follow standard Gemini API rate limits
- Consider implementing exponential backoff for production use

### MIME Type Support
- **PDF**: Full text and image extraction
- **Images**: PNG, JPEG, GIF, WebP, and more
- **Audio**: Use the separate `voice_to_text` method
- **Video**: Planned for future versions

## Migration from Text-Only APIs

If you're currently using text-only structured output:

```rust
// Old: Text-only
let result = llm.structured_output(name, query, agents, context, schema).await?;

// New: Multimedia support
let multimedia_data = vec![(base64_data, mime_type)];
let result = llm.multimedia_structured_output(prompt, multimedia_data, schema).await?;
```

## Performance Tips

1. **Batch Processing**: Include multiple files in one request when possible
2. **Optimize Images**: Compress images while maintaining quality
3. **Schema Simplicity**: Use simpler schemas for faster processing
4. **Caching**: Cache results for repeated analysis of the same content

## Troubleshooting

### Common Issues

1. **Invalid Base64**: Ensure your base64 data is properly encoded
2. **Wrong MIME Type**: Verify the MIME type matches your content
3. **Schema Mismatch**: The AI's response must match your schema exactly
4. **API Key**: Ensure `GOOGLE_API_KEY` environment variable is set

### Debug Steps

1. Test with simple content first (single page PDF, small image)
2. Validate your base64 encoding
3. Try a minimal schema to isolate issues
4. Check API logs for detailed error messages

## Future Enhancements

- **Video Analysis**: Support for video content analysis
- **Audio Processing**: Enhanced audio-to-text with structured output
- **Batch Upload**: Efficient handling of large file collections
- **OpenAI Vision**: Full vision API integration for OpenAI
- **Custom Models**: Support for fine-tuned models

## Support

For issues or questions:
1. Check the error message for specific guidance
2. Verify your API key and permissions
3. Test with smaller/simpler content first
4. Review the example code in this documentation