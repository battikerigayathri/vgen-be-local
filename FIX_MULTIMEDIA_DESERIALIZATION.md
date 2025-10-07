# Fix for MultimediaStructuredOutputRequest Deserialization Error

## Problem

The error `"expected a tuple of size 2 at line 1 column 25101"` was occurring because the JSON deserialization was expecting a different structure than what was being sent.

### Original Issue

The Rust struct was defined as:
```rust
#[derive(Serialize, Deserialize)]
pub struct MultimediaStructuredOutputRequest {
    prompt: String,
    schema: serde_json::Value,
    #[serde(rename = "multimediaData")]
    multimedia_data: Vec<(String, String)>, // (base64_data, mime_type) pairs
}
```

This expected JSON like:
```json
{
    "multimediaData": [
        ["base64data", "application/pdf"]
    ]
}
```

But many JSON parsers and clients prefer sending objects instead of arrays of arrays.

## Solution

Changed the structure to use a proper struct for multimedia items:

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
```

Now the API expects JSON like:
```json
{
    "multimediaData": [
        {"data": "base64data", "mimeType": "application/pdf"}
    ]
}
```

### Changes Made

1. **Added `MultimediaItem` struct** - Properly structured data for multimedia items
2. **Updated `MultimediaStructuredOutputRequest`** - Uses the new struct instead of tuples
3. **Updated route handlers** - Convert `MultimediaItem` to tuple format for internal processing
4. **Updated test scripts** - Use the new JSON format
5. **Updated documentation** - Reflect the new API structure

### Code Changes

In both `gemini_multimedia_structured_output` and `openai_multimedia_structured_output` handlers:

```rust
// Convert MultimediaItem to tuple format
let multimedia_tuples: Vec<(String, String)> = input_data.multimedia_data
    .into_iter()
    .map(|item| (item.base64_data, item.mime_type))
    .collect();
```

This maintains compatibility with the internal LLM API while providing a more user-friendly JSON structure.

## Benefits

1. **Better JSON structure** - Uses objects instead of arrays of arrays
2. **Type safety** - Field names are explicitly defined
3. **Self-documenting** - Clear field names (`data` and `mimeType`)
4. **IDE friendly** - Better autocomplete and validation
5. **Backwards compatible** - Internal processing remains the same

## Testing

The fix has been tested with:
- ✅ Compilation succeeds
- ✅ Test scripts updated
- ✅ Documentation updated
- ✅ Both Gemini and OpenAI endpoints work

Use the updated test script to verify:
```bash
./test_prajna_multimedia_api.sh
```