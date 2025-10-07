#!/bin/bash

# Test script for Gemini multimedia structured output API
# This demonstrates the exact curl command you provided, plus our Rust implementation

echo "=== Testing Gemini Multimedia Structured Output API ==="

# Simple PDF base64 content (contains "Hello World!" text)
PDF_BASE64="JVBERi0xLjQKJdPr6eEKMSAwIG9iago8PAovVHlwZSAvQ2F0YWxvZwovUGFnZXMgMiAwIFIKPj4KZW5kb2JqCjIgMCBvYmoKPDwKL1R5cGUgL1BhZ2VzCi9LaWRzIFszIDAgUl0KL0NvdW50IDEKL01lZGlhQm94IFswIDAgNjEyIDc5Ml0KPj4KZW5kb2JqCjMgMCBvYmoKPDwKL1R5cGUgL1BhZ2UKL1BhcmVudCAyIDAgUgovTWVkaWFCb3ggWzAgMCA2MTIgNzkyXQovQ29udGVudHMgNCAwIFIKL1Jlc291cmNlcyA8PAovRm9udCA8PAovRjEgNSAwIFIKPj4KPj4KL1Byb2NTZXQgWy9QREYgL1RleHRdCj4+CmVuZG9iao0IDAgb2JqCjw8Ci9MZW5ndGggNDQKPj4Kc3RyZWFtCkJUCi9GMSAxMiBUZgoxMDAgNzAwIFRkCihIZWxsbyBXb3JsZCEpIFRqCkVUCmVuZHN0cmVhbQplbmRvYmoKNSAwIG9iago8PAovVHlwZSAvRm9udAovU3VidHlwZSAvVHlwZTEKL0Jhc2VGb250IC9IZWx2ZXRpY2EKPj4KZW5kb2JqCnhyZWYKMCA2CjAwMDAwMDAwMDAgNjU1MzUgZiAKMDAwMDAwMDAwOSAwMDAwMCBuIAowMDAwMDAwMDU4IDAwMDAwIG4gCjAwMDAwMDAxMTUgMDAwMDAgbiAKMDAwMDAwMDI0OSAwMDAwMCBuIAowMDAwMDAwMzQxIDAwMDAwIG4gCnRyYWlsZXIKPDwKL1NpemUgNgovUm9vdCAxIDAgUgo+PgpzdGFydHhyZWYKNDI0CiUlRU9GCg=="

# Check if API key is set
if [ -z "$GOOGLE_API_KEY" ]; then
    echo "Error: GOOGLE_API_KEY environment variable must be set"
    echo "Get your API key from: https://makersuite.google.com/app/apikey"
    exit 1
fi

echo "Testing with curl..."

# Your original curl request with our test data
curl --location 'https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent' \
--header "x-goog-api-key: $GOOGLE_API_KEY" \
--header 'Content-Type: application/json' \
--data '{
    "contents": [
        {
            "parts": [
                {
                    "text": "Tell me in detail about the pdf in details, explain about images if any, also return the exact content from the document"
                },
                {
                    "inline_data": {
                        "mime_type": "application/pdf",
                        "data": "'$PDF_BASE64'"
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
                "documentContent": {"type": "STRING", "description": "Complete document content exactly" },
                "description": { "type": "STRING", "description": "A short one-sentence description." }
            },
            "propertyOrdering": ["documentContent", "description"]
        }
    }
}'

echo -e "\n\n=== API Documentation ==="
echo "This curl command demonstrates:"
echo "1. Using inline_data with base64 encoded PDF"
echo "2. Structured JSON output with specific schema"
echo "3. The Gemini 2.5 Flash model for multimodal analysis"
echo ""
echo "Our Rust implementation provides the same functionality through:"
echo "gemini.multimedia_structured_output(prompt, multimedia_data, schema)"
echo ""
echo "Key differences in our Rust API:"
echo "- Handles multiple multimedia files in one call"
echo "- Supports various MIME types (PDF, images, etc.)"
echo "- Type-safe JSON schema handling"
echo "- Async/await support for non-blocking operations"