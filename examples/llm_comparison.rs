use prajna::llm::{Llm, OpenAI, Gemini};
use std::env;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize both providers
    let openai = OpenAI::new();
    let gemini = Gemini::new();
    
    let question = "What are the benefits of renewable energy?";
    let context = "You are an expert environmental consultant. Provide concise, factual information.";
    
    println!("=== Comparing OpenAI and Gemini Responses ===\n");
    
    // Test with OpenAI
    if env::var("OPENAI_API_KEY").is_ok() {
        println!("🤖 OpenAI Response:");
        match openai.answer_question(question, context, None).await {
            Ok(response) => println!("{}\n", response),
            Err(e) => println!("Error: {}\n", e),
        }
    } else {
        println!("🤖 OpenAI: API key not set\n");
    }
    
    // Test with Gemini
    if env::var("GOOGLE_API_KEY").is_ok() {
        println!("🧠 Gemini Response:");
        match gemini.answer_question(question, context, None).await {
            Ok(response) => println!("{}\n", response),
            Err(e) => println!("Error: {}\n", e),
        }
    } else {
        println!("🧠 Gemini: API key not set\n");
    }
    
    // Test embeddings if both APIs are available
    let test_text = "Renewable energy is sustainable and environmentally friendly.";
    
    if env::var("OPENAI_API_KEY").is_ok() {
        println!("🔢 OpenAI Embeddings:");
        match openai.get_embedding(test_text, "text-embedding-3-small", 1536).await {
            Ok(embeddings) => println!("Generated {} dimensional embedding\n", embeddings.len()),
            Err(e) => println!("Error: {}\n", e),
        }
    }
    
    if env::var("GOOGLE_API_KEY").is_ok() {
        println!("🔢 Gemini Embeddings:");
        match gemini.get_embedding(test_text, "text-embedding-004", 768).await {
            Ok(embeddings) => println!("Generated {} dimensional embedding\n", embeddings.len()),
            Err(e) => println!("Error: {}\n", e),
        }
    }
    
    // Test structured output
    let schema = serde_json::json!({
        "type": "object",
        "properties": {
            "benefits": {
                "type": "array",
                "items": {"type": "string"}
            },
            "summary": {"type": "string"}
        },
        "required": ["benefits", "summary"]
    });
    
    println!("🏗️ Structured Output Comparison:");
    
    if env::var("OPENAI_API_KEY").is_ok() {
        println!("OpenAI Structured Output:");
        match openai.structured_output(
            "renewable-benefits".to_string(),
            "List 3 key benefits of renewable energy",
            "[]",
            "You are an environmental expert.",
            schema.clone()
        ).await {
            Ok(result) => println!("{}\n", serde_json::to_string_pretty(&result)?),
            Err(e) => println!("Error: {}\n", e),
        }
    }
    
    if env::var("GOOGLE_API_KEY").is_ok() {
        println!("Gemini Structured Output:");
        match gemini.structured_output(
            "renewable-benefits".to_string(),
            "List 3 key benefits of renewable energy",
            "[]",
            "You are an environmental expert.",
            schema
        ).await {
            Ok(result) => println!("{}\n", serde_json::to_string_pretty(&result)?),
            Err(e) => println!("Error: {}\n", e),
        }
    }
    
    Ok(())
}
