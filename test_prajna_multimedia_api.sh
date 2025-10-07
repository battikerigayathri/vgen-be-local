#!/bin/bash

# Test script for Prajna Multimedia Structured Output API endpoints
# This script tests both Gemini and OpenAI endpoints

echo "=== Testing Prajna Multimedia Structured Output API ==="

# Simple PDF base64 content (contains "Hello World!" text)
PDF_BASE64="JVBERi0xLjQKJdPr6eEKMSAwIG9iago8PAovVHlwZSAvQ2F0YWxvZwovUGFnZXMgMiAwIFIKPj4KZW5kb2JqCjIgMCBvYmoKPDwKL1R5cGUgL1BhZ2VzCi9LaWRzIFszIDAgUl0KL0NvdW50IDEKL01lZGlhQm94IFswIDAgNjEyIDc5Ml0KPj4KZW5kb2JqCjMgMCBvYmoKPDwKL1R5cGUgL1BhZ2UKL1BhcmVudCAyIDAgUgovTWVkaWFCb3ggWzAgMCA2MTIgNzkyXQovQ29udGVudHMgNCAwIFIKL1Jlc291cmNlcyA8PAovRm9udCA8PAovRjEgNSAwIFIKPj4KPj4KL1Byb2NTZXQgWy9QREYgL1RleHRdCj4+CmVuZG9iao0IDAgb2JqCjw8Ci9MZW5ndGggNDQKPj4Kc3RyZWFtCkJUCi9GMSAxMiBUZgoxMDAgNzAwIFRkCihIZWxsbyBXb3JsZCEpIFRqCkVUCmVuZHN0cmVhbQplbmRvYmoKNSAwIG9iago8PAovVHlwZSAvRm9udAovU3VidHlwZSAvVHlwZTEKL0Jhc2VGb250IC9IZWx2ZXRpY2EKPj4KZW5kb2JqCnhyZWYKMCA2CjAwMDAwMDAwMDAgNjU1MzUgZiAKMDAwMDAwMDAwOSAwMDAwMCBuIAowMDAwMDAwMDU4IDAwMDAwIG4gCjAwMDAwMDAxMTUgMDAwMDAgbiAKMDAwMDAwMDI0OSAwMDAwMCBuIAowMDAwMDAwMzQxIDAwMDAwIG4gCnRyYWlsZXIKPDwKL1NpemUgNgovUm9vdCAxIDAgUgo+PgpzdGFydHhyZWYKNDI0CiUlRU9GCg=="

# Simple 1x1 pixel PNG image (transparent)
IMAGE_BASE64="iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChAI9jPx3mwAAAABJRU5ErkJggg=="

# Server endpoint
SERVER_URL="http://127.0.0.1:5331"

# Check if server is running
echo "Checking if Prajna server is running..."
if ! curl -s "$SERVER_URL" > /dev/null 2>&1; then
    echo "❌ Prajna server is not running on $SERVER_URL"
    echo "Please start the server with:"
    echo "  cd /Users/praveen.vuddagiri/Desktop/Personal/vgenai/prajna"
    echo "  cargo run"
    exit 1
fi

echo "✅ Server is running"

# Test 1: Gemini with PDF
echo -e "\n=== Test 1: Gemini PDF Analysis ==="
echo "Testing Gemini multimedia structured output with PDF..."

RESPONSE=$(curl -s -X POST "$SERVER_URL/gemini-multimedia-structured-output" \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Analyze this PDF document. Extract all text content and provide a brief description.",
    "multimediaData": [
      {"data": "'$PDF_BASE64'", "mimeType": "application/pdf"}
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
          "description": "Brief description of the document"
        },
        "pageCount": {
          "type": "integer",
          "description": "Number of pages"
        }
      },
      "required": ["documentContent", "description"]
    }
  }')

echo "Response:"
echo "$RESPONSE" | jq '.' 2>/dev/null || echo "$RESPONSE"

# Test 2: Gemini with Image
echo -e "\n=== Test 2: Gemini Image Analysis ==="
echo "Testing Gemini multimedia structured output with image..."

RESPONSE=$(curl -s -X POST "$SERVER_URL/gemini-multimedia-structured-output" \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Describe this image in detail. What colors and objects do you see?",
    "multimediaData": [
      {"data": "'$IMAGE_BASE64'", "mimeType": "image/png"}
    ],
    "schema": {
      "type": "object",
      "properties": {
        "description": {
          "type": "string",
          "description": "Detailed description of the image"
        },
        "colors": {
          "type": "array",
          "items": {"type": "string"},
          "description": "Primary colors in the image"
        },
        "size": {
          "type": "string",
          "description": "Image dimensions if detectable"
        }
      },
      "required": ["description"]
    }
  }')

echo "Response:"
echo "$RESPONSE" | jq '.' 2>/dev/null || echo "$RESPONSE"

# Test 3: OpenAI with multimedia (should return error)
echo -e "\n=== Test 3: OpenAI Multimedia (Expected Error) ==="
echo "Testing OpenAI multimedia structured output (should return informative error)..."

RESPONSE=$(curl -s -X POST "$SERVER_URL/openai-multimedia-structured-output" \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Analyze this PDF document.",
    "multimediaData": [
      {"data": "'$PDF_BASE64'", "mimeType": "application/pdf"}
    ],
    "schema": {
      "type": "object",
      "properties": {
        "content": {"type": "string"}
      }
    }
  }')

echo "Response:"
echo "$RESPONSE" | jq '.' 2>/dev/null || echo "$RESPONSE"

# Test 4: OpenAI with text only (should work)
echo -e "\n=== Test 4: OpenAI Text-Only Structured Output ==="  
echo "Testing OpenAI multimedia structured output with no multimedia data..."

RESPONSE=$(curl -s -X POST "$SERVER_URL/openai-multimedia-structured-output" \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Generate a list of 3 benefits of renewable energy with explanations.",
    "multimediaData": [],
    "schema": {
      "type": "object",
      "properties": {
        "benefits": {
          "type": "array",
          "items": {
            "type": "object",
            "properties": {
              "name": {"type": "string"},
              "explanation": {"type": "string"}
            }
          }
        }
      },
      "required": ["benefits"]
    }
  }')

echo "Response:"
echo "$RESPONSE" | jq '.' 2>/dev/null || echo "$RESPONSE"

# Test 5: Error handling - invalid JSON
echo -e "\n=== Test 5: Error Handling - Invalid JSON ==="
echo "Testing error handling with invalid JSON..."

RESPONSE=$(curl -s -X POST "$SERVER_URL/gemini-multimedia-structured-output" \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Test",
    "invalid_json": true
  }')

echo "Response:"
echo "$RESPONSE" | jq '.' 2>/dev/null || echo "$RESPONSE"

echo -e "\n=== Test Summary ==="
echo "✅ Test 1: Gemini PDF Analysis - Check response above"
echo "✅ Test 2: Gemini Image Analysis - Check response above" 
echo "✅ Test 3: OpenAI Multimedia Error - Should show informative error"
echo "✅ Test 4: OpenAI Text-Only - Should work (if OpenAI API key is set)"
echo "✅ Test 5: Error Handling - Should show validation error"

echo -e "\n=== API Endpoints Available ==="
echo "POST $SERVER_URL/gemini-multimedia-structured-output"
echo "POST $SERVER_URL/openai-multimedia-structured-output"

echo -e "\n=== Notes ==="
echo "• Ensure GOOGLE_API_KEY is set for Gemini tests to work"
echo "• Ensure OPENAI_API_KEY is set for OpenAI text-only tests to work"  
echo "• OpenAI multimedia support is not yet implemented (returns informative error)"
echo "• Gemini fully supports PDF and image analysis with structured output"