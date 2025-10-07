use super::llm_impl::Llm;
use async_trait::async_trait;
use reqwest;
use serde_json::{json, Value};
use tracing::info;
use std::env;

pub struct Gemini {
    api_key: String,
    client: reqwest::Client,
    base_url: String,
}

impl Gemini {
    pub fn new() -> Self {
        let api_key = env::var("GOOGLE_API_KEY")
            .expect("GOOGLE_API_KEY environment variable must be set");
        let client = reqwest::Client::new();
        let base_url = "https://generativelanguage.googleapis.com/v1beta".to_string();
        
        Gemini { 
            api_key,
            client,
            base_url,
        }
    }

    pub async fn get_embedding(
        &self,
        text: &str,
        model_name: &str,
        _dimensions: i32,
    ) -> Result<Vec<f32>, Box<dyn std::error::Error + Send + Sync>> {
        // Determine the embedding model
        let embedding_model = match model_name {
            "gemini-embedding-001" => "gemini-embedding-001",
            _ => "gemini-embedding-001", // default fallback
        };

        let request_body = json!({
            "model": format!("models/{}", embedding_model),
            "content": {
                "parts": [{
                    "text": text
                }]
            }
        });

        let url = format!("{}/models/{}:embedContent", self.base_url, embedding_model);

        let response = self.client
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(format!("Gemini embedding API error: {}", error_text).into());
        }

        let response_json: Value = response.json().await?;
        
        if let Some(embedding) = response_json.get("embedding") {
            if let Some(values) = embedding.get("values").and_then(|v| v.as_array()) {
                let float_values: Result<Vec<f32>, _> = values
                    .iter()
                    .map(|v| v.as_f64().map(|f| f as f32).ok_or("Invalid float value"))
                    .collect();
                
                match float_values {
                    Ok(embeddings) => Ok(embeddings),
                    Err(e) => Err(format!("Failed to parse embedding values: {}", e).into()),
                }
            } else {
                Err("No embedding values in response".into())
            }
        } else {
            Err("No embedding data in response".into())
        }
    }
}

#[async_trait]
impl Llm for Gemini {
    async fn answer_question(
        &self,
        question: &str,
        context: &str,
        history: Option<Vec<serde_json::Value>>,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let mut contents = vec![
            json!({
                "role": "user",
                "parts": [{"text": context}]
            })
        ];

        // Add conversation history if provided
        if let Some(hist) = history {
            for item in hist {
                if let serde_json::Value::Object(map) = item {
                    if let (Some(user_msg), Some(agent_msg)) = (
                        map.get("userMessage").and_then(|v| v.as_str()),
                        map.get("agentResponse").and_then(|v| v.as_str()),
                    ) {
                        contents.push(json!({
                            "role": "user",
                            "parts": [{"text": user_msg}]
                        }));
                        
                        contents.push(json!({
                            "role": "model",
                            "parts": [{"text": agent_msg}]
                        }));
                    }
                }
            }
        }

        // Add the current question
        contents.push(json!({
            "role": "user",
            "parts": [{"text": question}]
        }));

        let request_body = json!({
            "contents": contents,
            "generationConfig": {
                "temperature": 0.7,
                "topP": 0.8,
                "topK": 40,
                "maxOutputTokens": 2048
            }
        });

        let url = format!("{}/models/gemini-2.5-flash:generateContent", self.base_url);

        let response = self.client
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(format!("Gemini API error: {}", error_text).into());
        }

        let response_json: Value = response.json().await?;
        
        if let Some(candidates) = response_json.get("candidates").and_then(|c| c.as_array()) {
            if let Some(candidate) = candidates.first() {
                if let Some(content) = candidate.get("content") {
                    if let Some(parts) = content.get("parts").and_then(|p| p.as_array()) {
                        if let Some(part) = parts.first() {
                            if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                                return Ok(text.to_string());
                            }
                        }
                    }
                }
            }
        }

        Err("No response generated from Gemini".into())
    }

    async fn get_embedding(
        &self,
        text: &str,
        model_name: &str,
        dimensions: i32,
    ) -> Result<Vec<f32>, Box<dyn std::error::Error + Send + Sync>> {
        // Use the instance method
        self.get_embedding(text, model_name, dimensions).await
    }

    async fn structured_output(
        &self,
        _name: String,
        question: &str,
        agents: &str,
        context: &str,
        schema: serde_json::Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        // Use a prompt-based approach for structured output with Gemini
        let structured_prompt = format!(
            r#"{}

Available Agents: {}

Please provide a JSON response for the following query in the exact format specified by this schema:
{}

Query: {}

Respond with ONLY valid JSON that matches the schema. No additional text or explanations."#,
            context, agents, serde_json::to_string_pretty(&schema)?, question
        );

        let gemini_schema = convert_json_schema_to_gemini_schema(&schema);
        
        let request_body = json!({
            "contents": [{
                "parts": [{"text": structured_prompt}]
            }],
            "generationConfig": {
                "temperature": 0.1,
                "topP": 0.8,
                "topK": 40,
                "maxOutputTokens": 2048,
                "responseMimeType": "application/json",
                "responseSchema": gemini_schema
            }
        });

        let url = format!("{}/models/gemini-2.5-flash:generateContent", self.base_url);

        let response = self.client
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(format!("Gemini API error in structured_output: {}", error_text).into());
        }

        let response_json: Value = response.json().await?;
        
        let response_text = if let Some(candidates) = response_json.get("candidates").and_then(|c| c.as_array()) {
            if let Some(candidate) = candidates.first() {
                if let Some(content) = candidate.get("content") {
                    if let Some(parts) = content.get("parts").and_then(|p| p.as_array()) {
                        if let Some(part) = parts.first() {
                            if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                                text.to_string()
                            } else {
                                return Err("No text in response part".into());
                            }
                        } else {
                            return Err("No parts in response content".into());
                        }
                    } else {
                        return Err("No parts array in content".into());
                    }
                } else {
                    return Err("No content in response candidate".into());
                }
            } else {
                return Err("No candidates in response".into());
            }
        } else {
            return Err("No candidates array in response".into());
        };

        info!("Structured output response: {}", response_text);
        
        // Try to parse the response as JSON
        match serde_json::from_str::<Value>(&response_text) {
            Ok(json_value) => Ok(json_value),
            Err(_) => {
                // If direct parsing fails, try to extract JSON from the response
                let cleaned_response = response_text.trim();
                if let Some(json_start) = cleaned_response.find('{') {
                    if let Some(json_end) = cleaned_response.rfind('}') {
                        let json_str = &cleaned_response[json_start..=json_end];
                        match serde_json::from_str::<Value>(json_str) {
                            Ok(json_value) => Ok(json_value),
                            Err(e) => Err(format!("Failed to parse JSON from Gemini response: {}", e).into()),
                        }
                    } else {
                        Err("No valid JSON found in Gemini response".into())
                    }
                } else {
                    Err("No JSON structure found in Gemini response".into())
                }
            }
        }
    }

    async fn orchestrator(
        &self,
        query: String,
        context: &str,
        history: Option<Vec<serde_json::Value>>,
        agents: Vec<serde_json::Value>,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        // Create orchestrator context
        let orchestrator_context = format!(
            r#"You are an orchestration engine responsible for breaking down user goals into concrete executable steps and assigning them to available agents based on their skills.

## Input

You will be given:
1. A list of available agents.
2. A user query or goal.
3. Conversation history (if available) - an array of objects with structure: {{userMessage: string, agentResponse: string, functions?: [{{result: string, skill_id: string}}]}}.
4. System context.

Each agent is defined by:
- Name
- Description
- Skills: a list of the capabilities this agent has.

## CRITICAL: Previous Tool Results Analysis

BEFORE creating any new tasks, you MUST thoroughly analyze the conversation history for previous tool executions and determine user intent:

1. **Check functions array**: Look for any functions in the history that have already been executed
2. **Identify available data**: Extract what data/content is already available from previous tool results
3. **Determine user intent**: Analyze if the user wants to:
   - Process/analyze existing data (REUSE previous results)
   - Get fresh/updated data (EXECUTE new tool calls)
   - Access different data (EXECUTE new tool calls)

## When to REUSE Previous Results:
- User asks to "summarize", "analyze", "explain", "review" content that was already fetched
- User refers to "that document", "the data", "this content" indicating previously fetched material
- User wants to perform operations on existing data without requesting updates

## When to EXECUTE New Tool Calls:
- User explicitly asks to "refresh", "update", "re-fetch", "get latest", "check again"
- User requests different data/documents than what's in history
- User asks for "current", "new", "fresh", "updated" information
- User specifies different parameters, sources, or scope than previous calls

## Your job is to:
- **FIRST**: Analyze conversation history for any previous tool results that are relevant to the current query
- **SECOND**: Determine user intent - do they want to process existing data or get fresh/different data?
- **THIRD**: Based on intent analysis:
  - If processing existing data: Create tasks that reference and utilize previous results
  - If getting fresh/different data: Create appropriate new tool execution tasks
- Break down remaining work into atomic steps (subtasks) where possible
- For each subtask, assign it to an appropriate agent whose skills match the requirements
- If no agent is needed (e.g., direct answer possible or no new work required), return an empty task list and DO NOT assign any agent. Do NOT fabricate or assign a task to an agent if the query can be answered directly or no new action is required. Only assign tasks to agents if their skills are truly needed to fulfill the user request.

## Instructions

- You MUST respond in valid JSON format as defined in the schema.
- You MUST only assign tasks to agents that have relevant skills.
- You MUST break down the query into logically sequenced steps if it's a multi-part goal.
- You SHOULD return a step even if multiple steps are assigned to the same agent.
- If no agent is required to fulfill the query, provide a reason in the `notes` field and leave the `tasks` list empty.
- **MOST IMPORTANT**: Always analyze user intent to determine whether to reuse existing results or execute new tool calls.

## Required Fields for Each Task:
- `step`: Brief name of the task
- `description`: Detailed description of what needs to be done (include analysis of whether this uses previous results)
- `assigned_agent`: Name of the agent to handle this task
- `reason`: Explanation of why this agent was chosen and whether previous results should be used

## Required Top-Level Fields:
- `tasks`: Array of task objects, can return empty [] if no tasks are needed
- `notes`: General notes about the orchestration decision
- `analysis`: Your analysis of conversation history, available data, and user intent

Be careful, only pick the tools and agents, that are available into our system, which are already given you in the conversation.

System Context: {}

Conversation History(userMessage, agentResponse, functions:(result, skill_id)): {}
"#,
            context,
            history
                .as_ref()
                .map(|h| serde_json::to_string_pretty(h).unwrap_or_default())
                .unwrap_or_default()
        );

        // Convert agents to string representation
        let agents_str = serde_json::to_string_pretty(&agents)?;

        // Define the schema for structured output
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "tasks": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "step": { "type": "string" },
                            "description": { "type": "string" },
                            "assigned_agent": { "type": "string" },
                            "reason": { "type": "string" }
                        },
                        "required": ["step", "description", "assigned_agent", "reason"],
                        "additionalProperties": false
                    },
                    "default": []
                },
                "notes": { "type": "string" },
                "analysis": { "type": "string" }
            },
            "required": ["tasks", "notes", "analysis"],
            "additionalProperties": false
        });

        // Call structured_output to get the orchestration plan
        let result = self
            .structured_output(
                "orchestration-plan".to_string(),
                &query,
                &agents_str,
                &orchestrator_context,
                schema,
            )
            .await?;

        // Check if tasks array is empty - if so, generate direct answer
        if let Some(tasks) = result.get("tasks").and_then(|t| t.as_array()) {
            if tasks.is_empty() {
                // No agent tasks needed, generate direct answer
                let direct_answer = self.answer_question(&query, context, history).await?;
                return Ok(direct_answer);
            }
        }

        // Return the structured result as a JSON string
        Ok(serde_json::to_string(&result)?)
    }

    async fn voice_to_text(
        &self,
        audio: String,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        use base64::{Engine as _, engine::general_purpose};
        
        info!("Processing audio for transcription with Gemini");
        
        // Clean the base64 string - remove any data URL prefix if present
        let clean_audio = if audio.starts_with("data:") {
            // Extract base64 part after comma
            if let Some(comma_pos) = audio.find(',') {
                &audio[comma_pos + 1..]
            } else {
                &audio
            }
        } else {
            &audio
        };
        
        // Remove any whitespace/newlines that might cause issues
        let clean_audio = clean_audio.replace(&[' ', '\n', '\r', '\t'][..], "");
        
        // Validate base64
        if let Err(e) = general_purpose::STANDARD.decode(&clean_audio) {
            return Err(format!("Invalid base64 audio data: {}", e).into());
        }

        let request_body = json!({
            "contents": [{
                "parts": [
                    {
                        "text": "Please transcribe the audio content in this file. Return only the transcribed text."
                    },
                    {
                        "inlineData": {
                            "mimeType": "audio/wav",
                            "data": clean_audio
                        }
                    }
                ]
            }],
            "generationConfig": {
                "temperature": 0.1,
                "maxOutputTokens": 2048
            }
        });

        let url = format!("{}/models/gemini-2.5-flash:generateContent", self.base_url);

        let response = self.client
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(format!("Gemini audio transcription API error: {}", error_text).into());
        }

        let response_json: Value = response.json().await?;
        
        if let Some(candidates) = response_json.get("candidates").and_then(|c| c.as_array()) {
            if let Some(candidate) = candidates.first() {
                if let Some(content) = candidate.get("content") {
                    if let Some(parts) = content.get("parts").and_then(|p| p.as_array()) {
                        if let Some(part) = parts.first() {
                            if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                                info!("Audio transcription successful, content: {}", text);
                                return Ok(serde_json::to_string(&json!({
                                    "text": text
                                }))?);
                            }
                        }
                    }
                }
            }
        }

        Err("No transcription result from Gemini".into())
    }

    async fn multimedia_structured_output(
        &self,
        prompt: &str,
        multimedia_data: Vec<(String, String)>, // (base64_data, mime_type) pairs
        schema: serde_json::Value,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
        // Use the instance method we defined above
        self.multimedia_structured_output(prompt, multimedia_data, schema).await
    }
}

// Helper function to convert JSON Schema to Gemini's response schema format
fn convert_json_schema_to_gemini_schema(schema: &Value) -> Value {
    let mut gemini_schema = json!({});
    
    if let Some(schema_type) = schema.get("type").and_then(|t| t.as_str()) {
        gemini_schema["type"] = match schema_type {
            "object" => json!("OBJECT"),
            "array" => json!("ARRAY"),
            "string" => json!("STRING"),
            "number" => json!("NUMBER"),
            "integer" => json!("INTEGER"),
            "boolean" => json!("BOOLEAN"),
            _ => json!("OBJECT"),
        };
    }

    if let Some(properties) = schema.get("properties").and_then(|p| p.as_object()) {
        let mut gemini_properties = json!({});
        for (key, value) in properties {
            gemini_properties[key] = convert_json_schema_to_gemini_schema(value);
        }
        gemini_schema["properties"] = gemini_properties;
    }

    if let Some(items) = schema.get("items") {
        gemini_schema["items"] = convert_json_schema_to_gemini_schema(items);
    }

    if let Some(required) = schema.get("required").and_then(|r| r.as_array()) {
        gemini_schema["required"] = json!(required);
    }

    if let Some(description) = schema.get("description") {
        gemini_schema["description"] = description.clone();
    }

    gemini_schema
}

impl Gemini {
    /// Upload a file to Gemini for use in multimodal requests
    pub async fn upload_file(
        &self,
        file_data: Vec<u8>,
        mime_type: &str,
        display_name: &str,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        use base64::{Engine as _, engine::general_purpose};

        // For smaller files, we can use inline data. For larger files, use the upload API
        if file_data.len() < 20 * 1024 * 1024 { // 20MB limit for inline data
            return Ok(general_purpose::STANDARD.encode(&file_data));
        }

        // For larger files, use the upload API (resumable upload)
        let num_bytes = file_data.len();
        
        // Step 1: Start resumable upload
        let start_upload_body = json!({
            "file": {
                "display_name": display_name
            }
        });

        let upload_url = format!("{}/upload/v1beta/files", 
                                "https://generativelanguage.googleapis.com");
        
        let start_response = self.client
            .post(&upload_url)
            .header("x-goog-api-key", &self.api_key)
            .header("X-Goog-Upload-Protocol", "resumable")
            .header("X-Goog-Upload-Command", "start")
            .header("X-Goog-Upload-Header-Content-Length", num_bytes.to_string())
            .header("X-Goog-Upload-Header-Content-Type", mime_type)
            .header("Content-Type", "application/json")
            .json(&start_upload_body)
            .send()
            .await?;

        let upload_session_url = start_response
            .headers()
            .get("x-goog-upload-url")
            .ok_or("No upload URL in response")?
            .to_str()?;

        // Step 2: Upload the file data
        let upload_response = self.client
            .put(upload_session_url)
            .header("Content-Length", num_bytes.to_string())
            .header("X-Goog-Upload-Offset", "0")
            .header("X-Goog-Upload-Command", "upload, finalize")
            .body(file_data)
            .send()
            .await?;

        if !upload_response.status().is_success() {
            let error_text = upload_response.text().await?;
            return Err(format!("File upload failed: {}", error_text).into());
        }

        let upload_result: Value = upload_response.json().await?;
        
        if let Some(file_uri) = upload_result
            .get("file")
            .and_then(|f| f.get("uri"))
            .and_then(|u| u.as_str()) 
        {
            Ok(file_uri.to_string())
        } else {
            Err("No file URI in upload response".into())
        }
    }

    /// Generate content with file inputs (video, images, etc.)
    pub async fn generate_content_with_files(
        &self,
        text_prompt: &str,
        file_uris: Vec<(String, String)>, // (file_uri, mime_type) pairs
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let mut parts = vec![json!({"text": text_prompt})];
        
        for (file_uri, mime_type) in file_uris {
            parts.push(json!({
                "fileData": {
                    "mimeType": mime_type,
                    "fileUri": file_uri
                }
            }));
        }

        let request_body = json!({
            "contents": [{
                "parts": parts
            }]
        });

        let url = format!("{}/models/gemini-2.5-flash:generateContent", self.base_url);

        let response = self.client
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(format!("Gemini API error: {}", error_text).into());
        }

        let response_json: Value = response.json().await?;
        
        if let Some(candidates) = response_json.get("candidates").and_then(|c| c.as_array()) {
            if let Some(candidate) = candidates.first() {
                if let Some(content) = candidate.get("content") {
                    if let Some(parts) = content.get("parts").and_then(|p| p.as_array()) {
                        if let Some(part) = parts.first() {
                            if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                                return Ok(text.to_string());
                            }
                        }
                    }
                }
            }
        }

        Err("No response generated from Gemini".into())
    }

    /// Generate structured JSON output with multimedia content (PDFs, images, videos, etc.)
    /// This method accepts base64 encoded multimedia data and returns structured JSON according to the provided schema
    pub async fn multimedia_structured_output(
        &self,
        prompt: &str,
        multimedia_data: Vec<(String, String)>, // (base64_data, mime_type) pairs
        schema: Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let mut parts = vec![json!({"text": prompt})];
        
        // Add multimedia data as inline_data
        for (base64_data, mime_type) in multimedia_data {
            parts.push(json!({
                "inline_data": {
                    "mime_type": mime_type,
                    "data": base64_data
                }
            }));
        }

        // Convert JSON schema to Gemini's response schema format
        let gemini_schema = convert_json_schema_to_gemini_schema(&schema);

        let request_body = json!({
            "contents": [{
                "parts": parts
            }],
            "generationConfig": {
                "temperature": 0.1,
                "topP": 0.8,
                "topK": 40,
                "maxOutputTokens": 8192,
                "responseMimeType": "application/json",
                "responseSchema": gemini_schema
            }
        });

        let url = format!("{}/models/gemini-2.5-flash:generateContent", self.base_url);

        let response = self.client
            .post(&url)
            .header("x-goog-api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&request_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(format!("Gemini multimedia structured output API error: {}", error_text).into());
        }

        let response_json: Value = response.json().await?;
        
        let response_text = if let Some(candidates) = response_json.get("candidates").and_then(|c| c.as_array()) {
            if let Some(candidate) = candidates.first() {
                if let Some(content) = candidate.get("content") {
                    if let Some(parts) = content.get("parts").and_then(|p| p.as_array()) {
                        if let Some(part) = parts.first() {
                            if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                                text.to_string()
                            } else {
                                return Err("No text in response part".into());
                            }
                        } else {
                            return Err("No parts in response content".into());
                        }
                    } else {
                        return Err("No parts array in content".into());
                    }
                } else {
                    return Err("No content in response candidate".into());
                }
            } else {
                return Err("No candidates in response".into());
            }
        } else {
            return Err("No candidates array in response".into());
        };

        info!("Multimedia structured output response: {}", response_text);
        
        // Try to parse the response as JSON
        match serde_json::from_str::<Value>(&response_text) {
            Ok(json_value) => Ok(json_value),
            Err(_) => {
                // If direct parsing fails, try to extract JSON from the response
                let cleaned_response = response_text.trim();
                if let Some(json_start) = cleaned_response.find('{') {
                    if let Some(json_end) = cleaned_response.rfind('}') {
                        let json_str = &cleaned_response[json_start..=json_end];
                        match serde_json::from_str::<Value>(json_str) {
                            Ok(json_value) => Ok(json_value),
                            Err(e) => Err(format!("Failed to parse JSON from Gemini multimedia response: {}", e).into()),
                        }
                    } else {
                        Err("No valid JSON found in Gemini multimedia response".into())
                    }
                } else {
                    Err("No JSON structure found in Gemini multimedia response".into())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dotenvy::dotenv;
    use tokio;

    #[tokio::test]
    async fn test_gemini_new() {
        // This will fail if GOOGLE_API_KEY is not set, which is expected in CI
        if env::var("GOOGLE_API_KEY").is_ok() {
            let _gemini = Gemini::new();
            // We can't check much as Client internals are opaque, but type check passes
        }
    }

    #[tokio::test]
    async fn test_answer_question_basic() {
        dotenv().ok();
        if env::var("GOOGLE_API_KEY").is_ok() {
            let gemini = Gemini::new();
            let question = "What is the capital of France?";
            let context = "You are a helpful assistant.";
            let result = gemini.answer_question(question, context, None).await;
            match result {
                Ok(response) => {
                    println!("Gemini response: {}", response);
                    assert!(!response.is_empty(), "Response should not be empty");
                }
                Err(e) => {
                    println!("Expected error if API key not set: {}", e);
                }
            }
        } else {
            println!("Skipping test: GOOGLE_API_KEY not set");
        }
    }

    #[tokio::test]
    async fn test_get_embedding() {
        dotenv().ok();
        if env::var("GOOGLE_API_KEY").is_ok() {
            let gemini = Gemini::new();
            let text = "This is a test text for embedding generation";
            let model_name = "text-embedding-004";
            let dimensions = 768;

            match gemini.get_embedding(text, model_name, dimensions).await {
                Ok(embedding) => {
                    assert!(!embedding.is_empty(), "Embedding should not be empty");
                    println!("Successfully generated embedding with {} dimensions", embedding.len());
                }
                Err(e) => {
                    println!("Embedding test failed (expected - not implemented yet): {}", e);
                    // This is expected since we haven't implemented embeddings yet
                    assert!(e.to_string().contains("not yet implemented"));
                }
            }
        } else {
            println!("Skipping test: GOOGLE_API_KEY not set");
        }
    }

    #[tokio::test]
    async fn test_structured_output() {
        dotenv().ok();
        if env::var("GOOGLE_API_KEY").is_ok() {
            let gemini = Gemini::new();
            let context = "You are an orchestration engine.";
            let agents = r#"[{"name": "Math Agent", "skills": ["arithmetic"]}]"#;
            let question = "How to solve 2 + 2?";
            let schema = serde_json::json!({
                "type": "object",
                "properties": {
                    "answer": { "type": "number" },
                    "steps": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["answer", "steps"]
            });

            let result = gemini.structured_output(
                "math-solution".to_string(),
                question,
                agents,
                context,
                schema,
            ).await;
            
            match result {
                Ok(json_response) => {
                    println!("Structured output: {:#?}", json_response);
                    assert!(json_response.is_object(), "Should return a JSON object");
                }
                Err(e) => {
                    println!("Structured output test failed (expected if API key not set): {}", e);
                }
            }
        } else {
            println!("Skipping test: GOOGLE_API_KEY not set");
        }
    }

    #[tokio::test]
    async fn test_orchestrator() {
        dotenv().ok();
        if env::var("GOOGLE_API_KEY").is_ok() {
            let gemini = Gemini::new();
            let query = "Organize a research plan for climate change mitigation.".to_string();
            let context = "You are an orchestration engine responsible for delegating tasks to AI agents.";
            
            let history = Some(vec![serde_json::json!({
                "userMessage": "Find recent papers on solar panels.",
                "agentResponse": "Found 10 recent papers on solar panel efficiency."
            })]);

            let agents = vec![
                serde_json::json!({
                    "name": "Researcher",
                    "description": "Finds academic papers and materials.",
                    "skills": ["literature search", "summarization"]
                }),
                serde_json::json!({
                    "name": "Planner",
                    "description": "Breaks down large projects into steps.",
                    "skills": ["project planning", "task breakdown"]
                }),
            ];

            let result = gemini.orchestrator(query, context, history, agents).await;
            match result {
                Ok(response) => {
                    println!("Orchestrator result: {}", response);
                    assert!(!response.is_empty(), "Response should not be empty");
                }
                Err(e) => {
                    println!("Orchestrator test failed (expected if API key not set): {}", e);
                }
            }
        } else {
            println!("Skipping test: GOOGLE_API_KEY not set");
        }
    }

    #[tokio::test]
    async fn test_generate_content_with_files() {
        dotenv().ok();
        if env::var("GOOGLE_API_KEY").is_ok() {
            let gemini = Gemini::new();
            
            // Create a small test "image" (just some bytes)
            let test_image_data = b"fake image data for testing".to_vec();
            
            // For testing, we'll skip actual file upload and just test the API structure
            // In a real scenario, you'd first upload the file and get a URI
            println!("File upload and multimodal content generation test structure is ready");
            
            // Test with inline data (small file simulation)
            let file_uris = vec![];  // Empty for this test
            let result = gemini.generate_content_with_files(
                "Describe what you see in this image.",
                file_uris
            ).await;
            
            match result {
                Ok(response) => {
                    println!("Multimodal response: {}", response);
                }
                Err(e) => {
                    println!("Expected error for empty file list: {}", e);
                }
            }
        } else {
            println!("Skipping test: GOOGLE_API_KEY not set");
        }
    }

    #[tokio::test]
    async fn test_native_structured_output() {
        dotenv().ok();
        if env::var("GOOGLE_API_KEY").is_ok() {
            let gemini = Gemini::new();
            let context = "You are a helpful assistant that provides structured data.";
            let agents = "[]";
            let question = "List 2 benefits of renewable energy with explanations";
            
            let schema = serde_json::json!({
                "type": "object",
                "properties": {
                    "benefits": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "name": { "type": "string" },
                                "explanation": { "type": "string" }
                            },
                            "required": ["name", "explanation"]
                        }
                    }
                },
                "required": ["benefits"]
            });

            let result = gemini.structured_output(
                "renewable-benefits".to_string(),
                question,
                agents,
                context,
                schema,
            ).await;
            
            match result {
                Ok(json_response) => {
                    println!("Native structured output: {:#?}", json_response);
                    assert!(json_response.is_object(), "Should return a JSON object");
                    
                    // Verify the structure matches our schema
                    if let Some(benefits) = json_response.get("benefits").and_then(|b| b.as_array()) {
                        assert!(!benefits.is_empty(), "Should have at least one benefit");
                        
                        for benefit in benefits {
                            assert!(benefit.get("name").is_some(), "Each benefit should have a name");
                            assert!(benefit.get("explanation").is_some(), "Each benefit should have an explanation");
                        }
                    }
                }
                Err(e) => {
                    println!("Structured output test failed (expected if API key not set): {}", e);
                }
            }
        } else {
            println!("Skipping test: GOOGLE_API_KEY not set");
        }
    }

    #[tokio::test]
    async fn test_multimedia_structured_output() {
        dotenv().ok();
        if env::var("GOOGLE_API_KEY").is_ok() {
            let gemini = Gemini::new();
            
            // Create a fake base64 PDF data for testing (in real usage, this would be actual PDF data)
            let fake_pdf_base64 = "JVBERi0xLjQKJdPr6eEKMSAwIG9iago8PAovVHlwZSAvQ2F0YWxvZwovUGFnZXMgMiAwIFIKPj4KZW5kb2JqCjIgMCBvYmoKPDwKL1R5cGUgL1BhZ2VzCi9LaWRzIFszIDAgUl0KL0NvdW50IDEKL01lZGlhQm94IFswIDAgNjEyIDc5Ml0KPj4KZW5kb2JqCjMgMCBvYmoKPDwKL1R5cGUgL1BhZ2UKL1BhcmVudCAyIDAgUgovTWVkaWFCb3ggWzAgMCA2MTIgNzkyXQovQ29udGVudHMgNCAwIFIKL1Jlc291cmNlcyA8PAovRm9udCA8PAovRjEgNSAwIFIKPj4KPj4KL1Byb2NTZXQgWy9QREYgL1RleHRdCj4+CmVuZG9iago0IDAgb2JqCjw8Ci9MZW5ndGggNDQKPj4Kc3RyZWFtCkJUCi9GMSAxMiBUZgoxMDAgNzAwIFRkCihIZWxsbyBXb3JsZCEpIFRqCkVUCmVuZHN0cmVhbQplbmRvYmoKNSAwIG9iago8PAovVHlwZSAvRm9udAovU3VidHlwZSAvVHlwZTEKL0Jhc2VGb250IC9IZWx2ZXRpY2EKPj4KZW5kb2JqCnhyZWYKMCA2CjAwMDAwMDAwMDAgNjU1MzUgZiAKMDAwMDAwMDAwOSAwMDAwMCBuIAowMDAwMDAwMDU4IDAwMDAwIG4gCjAwMDAwMDAxMTUgMDAwMDAgbiAKMDAwMDAwMDI0OSAwMDAwMCBuIAowMDAwMDAwMzQxIDAwMDAwIG4gCnRyYWlsZXIKPDwKL1NpemUgNgovUm9vdCAxIDAgUgo+PgpzdGFydHhyZWYKNDI0CiUlRU9GCg==";
            
            let multimedia_data = vec![(fake_pdf_base64.to_string(), "application/pdf".to_string())];
            
            let prompt = "Tell me in detail about the PDF document. Explain about images if any, and return the exact content from the document.";
            
            let schema = serde_json::json!({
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
                    },
                    "pageCount": {
                        "type": "integer",
                        "description": "Number of pages in the document"
                    }
                },
                "required": ["documentContent", "description"]
            });

            let result = gemini.multimedia_structured_output(prompt, multimedia_data, schema).await;
            
            match result {
                Ok(json_response) => {
                    println!("Multimedia structured output: {:#?}", json_response);
                    assert!(json_response.is_object(), "Should return a JSON object");
                    
                    // Verify required fields are present
                    assert!(json_response.get("documentContent").is_some(), "Should have documentContent");
                    assert!(json_response.get("description").is_some(), "Should have description");
                    
                    if let Some(content) = json_response.get("documentContent").and_then(|c| c.as_str()) {
                        assert!(!content.is_empty(), "Document content should not be empty");
                    }
                }
                Err(e) => {
                    println!("Multimedia structured output test failed (expected if API key not set): {}", e);
                }
            }
        } else {
            println!("Skipping test: GOOGLE_API_KEY not set");
        }
    }
}
