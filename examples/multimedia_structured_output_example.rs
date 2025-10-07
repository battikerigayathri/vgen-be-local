use serde_json::json;
use std::env;

// This example demonstrates how to use the multimedia_structured_output method
// to analyze PDFs, images, and other multimedia content with Gemini AI.

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Set up logging
    env_logger::init();

    // Make sure you have GOOGLE_API_KEY set in your environment
    if env::var("GOOGLE_API_KEY").is_err() {
        eprintln!("Error: GOOGLE_API_KEY environment variable must be set");
        eprintln!("Get your API key from: https://makersuite.google.com/app/apikey");
        std::process::exit(1);
    }

    // Example 1: Analyze a PDF document
    println!("=== Example 1: PDF Document Analysis ===");
    
    // This is a simple PDF with "Hello World!" text
    let pdf_base64 = "JVBERi0xLjQKJdPr6eEKMSAwIG9iago8PAovVHlwZSAvQ2F0YWxvZwovUGFnZXMgMiAwIFIKPj4KZW5kb2JqCjIgMCBvYmoKPDwKL1R5cGUgL1BhZ2VzCi9LaWRzIFszIDAgUl0KL0NvdW50IDEKL01lZGlhQm94IFswIDAgNjEyIDc5Ml0KPj4KZW5kb2JqCjMgMCBvYmoKPDwKL1R5cGUgL1BhZ2UKL1BhcmVudCAyIDAgUgovTWVkaWFCb3ggWzAgMCA2MTIgNzkyXQovQ29udGVudHMgNCAwIFIKL1Jlc291cmNlcyA8PAovRm9udCA8PAovRjEgNSAwIFIKPj4KPj4KL1Byb2NTZXQgWy9QREYgL1RleHRdCj4+CmVuZG9iago0IDAgb2JqCjw8Ci9MZW5ndGggNDQKPj4Kc3RyZWFtCkJUCi9GMSAxMiBUZgoxMDAgNzAwIFRkCihIZWxsbyBXb3JsZCEpIFRqCkVUCmVuZHN0cmVhbQplbmRvYmoKNSAwIG9iago8PAovVHlwZSAvRm9udAovU3VidHlwZSAvVHlwZTEKL0Jhc2VGb250IC9IZWx2ZXRpY2EKPj4KZW5kb2JqCnhyZWYKMCA2CjAwMDAwMDAwMDAgNjU1MzUgZiAKMDAwMDAwMDAwOSAwMDAwMCBuIAowMDAwMDAwMDU4IDAwMDAwIG4gCjAwMDAwMDAxMTUgMDAwMDAgbiAKMDAwMDAwMDI0OSAwMDAwMCBuIAowMDAwMDAwMzQxIDAwMDAwIG4gCnRyYWlsZXIKPDwKL1NpemUgNgovUm9vdCAxIDAgUgo+PgpzdGFydHhyZWYKNDI0CiUlRU9GCg==";

    let multimedia_data = vec![(pdf_base64.to_string(), "application/pdf".to_string())];
    
    let prompt = "Analyze this PDF document in detail. Extract all text content and describe any visual elements.";
    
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
                "description": "A brief description of the document"
            },
            "hasImages": {
                "type": "boolean",
                "description": "Whether the document contains images"
            },
            "pageCount": {
                "type": "integer",
                "description": "Number of pages in the document"
            },
            "keyTopics": {
                "type": "array",
                "items": { "type": "string" },
                "description": "Key topics or themes found in the document"
            }
        },
        "required": ["documentContent", "description"]
    });

    // Note: This would normally use the actual Gemini struct, but for this example:
    println!("Example API call structure:");
    println!("Prompt: {}", prompt);
    println!("Multimedia data: {} items", multimedia_data.len());
    println!("Schema: {}", serde_json::to_string_pretty(&schema)?);
    
    println!("\n=== Example 2: Image Analysis ===");
    
    // Example with a simple 1x1 pixel PNG image (base64 encoded)
    let image_base64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChAI/jPx3mwAAAABJRU5ErkJggg==";
    
    let image_multimedia_data = vec![(image_base64.to_string(), "image/png".to_string())];
    
    let image_prompt = "Describe this image in detail and analyze any text or objects present.";
    
    let image_schema = json!({
        "type": "object",
        "properties": {
            "description": {
                "type": "string",
                "description": "Detailed description of the image"
            },
            "colors": {
                "type": "array",
                "items": { "type": "string" },
                "description": "Primary colors found in the image"
            },
            "textContent": {
                "type": "string",
                "description": "Any text found in the image"
            },
            "objects": {
                "type": "array",
                "items": { "type": "string" },
                "description": "Objects or elements identified in the image"
            }
        },
        "required": ["description"]
    });

    println!("Image analysis example:");
    println!("Prompt: {}", image_prompt);
    println!("Multimedia data: {} items", image_multimedia_data.len());
    println!("Schema: {}", serde_json::to_string_pretty(&image_schema)?);

    println!("\n=== Usage Instructions ===");
    println!("To use this API in your code:");
    println!("1. Import the Gemini struct from your LLM module");
    println!("2. Create an instance: let gemini = Gemini::new();");
    println!("3. Call the method:");
    println!("   let result = gemini.multimedia_structured_output(");
    println!("       prompt,");
    println!("       multimedia_data, // Vec<(String, String)> - (base64_data, mime_type)");
    println!("       schema");
    println!("   ).await?;");
    println!("4. The result will be a serde_json::Value matching your schema");

    println!("\n=== Supported MIME Types ===");
    println!("- application/pdf - PDF documents");
    println!("- image/png - PNG images");
    println!("- image/jpeg - JPEG images");
    println!("- image/gif - GIF images");
    println!("- image/webp - WebP images");
    println!("- And other image formats supported by Gemini");

    Ok(())
}