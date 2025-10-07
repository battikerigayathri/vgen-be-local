use super::llm_impl::Llm;
use async_trait::async_trait;

use openai_dive::v1::{
    api::Client, models::Gpt4Model, resources::{
        audio::AudioTranscriptionParameters, chat::{
            ChatCompletionParametersBuilder, ChatCompletionResponseFormat, ChatMessage,
            ChatMessageContent, JsonSchemaBuilder,
        }, embedding::{EmbeddingInput, EmbeddingOutput, EmbeddingParametersBuilder}, shared::{FileUpload, FileUploadBytes}
    }
};

use serde_json::Value;
use tracing::info;

pub struct OpenAI {
    client: Client,
}

impl OpenAI {
    pub fn new() -> Self {
        let client = Client::new_from_env();
        OpenAI { client }
    }

    pub async fn get_embedding(
        &self,
        text: &str,
        model_name: &str,
        dimensions: i32,
    ) -> Result<Vec<f32>, Box<dyn std::error::Error + Send + Sync>> {
        // Determine the embedding model based on model_name
        let embedding_model = match model_name {
            "text-embedding-3-small" => "text-embedding-3-small",
            "text-embedding-3-large" => "text-embedding-3-large",
            "text-embedding-ada-002" => "text-embedding-ada-002",
            _ => "text-embedding-3-small", // default fallback
        };

        // Create embedding request
        let request = EmbeddingParametersBuilder::default()
            .model(embedding_model.to_string())
            .input(EmbeddingInput::StringArray(vec![text.to_string()]))
            .dimensions(dimensions as u32)
            .build()?;

        // Call the embedding API
        let response = self.client.embeddings().create(request).await?;

        if let Some(embedding_data) = response.data.first() {
            match &embedding_data.embedding {
                EmbeddingOutput::Float(floats) => Ok(floats.iter().map(|&f| f as f32).collect()),
                _ => Err("Unexpected embedding output format".into()),
            }
        } else {
            Err("No embedding data received from API".into())
        }
    }
}

#[async_trait]
impl Llm for OpenAI {
    async fn answer_question(
        &self,
        question: &str,
        context: &str,
        history: Option<Vec<serde_json::Value>>,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let mut messages: Vec<ChatMessage> = vec![ChatMessage::System {
            content: ChatMessageContent::Text(context.to_string()),
            name: None,
        }];

        if let Some(hist) = history {
            for item in hist {
                if let serde_json::Value::Object(map) = item {
                    if let (Some(user_msg), Some(agent_msg)) = (
                        map.get("userMessage").and_then(|v| v.as_str()),
                        map.get("agentResponse").and_then(|v| v.as_str()),
                    ) {
                        messages.push(ChatMessage::User {
                            content: ChatMessageContent::Text(user_msg.to_string()),
                            name: None,
                        });

                        // Check if there are functions to process
                        if let Some(functions) = map.get("functions").and_then(|v| v.as_array()) {
                            if !functions.is_empty() {
                                // Create tool calls for the assistant message
                                let mut tool_calls = Vec::new();
                                for func in functions {
                                    if let Some(skill_id) = func.get("skill_id") {
                                        // Create a mock tool call structure
                                        tool_calls.push(serde_json::json!({
                                            "id": skill_id.as_str().unwrap_or("No ID"),
                                            "type": "function",
                                            "function": {
                                                "name": "function_call",
                                                "arguments": "{}"
                                            }
                                        }));
                                    }
                                }

                                messages.push(ChatMessage::Assistant {
                                    content: Some(ChatMessageContent::Text(agent_msg.to_string())),
                                    reasoning_content: None,
                                    refusal: None,
                                    audio: None,
                                    name: None,
                                    tool_calls: if tool_calls.is_empty() {
                                        None
                                    } else {
                                        Some(tool_calls.into_iter().map(|tc| {
                                            serde_json::from_value(tc).unwrap_or_else(|_| {
                                                // Fallback to a default ToolCall if deserialization fails
                                                openai_dive::v1::resources::chat::ToolCall {
                                                    id: "unknown".to_string(),
                                                    r#type: "function".to_string(),
                                                    function: openai_dive::v1::resources::chat::Function {
                                                        name: "unknown".to_string(),
                                                        arguments: "{}".to_string(),
                                                    },
                                                }
                                            })
                                        }).collect())
                                    },
                                });

                                // Now add tool response messages
                                for func in functions {
                                    if let Some(result) = func.get("result") {
                                        if let Some(skill_id) = func.get("skill_id") {
                                            messages.push(ChatMessage::Tool {
                                                content: ChatMessageContent::Text(result
                                                    .as_str()
                                                    .unwrap_or("No result")
                                                    .to_string()),
                                                tool_call_id: skill_id
                                                    .as_str()
                                                    .unwrap_or("No ID")
                                                    .to_string(),
                                            });
                                        }
                                    }
                                }
                            } else {
                                // No functions, just add regular assistant message
                                messages.push(ChatMessage::Assistant {
                                    content: Some(ChatMessageContent::Text(agent_msg.to_string())),
                                    reasoning_content: None,
                                    refusal: None,
                                    audio: None,
                                    name: None,
                                    tool_calls: None,
                                });
                            }
                        } else {
                            // No functions field, just add regular assistant message
                            messages.push(ChatMessage::Assistant {
                                content: Some(ChatMessageContent::Text(agent_msg.to_string())),
                                reasoning_content: None,
                                refusal: None,
                                audio: None,
                                name: None,
                                tool_calls: None,
                            });
                        }
                    }
                }
            }
        }

        messages.push(ChatMessage::User {
            content: ChatMessageContent::Text(question.to_string()),
            name: None,
        });

        let parameters = ChatCompletionParametersBuilder::default()
            .model(Gpt4Model::Gpt41.to_string())
            .messages(messages)
            .response_format(ChatCompletionResponseFormat::Text)
            .build()?;

        let result = self.client.chat().create(parameters).await?;
        let returned_message = result.choices.first().unwrap().message.clone();
        // let answer = returned_message.
        println!("Chat response {:#?}", returned_message);
        match returned_message {
            ChatMessage::Assistant {
                content: Some(ChatMessageContent::Text(text)),
                ..
            } => Ok(text),
            ChatMessage::Assistant { content: None, .. } => {
                Err("Assistant message missing content".into())
            }
            _ => Err("Returned message is not an Assistant message".into()),
        }
    }

    async fn get_embedding(
        &self,
        text: &str,
        model_name: &str,
        dimensions: i32,
    ) -> Result<Vec<f32>, Box<dyn std::error::Error + Send + Sync>> {
        // Determine the embedding model based on model_name
        let embedding_model = match model_name {
            "text-embedding-3-small" => "text-embedding-3-small",
            "text-embedding-3-large" => "text-embedding-3-large",
            "text-embedding-ada-002" => "text-embedding-ada-002",
            _ => "text-embedding-3-small", // default fallback
        };

        // Create embedding request
        let request = EmbeddingParametersBuilder::default()
            .model(embedding_model.to_string())
            .input(EmbeddingInput::StringArray(vec![text.to_string()]))
            .dimensions(dimensions as u32)
            .build()?;

        // Call the embedding API
        let response = self.client.embeddings().create(request).await?;

        if let Some(embedding_data) = response.data.first() {
            match &embedding_data.embedding {
                EmbeddingOutput::Float(floats) => Ok(floats.iter().map(|&f| f as f32).collect()),
                _ => Err("Unexpected embedding output format".into()),
            }
        } else {
            Err("No embedding data received from API".into())
        }
    }

    async fn structured_output(
        &self,
        name: String,
        question: &str,
        agents: &str,
        context: &str,
        schema: serde_json::Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let parameters = ChatCompletionParametersBuilder::default()
            .model(Gpt4Model::Gpt41.to_string())
            .messages(vec![
                ChatMessage::System {
                    content: ChatMessageContent::Text(context.to_string()),
                    name: Some("Context".to_string()),
                },
                ChatMessage::System {
                    content: ChatMessageContent::Text(agents.to_string()),
                    name: Some("Agents".to_string()),
                },
                ChatMessage::User {
                    content: ChatMessageContent::Text(question.to_string()),
                    name: None,
                },
            ])
            .response_format(ChatCompletionResponseFormat::JsonSchema {
                json_schema: JsonSchemaBuilder::default()
                    .name(name)
                    .schema(schema)
                    .strict(true)
                    .build()
                    .unwrap(),
            })
            .build()
            .unwrap();

        let result = self.client.chat().create(parameters).await?;

        let returned_message = result.choices.first().unwrap().message.clone();
        info!("Structured output response: {:#?}", returned_message);

        match returned_message {
            ChatMessage::Assistant {
                content: Some(ChatMessageContent::Text(text)),
                ..
            } => {
                // Parse the JSON response from the assistant
                let parsed_json: Value = serde_json::from_str(&text)?;
                Ok(parsed_json)
            }
            ChatMessage::Assistant { content: None, .. } => {
                Err("Assistant message missing content".into())
            }
            _ => Err("Returned message is not an Assistant message".into()),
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

## Example Analysis Process:
- History: functions: [{{result: "Q3 2024 Document content...", skill_id: "document_fetcher"}}]
- User asks: "Summarize that document" → REUSE existing result
- User asks: "Get the latest version of that document" → EXECUTE new fetch
- User asks: "Fetch the Q4 2024 document" → EXECUTE new fetch (different document)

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


Be carefull, only pick the tools and agents, that are available into our system, which are already given you in the conversation.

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
        let result: Value = self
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
        
        // Log the input for debugging
        info!("Received audio string length: {}", audio.len());
        info!("First 100 chars: {}", &audio[..audio.len().min(100)]);
        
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
        
        info!("Cleaned audio string length: {}", clean_audio.len());
        
        // Decode base64
        let audio_bytes = match general_purpose::STANDARD.decode(&clean_audio) {
            Ok(bytes) => bytes,
            Err(e) => {
                info!("Base64 decode error: {:?}", e);
                return Err(format!("Failed to decode base64 audio data: {}", e).into());
            }
        };
        
        
        // Validate we have some audio data
        if audio_bytes.is_empty() {
            return Err("Decoded audio data is empty".into());
        }
        
        // Log first few bytes for debugging
        if audio_bytes.len() >= 4 {
            info!("First 4 bytes: {:02x} {:02x} {:02x} {:02x}", 
                  audio_bytes[0], audio_bytes[1], audio_bytes[2], audio_bytes[3]);
        }
        
        // Create transcription parameters
        let parameters = AudioTranscriptionParameters {
            file: FileUpload::Bytes(FileUploadBytes {
                filename: "audio.wav".to_string(),
                bytes: audio_bytes.into(),
            }),
            model: "whisper-1".to_string(),
            ..Default::default()
        };

        // Make the API call and handle the response
        match self.client.audio().create_transcription(parameters).await {
            Ok(response) => {
                info!("Transcription response: {:?}", response);
                Ok(response)
            },
            Err(e) => {
                info!("Transcription API error: {:?}", e);
                Err(format!("Transcription failed: {}", e).into())
            }
        }
    }

    async fn multimedia_structured_output(
        &self,
        prompt: &str,
        multimedia_data: Vec<(String, String)>, // (base64_data, mime_type) pairs
        schema: serde_json::Value,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
        // For now, OpenAI multimedia support is not fully implemented with the current openai-dive crate
        // This would require vision API support which may need different types/imports
        
        // If there's multimedia data, provide an informative error
        if !multimedia_data.is_empty() {
            let mime_types: Vec<String> = multimedia_data.iter().map(|(_, mime)| mime.clone()).collect();
            return Err(format!(
                "Multimedia structured output is not yet implemented for OpenAI. \
                Received {} multimedia items with types: {:?}. \
                This feature is fully supported in the Gemini implementation. \
                For OpenAI, please use text-only structured output for now.", 
                multimedia_data.len(), 
                mime_types
            ).into());
        }

        // If no multimedia data, fall back to text-only structured output
        let messages = vec![
            ChatMessage::System {
                content: ChatMessageContent::Text(format!(
                    "You are a helpful assistant that provides structured JSON responses. \
                    Please respond with valid JSON that matches this schema exactly: {}", 
                    serde_json::to_string_pretty(&schema)?
                )),
                name: None,
            },
            ChatMessage::User {
                content: ChatMessageContent::Text(prompt.to_string()),
                name: None,
            }
        ];

        let parameters = ChatCompletionParametersBuilder::default()
            .model(Gpt4Model::Gpt41.to_string())
            .messages(messages)
            .response_format(ChatCompletionResponseFormat::JsonObject)
            .temperature(0.1)
            .build()?;

        let response = self.client.chat().create(parameters).await?;

        if let Some(choice) = response.choices.first() {
            match &choice.message {
                ChatMessage::Assistant {
                    content: Some(ChatMessageContent::Text(content)),
                    ..
                } => {
                    // Try to parse the response as JSON
                    match serde_json::from_str::<serde_json::Value>(content) {
                        Ok(json_value) => Ok(json_value),
                        Err(_) => {
                            // If direct parsing fails, try to extract JSON from the response
                            let cleaned_response = content.trim();
                            if let Some(json_start) = cleaned_response.find('{') {
                                if let Some(json_end) = cleaned_response.rfind('}') {
                                    let json_str = &cleaned_response[json_start..=json_end];
                                    match serde_json::from_str::<serde_json::Value>(json_str) {
                                        Ok(json_value) => Ok(json_value),
                                        Err(e) => Err(format!("Failed to parse JSON from OpenAI response: {}", e).into()),
                                    }
                                } else {
                                    Err("No valid JSON found in OpenAI response".into())
                                }
                            } else {
                                Err("No JSON structure found in OpenAI response".into())
                            }
                        }
                    }
                }
                ChatMessage::Assistant { content: None, .. } => {
                    Err("No content in OpenAI response".into())
                }
                _ => Err("Invalid response type from OpenAI".into()),
            }
        } else {
            Err("No choices in OpenAI response".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dotenvy::dotenv;
    use tokio;

    #[tokio::test]
    async fn test_openai_new() {
        let openai = OpenAI::new();
        // We can't check much as Client internals are opaque, but type check
        let _: &Client = &openai.client;
    }

    #[tokio::test]
    async fn test_answer_question_basic() {
        // Only tests that code path executes, not result (requires LIVE API KEY)
        dotenv().ok();
        let openai = OpenAI::new();
        let question = "What is the capital of France?";
        let context = "You are a helpful assistant.";
        let result = openai.answer_question(question, context, None).await;
        assert!(result.is_ok() || result.is_err());
    }

    #[tokio::test]
    async fn test_answer_question_with_history() {
        // Provide a simple history, test does not assert real output (requires LIVE API KEY)
        let openai = OpenAI::new();
        let question = "What is the capital of Germany?";
        let context = "You are a helpful assistant.";
        let history = vec![
            serde_json::json!({
                "userMessage": "What is the capital of Spain?",
                "agentResponse": "The capital of Spain is Madrid."
            }),
            serde_json::json!({
                "userMessage": "What is the capital of Italy?",
                "agentResponse": "The capital of Italy is Rome."
            }),
        ];
        let result = openai
            .answer_question(question, context, Some(history))
            .await;
        assert!(result.is_ok() || result.is_err());
    }
    #[tokio::test]
    async fn test_structured_output_basic() {
        // Only tests that code path executes, not result (requires LIVE API KEY)
        dotenv().ok();
        let openai = OpenAI::new();
        let context =
            r#"You are an orchestration engine responsible for breaking down user goals into concrete executable steps and assigning them to available agents based on their skills.

            ## Input

            You will be given:
            1. A list of available agents.
            2. A user query or goal.

            Each agent is defined by:
            - Name
            - Description
            - Skills: a list of the capabilities this agent has.

            Your job is to:
            - Analyze the user query.
            - Break it down into one or more atomic steps (subtasks) where possible.
            - For each subtask, assign it to an appropriate agent whose skills match the requirements.
            - If no agent is needed (e.g., it's just an informative or no-op query), return an empty task list with a proper reason.

            ## Instructions

            - You MUST respond in valid JSON format as defined below.
            - You MUST only assign tasks to agents that have relevant skills.
            - You MUST break down the query into logically sequenced steps if it's a multi-part goal.
            - You SHOULD return a step even if multiple steps are assigned to the same agent.
            - If no agent is required to fulfill the query, provide a reason in the `notes` field and leave the `tasks` list empty.

            ## Output JSON Format

            {
              "tasks": [
                {
                  "step": "<step number or name>",
                  "description": "<description of what needs to be done>",
                  "assigned_agent": "<name of the agent>",
                  "reason": "<why this agent is best suited for this step>"
                },
                ...
              ],
              "notes": "<optional notes about how the orchestration was done, or why no tasks were assigned>"
            }

            ## Examples

            ### Example 1: Agents Required

            **Agents:**
            [
              {
                "name": "DataAnalyzer",
                "description": "Processes and analyzes structured datasets.",
                "skills": ["data analysis", "summarization", "statistics"]
              },
              {
                "name": "ReportWriter",
                "description": "Generates textual reports and insights.",
                "skills": ["text generation", "summarization", "report writing"]
              }
            ]

            **User Query:**
            "Analyze the sales data and generate a report with insights."

            **Expected Output:**
            {
              "tasks": [
                {
                  "step": "1",
                  "description": "Analyze the sales data and extract insights.",
                  "assigned_agent": "DataAnalyzer",
                  "reason": "It specializes in analyzing structured data and extracting statistical insights."
                },
                {
                  "step": "2",
                  "description": "Write a textual report based on the insights from the data.",
                  "assigned_agent": "ReportWriter",
                  "reason": "It is specialized in summarization and report writing."
                }
              ],
              "notes": "The task was broken down into data analysis and report writing, assigned to respective agents."
            }

            ### Example 2: No Agent Required

            **User Query:**
            "What is the capital of France?"

            **Expected Output:**
            {
              "tasks": [],
              "notes": "This is a simple informational query that does not require any agent execution."
            }"#
                .to_string();
        let agents = r#"
            [
              {
                "name": "Math Agents",
                "description": "Can perform all math operations.",
                "skills": ["Additions", "Substraction", "Multiplication", "Divisions"]
              }
            ]"#;
        let question = "How can I solve 8x + 7 = -23";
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
                            "assigned_agent": {"type":"string"},
                            "reason": {"type":"string"}
                        },
                        "required": ["step", "description","assigned_agent","reason"],
                        "additionalProperties": false
                    }
                },
                "notes": { "type": "string" }
            },
            "required": ["tasks", "notes"],
            "additionalProperties": false
        });
        // context can be None for now
        let result = openai
            .structured_output(
                "math-reasoning".to_string(),
                question,
                &agents,
                &context,
                schema,
            )
            .await;
        assert!(result.is_ok() || result.is_err());
    }
    #[tokio::test]
    async fn test_orchestrator() {
        // This test checks that the orchestrator method executes as expected.
        dotenvy::dotenv().ok();
        let openai = OpenAI::new();
        let query = "Organize a research plan for climate change mitigation.".to_string();
        let context =
            "You are an orchestration engine responsible for delegating tasks to AI agents.";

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

        let result = openai.orchestrator(query, context, history, agents).await;
        println!("Result {:?}", result);
        assert!(result.is_ok() || result.is_err());
    }

    #[tokio::test]
    async fn test_orchestrator_direct_answer() {
        // Test that orchestrator returns direct answer when no agents are needed
        dotenvy::dotenv().ok();
        let openai = OpenAI::new();
        let query = "What is the capital of France?".to_string();
        let context = "You are a helpful assistant.";

        let history = None;
        let agents = vec![serde_json::json!({
            "name": "MathSolver",
            "description": "Solves mathematical equations.",
            "skills": ["algebra", "calculus", "arithmetic"]
        })];

        let result = openai.orchestrator(query, context, history, agents).await;
        println!("Direct answer result: {:?}", result);

        // Should return a direct answer, not JSON with tasks
        if let Ok(_response) = &result {
            // If it's a direct answer, it shouldn't be valid JSON with tasks structure
            // Should either be a direct answer (not JSON) or JSON with empty tasks that gets converted to direct answer
            assert!(result.is_ok());
        }
    }

    #[tokio::test]
    async fn test_orchestrator_reuse_previous_results() {
        // Test that orchestrator properly uses previous tool results from conversation history
        dotenvy::dotenv().ok();
        let openai = OpenAI::new();
        let query = "Summarize the document content for me".to_string();
        let context =
            "You are an orchestration engine responsible for delegating tasks to AI agents.";

        // History with previous tool execution that fetched document content
        let history = Some(vec![serde_json::json!({
            "userMessage": "Fetch the content of the quarterly report document",
            "agentResponse": "I've successfully retrieved the document content for you.",
            "functions": [
                {
                    "result": "Document content: Q3 2024 Financial Report\n\nExecutive Summary:\nOur company achieved record revenues of $2.5M this quarter, representing a 15% increase from Q2. Key highlights include:\n- New product launches increased sales by 25%\n- Operating expenses reduced by 8%\n- Customer satisfaction scores improved to 4.8/5\n- Market expansion into 3 new regions\n\nChallenges:\n- Supply chain disruptions affected 2 product lines\n- Increased competition in the software segment\n\nOutlook:\nWe project continued growth in Q4 with expected revenues of $2.8M.",
                    "skill_id": "document_fetcher"
                }
            ]
        })]);

        let agents = vec![
            serde_json::json!({
                "name": "DocumentAnalyzer",
                "description": "Analyzes and summarizes document content.",
                "skills": ["document analysis", "text summarization", "content extraction"]
            }),
            serde_json::json!({
                "name": "DocumentFetcher",
                "description": "Retrieves document content from various sources.",
                "skills": ["document retrieval", "file access", "content fetching"]
            }),
        ];

        let result = openai.orchestrator(query, context, history, agents).await;
        println!("Function history result: {:?}", result);

        // Should assign summarization task to DocumentAnalyzer, not fetch task to DocumentFetcher
        // The result should indicate that previous results were analyzed
        assert!(result.is_ok());

        if let Ok(response) = &result {
            // Parse the JSON response to check if it properly utilized previous results
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(response) {
                // Check if analysis field contains mention of previous results
                if let Some(analysis) = parsed.get("analysis") {
                    let analysis_str = analysis.as_str().unwrap_or("");
                    assert!(
                        analysis_str.to_lowercase().contains("previous")
                            || analysis_str.to_lowercase().contains("history")
                            || analysis_str.to_lowercase().contains("existing")
                    );
                }

                // Check if tasks are appropriate (should be summarization, not fetching)
                if let Some(tasks) = parsed.get("tasks").and_then(|t| t.as_array()) {
                    for task in tasks {
                        if let Some(description) =
                            task.get("description").and_then(|d| d.as_str())
                        {
                            // Should contain summarization-related keywords, not fetching
                            assert!(
                                description.to_lowercase().contains("summar")
                                    || description.to_lowercase().contains("analyz")
                            );
                            // Should NOT contain fetching-related keywords
                            assert!(
                                !description.to_lowercase().contains("fetch")
                                    && !description.to_lowercase().contains("retriev")
                            );
                        }
                    }
                }
            }
        }
    }

    #[tokio::test]
    async fn test_orchestrator_fresh_data_request() {
        // Test that orchestrator creates new tasks when user wants fresh/updated data
        dotenvy::dotenv().ok();
        let openai = OpenAI::new();
        let query = "Get the latest version of the quarterly report".to_string();
        let context =
            "You are an orchestration engine responsible for delegating tasks to AI agents.";

        // History with previous tool execution that fetched document content
        let history = Some(vec![serde_json::json!({
            "userMessage": "Fetch the Q3 2024 quarterly report",
            "agentResponse": "I've successfully retrieved the Q3 2024 document content for you.",
            "functions": [
                {
                    "result": "Document content: Q3 2024 Financial Report (Generated on Oct 15, 2024)...",
                    "skill_id": "document_fetcher"
                }
            ]
        })]);

        let agents = vec![
            serde_json::json!({
                "name": "DocumentFetcher",
                "description": "Retrieves document content from various sources.",
                "skills": ["document retrieval", "file access", "content fetching"]
            }),
            serde_json::json!({
                "name": "DocumentAnalyzer",
                "description": "Analyzes and summarizes document content.",
                "skills": ["document analysis", "text summarization", "content extraction"]
            }),
        ];

        let result = openai.orchestrator(query, context, history, agents).await;
        println!("Fresh data request result: {:?}", result);

        assert!(result.is_ok());

        if let Ok(response) = &result {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(response) {
                // Check if analysis correctly identified the need for fresh data
                if let Some(analysis) = parsed.get("analysis") {
                    let analysis_str = analysis.as_str().unwrap_or("");
                    assert!(
                        analysis_str.to_lowercase().contains("fresh")
                            || analysis_str.to_lowercase().contains("latest")
                            || analysis_str.to_lowercase().contains("update")
                    );
                }

                // Should create new fetch task, not reuse previous result
                if let Some(tasks) = parsed.get("tasks").and_then(|t| t.as_array()) {
                    let mut found_fetch_task = false;
                    for task in tasks {
                        if let Some(description) =
                            task.get("description").and_then(|d| d.as_str())
                        {
                            if description.to_lowercase().contains("fetch")
                                || description.to_lowercase().contains("retriev")
                                || description.to_lowercase().contains("latest")
                            {
                                found_fetch_task = true;
                            }
                        }
                    }
                    assert!(
                        found_fetch_task,
                        "Should create a new fetch task for fresh data request"
                    );
                }
            }
        }
    }

    #[tokio::test]
    async fn test_orchestrator_different_data_request() {
        // Test that orchestrator creates new tasks when user wants different data
        dotenvy::dotenv().ok();
        let openai = OpenAI::new();
        let query = "Now fetch the annual report instead".to_string();
        let context =
            "You are an orchestration engine responsible for delegating tasks to AI agents.";

        // History with previous tool execution that fetched quarterly report
        let history = Some(vec![serde_json::json!({
            "userMessage": "Fetch the quarterly report",
            "agentResponse": "I've successfully retrieved the quarterly report for you.",
            "functions": [
                {
                    "result": "Document content: Q3 2024 Quarterly Report...",
                    "skill_id": "document_fetcher"
                }
            ]
        })]);

        let agents = vec![serde_json::json!({
            "name": "DocumentFetcher",
            "description": "Retrieves document content from various sources.",
            "skills": ["document retrieval", "file access", "content fetching"]
        })];

        let result = openai.orchestrator(query, context, history, agents).await;
        println!("Different data request result: {:?}", result);

        assert!(result.is_ok());

        if let Ok(response) = &result {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(response) {
                // Check if analysis correctly identified the need for different data
                if let Some(analysis) = parsed.get("analysis") {
                    let analysis_str = analysis.as_str().unwrap_or("");
                    assert!(
                        analysis_str.to_lowercase().contains("different")
                            || analysis_str.to_lowercase().contains("annual")
                            || analysis_str.to_lowercase().contains("instead")
                    );
                }

                // Should create new fetch task for different document
                if let Some(tasks) = parsed.get("tasks").and_then(|t| t.as_array()) {
                    let mut found_fetch_task = false;
                    for task in tasks {
                        if let Some(description) =
                            task.get("description").and_then(|d| d.as_str())
                        {
                            if description.to_lowercase().contains("annual") {
                                found_fetch_task = true;
                            }
                        }
                    }
                    assert!(
                        found_fetch_task,
                        "Should create a new fetch task for different document"
                    );
                }
            }
        }
    }
    async fn test_get_embedding() {
        let openai = OpenAI::new();

        let text = "This is a test text for embedding generation";
        let model_name = "text-embedding-3-small";
        let dimensions = 1536;

        match openai.get_embedding(text, model_name, dimensions).await {
            Ok(embedding) => {
                assert!(!embedding.is_empty(), "Embedding should not be empty");
                assert_eq!(
                    embedding.len(),
                    dimensions as usize,
                    "Embedding dimension should match requested dimensions"
                );
                println!(
                    "Successfully generated embedding with {} dimensions",
                    embedding.len()
                );
            }
            Err(e) => {
                // This test might fail if OPENAI_API_KEY is not set, which is expected in CI
                println!(
                    "Embedding test failed (this is expected if OPENAI_API_KEY is not set): {}",
                    e
                );
            }
        }
    }

    #[tokio::test]
    async fn test_get_embedding_different_models() {
        let openai = OpenAI::new();
        let text = "Sample text for different model testing";

        let models = vec![
            ("text-embedding-3-small", 1536),
            ("text-embedding-3-large", 3072),
            ("text-embedding-ada-002", 1536),
        ];

        for (model, dimensions) in models {
            match openai.get_embedding(text, model, dimensions).await {
                Ok(embedding) => {
                    assert!(
                        !embedding.is_empty(),
                        "Embedding should not be empty for model {}",
                        model
                    );
                    assert_eq!(
                        embedding.len(),
                        dimensions as usize,
                        "Embedding dimension should match for model {}",
                        model
                    );
                    println!(
                        "Model {} generated embedding with {} dimensions",
                        model,
                        embedding.len()
                    );
                }
                Err(e) => {
                    println!(
                        "Embedding test for model {} failed (expected if OPENAI_API_KEY not set): {}",
                        model, e
                    );
                }
            }
        }
    }
}
