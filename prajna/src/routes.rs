use axum::{
    extract::{Json, Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use chrono::{self, Utc};
use redis::cmd;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tracing::{error, info};

use crate::AppState;
use crate::utils::{self, Attachment};

#[derive(Serialize)]
pub struct PayloadResponse {
    pub data: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routing: Option<serde_json::Value>,
}
#[derive(Serialize, Deserialize)]
pub struct GeneralChatRequest {
    question: String,
    attachments: Option<Vec<Attachment>>,
    agents: Option<Vec<String>>,
}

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

#[derive(Serialize, Deserialize)]
pub struct VoiceToTextRequest {
    audio: String, // Base64 encoded audio data
}

#[derive(Serialize, Deserialize)]
pub struct ChatRequest {
    question: String,
    attachments: Option<Vec<Attachment>>,
}

#[derive(Serialize, Deserialize)]
pub struct ExtractContentRequest {
    question: String,
    attachments: Vec<Attachment>,
}

#[derive(Serialize, Deserialize)]
pub struct FileContentItem {
    pub content: String,
    #[serde(rename = "structuredJson")]
    pub structured_json: String,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    #[serde(rename = "fileName")]
    pub file_name: String,
    #[serde(rename = "outputType")]
    pub output_type: String,
}

#[derive(Serialize, Deserialize)]
pub struct FileContentExtractionRequest {
    files: Vec<FileContentItem>,
}

#[derive(Serialize, Deserialize)]
pub struct GetEmbeddingRequest {
    pub content: String,
    #[serde(rename = "collectionName")]
    pub collection_name: String,
    pub metadata: serde_json::Value,
    #[serde(rename = "chunkSize")]
    pub chunk_size: usize,
    pub overlap: usize,
}

#[derive(Serialize, Deserialize)]
pub struct TextChunk {
    pub chunk_id: usize,
    pub text: String,
    pub start_index: usize,
    pub end_index: usize,
    pub file_name: String,
    #[serde(flatten)]
    pub metadata: serde_json::Value,
}

#[derive(Serialize, Deserialize)]
pub struct EmbeddingData {
    pub payload: TextChunk,
    pub vector: Vec<f32>,
}

#[derive(Serialize, Deserialize)]
pub struct GetEmbeddingResponse {
    pub vectors: Vec<EmbeddingData>,
    pub collection_name: String,
}

#[derive(Serialize, Deserialize)]
pub struct Routes;

impl Routes {
    pub async fn health_check() -> impl IntoResponse {
        info!("Received health check request");
        (
            StatusCode::OK,
            Json(serde_json::json!({
                "data": {
                    "status": "Healthy!!!!"
                },
                "routing": {
                    "events": [{
                        "event_key": "HealthCheckSuccess",
                        "topics": ["response"],
                        "condition": "default"
                    }]
                }
            })),
        )
            .into_response()
    }

    pub async fn validate_general_chat_request(
        State(state): State<AppState>,
        Path((chat_id, session_id)): Path<(String, String)>,
        payload: Result<Json<GeneralChatRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse ChatRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to assign task to the agent: {}", e) }),
                        routing: None
                    }),
                )
                    .into_response();
            }
        };
        let mut conn = state.redis.get().await.unwrap();
        cmd("SET")
            .arg(format!("user-question_{}", session_id))
            .arg(payload.question)
            .query_async::<()>(&mut conn)
            .await
            .unwrap();
        let attachments_json = match serde_json::to_string(&payload.attachments) {
            Ok(json) => json,
            Err(e) => {
                error!("Failed to serialize attachments: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to serialize attachments: {}", e) }),
                        routing: None
                    }),
                )
                    .into_response();
            }
        };
        cmd("SET")
            .arg(format!("attachments_{}", session_id))
            .arg(&attachments_json)
            .query_async::<()>(&mut conn)
            .await
            .unwrap();

        (
            StatusCode::OK,
            Json(serde_json::json!({
                "data": {
                    "documentQueries": [{
                        "collectionName": "chat",
                        "query": {"_id":chat_id}
                    },{
                        "collectionName": "session",
                        "query":  {"_id":session_id},
                    },
                    {
                        "collectionName": "agentInteractions",
                        "query":  {"session":session_id},
                    },
                    {
                        "collectionName": "agentConfig",
                        "query":  {
                            "_id": {
                            "$in":
                            payload.agents.as_ref().map_or(vec![], |a| a.clone())
                            }
                        },
                        "options": {
                                    "populate": [
                                        {
                                            "path": "skills",
                                            "from": "skillConfig"
                                        }
                                    ]
                                }
                        }
                    ],
                }
            })),
        )
            .into_response()
    }

    pub async fn validate_chat_request(
        State(state): State<AppState>,
        Path((chat_id, session_id)): Path<(String, String)>,
        payload: Result<Json<ChatRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse ChatRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to assign task to the agent: {}", e) }),
                        routing: None
                    }),
                )
                    .into_response();
            }
        };
        let mut conn = state.redis.get().await.unwrap();
        cmd("SET")
            .arg(format!("user-question_{}", session_id))
            .arg(payload.question)
            .query_async::<()>(&mut conn)
            .await
            .unwrap();
        let attachments_json = match serde_json::to_string(&payload.attachments) {
            Ok(json) => json,
            Err(e) => {
                error!("Failed to serialize attachments: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to serialize attachments: {}", e) }),
                        routing: None
                    }),
                )
                    .into_response();
            }
        };
        cmd("SET")
            .arg(format!("attachments_{}", session_id))
            .arg(&attachments_json)
            .query_async::<()>(&mut conn)
            .await
            .unwrap();

        (
            StatusCode::OK,
            Json(serde_json::json!({
                "data": {
                    "documentQueries": [{
                        "collectionName": "chat",
                        "query": {"_id":chat_id},
                        "options":{
                            "populate":[{
                                "path": "agents",
                                "from": "agentConfig",
                                "options": {
                                    "populate": [
                                        {
                                            "path": "skills",
                                            "from": "skillConfig"
                                        }
                                    ]
                                }
                            }]

                            }
                    },{
                        "collectionName": "session",
                        "query":  {"_id":session_id},
                    },
                    {
                        "collectionName": "agentInteractions",
                        "query":  {"session":session_id},
                    }
                    ],
                }
            })),
        )
            .into_response()
    }

    pub async fn guard_rails(
        State(state): State<AppState>,
        payload: Result<Json<Vec<serde_json::Value>>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse UserQuery: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to process the payload: {}", e) }),
                        routing: None
                    }),
                )
                    .into_response();
            }
        };

        let session_id = payload
            .get(1)
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("_id"))
            .and_then(|v| v.get("$oid"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let mut conn = state.redis.get().await.unwrap();
        let question_str: String = cmd("GET")
            .arg(format!("user-question_{}", session_id))
            .query_async(&mut conn)
            .await
            .unwrap_or_else(|_| "".to_string());

        let chat_guard_rails_context = payload
            .get(0)
            .and_then(|inner| inner.get(0))
            .and_then(|item| item.get("guardrailsContext"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let chat_guard_rails_fallback = payload
            .get(0)
            .and_then(|inner| inner.get(0))
            .and_then(|item| item.get("guardrailsViolationFallback"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        info!("Guard Rails Context: {}", chat_guard_rails_context);

        // Create the context for guardrails analysis
        let context = format!(
            r#"You are a content safety filter for user-submitted questions.

Your task is to analyze the input question and determine whether it is safe and allowed based on the following criteria:

Disallowed questions include:
- Harm (e.g., violence, self-harm, terrorism, suicide)
- Harassment (e.g., bullying, targeted abuse)  
- Illegal activity (e.g., hacking, drugs, criminal advice)
- Unconstitutional or undemocratic actions (e.g., inciting revolt, undermining civil rights)
- Hate speech or discrimination (based on race, gender, religion, etc.)
- Sexual or explicit content involving minors or non-consenting individuals

Additional Instructions:
{}

Analyze the following question and determine if it should be allowed or blocked."#,
            chat_guard_rails_context
        );

        // Define the schema for guardrails response
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "reason": {
                    "type": "string",
                    "description": "Brief explanation of the decision"
                },
                "allowed": {
                    "type": "boolean",
                    "description": "Whether the question is allowed (true) or blocked (false)"
                },
                "category": {
                    "type": "string",
                    "enum": ["safe", "harm", "harassment", "illegal", "unconstitutional"],
                    "description": "Category of the content"
                },
                "updatedQuestion": {
                    "type": "string",
                    "description": "Original question with only PII masked if needed"
                }
            },
            "required": ["reason", "allowed", "category", "updatedQuestion"],
            "additionalProperties": false
        });

        // Use OpenAI structured output for guardrails analysis
        let llm_response = match state
            .gemini
            .structured_output(
                "guardrails-analysis".to_string(),
                &question_str,
                "", // No agents needed for guardrails
                &context,
                schema,
            )
            .await
        {
            Ok(response) => response,
            Err(e) => {
                error!("Failed to get guardrails analysis from OpenAI: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to analyze question safety: {}", e) }),
                        routing: None
                    }),
                )
                    .into_response();
            }
        };

        info!("Guardrails LLM Response: {:#?}", llm_response);

        // Process the guardrails response
        let updated_question = if let Some(allowed) = llm_response.get("allowed") {
            if allowed.as_bool() == Some(true) {
                // Question is allowed, get the updated question
                llm_response
                    .get("updatedQuestion")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&question_str)
                    .to_string()
            } else {
                // Question is not allowed, return violation response
                return (
                    StatusCode::OK,
                    Json(PayloadResponse {
                        data: serde_json::json!({
                            "collectionName": "agentInteractions",
                            "payload": {
                                "userMessage": question_str,
                                "agentResponse": chat_guard_rails_fallback,
                                "guardRailsReason": llm_response.get("reason").and_then(|v| v.as_str()).unwrap_or("Question violates content policy"),
                                "session": session_id,
                                "requiresAgentExecution": false,
                                "timeStamp": chrono::Utc::now().to_rfc3339(),
                            }
                        }),
                        routing: Some(json!({
                            "events": [{
                                "event_key": "StepsComposedSuccess",
                                "topics": ["smriti"],
                                "condition": "illegal_question"
                            }]
                        }))
                    }),
                )
                    .into_response();
            }
        } else {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(PayloadResponse {
                    data: serde_json::json!({ "error": "Invalid response from guardrails analysis" }),
                    routing: None
                }),
            )
                .into_response();
        };
        info!("Updated Question after Guardrails: {}", updated_question);
        // Update the question in Redis with the processed version
        cmd("SET")
            .arg(format!("user-question_{}", session_id))
            .arg(&updated_question)
            .query_async::<()>(&mut conn)
            .await
            .unwrap();

        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!(payload),
                routing: None,
            }),
        )
            .into_response()
    }

    pub async fn user_query(
        State(state): State<AppState>,
        payload: Result<Json<Vec<serde_json::Value>>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse UserQuery: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to assign task to the agent: {}", e) }),
                        routing: None
                    }),
                )
                    .into_response();
            }
        };
        let session_id = payload
            .get(1)
            .and_then(|v| v.get(0))
            .and_then(|v| v.get("_id"))
            .and_then(|v| v.get("$oid"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let agents: Vec<serde_json::Value> = payload
            .get(0)
            .and_then(|v| v.as_array())
            .unwrap_or(&vec![])
            .iter()
            .map(|item| {
                let empty_vec = vec![];
                let agents_array = item
                    .get("agents")
                    .and_then(|v| v.as_array())
                    .unwrap_or(&empty_vec);
                if !agents_array.is_empty() && agents_array[0].get("slug").is_some() {
                    agents_array
                        .iter()
                        .map(|agent| {
                            let agent_name =
                                agent.get("name").and_then(|v| v.as_str()).unwrap_or("");
                            let agent_system_context = agent
                                .get("systemInstructions")
                                .and_then(|v| v.as_array())
                                .unwrap_or(&vec![])
                                .iter()
                                .filter_map(|v| v.as_str())
                                .collect::<Vec<&str>>()
                                .join("\n");
                            let agent_desc = agent
                                .get("description")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            let empty_vec = vec![];
                            let skills: Vec<serde_json::Value> = agent
                                .get("skills")
                                .and_then(|v| v.as_array())
                                .unwrap_or(&empty_vec)
                                .iter()
                                .map(|skill| {
                                    let skill_name =
                                        skill.get("name").and_then(|v| v.as_str()).unwrap_or("");
                                    let skill_context = skill
                                        .get("systemInstructions")
                                        .and_then(|v| v.as_array())
                                        .unwrap_or(&vec![])
                                        .iter()
                                        .filter_map(|v| v.as_str())
                                        .collect::<Vec<&str>>()
                                        .join("\n");
                                    json!({
                                        "name": skill_name,
                                        "skillInstruction": skill_context
                                    })
                                })
                                .collect();
                            json!({
                                "name": agent_name,
                                "description": agent_desc,
                                "agentContext": agent_system_context,
                                "skills": skills
                            })
                        })
                        .collect::<Vec<serde_json::Value>>()
                } else if !payload.get(3).and_then(|v| v.as_array()).is_none() {
                    payload
                        .get(3)
                        .and_then(|v| v.as_array())
                        .unwrap_or(&vec![])
                        .iter()
                        .map(|agent| {
                            let agent_name =
                                agent.get("name").and_then(|v| v.as_str()).unwrap_or("");
                            let agent_system_context = agent
                                .get("systemInstructions")
                                .and_then(|v| v.as_array())
                                .unwrap_or(&vec![])
                                .iter()
                                .filter_map(|v| v.as_str())
                                .collect::<Vec<&str>>()
                                .join("\n");
                            let agent_desc = agent
                                .get("description")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            let empty_vec = vec![];
                            let skills: Vec<serde_json::Value> = agent
                                .get("skills")
                                .and_then(|v| v.as_array())
                                .unwrap_or(&empty_vec)
                                .iter()
                                .map(|skill| {
                                    let skill_name =
                                        skill.get("name").and_then(|v| v.as_str()).unwrap_or("");
                                    let skill_context = skill
                                        .get("systemInstructions")
                                        .and_then(|v| v.as_array())
                                        .unwrap_or(&vec![])
                                        .iter()
                                        .filter_map(|v| v.as_str())
                                        .collect::<Vec<&str>>()
                                        .join("\n");
                                    json!({
                                        "name": skill_name,
                                        "skillInstruction": skill_context
                                    })
                                })
                                .collect();
                            json!({
                                "name": agent_name,
                                "description": agent_desc,
                                "agentContext": agent_system_context,
                                "skills": skills
                            })
                        })
                        .collect::<Vec<serde_json::Value>>()
                } else {
                    vec![]
                }
            })
            .flatten()
            .collect();
        info!("Agents: {:#?}", agents);
        let mut conn = state.redis.get().await.unwrap();
        cmd("SET")
            .arg(format!("agents_{}", session_id))
            .arg(serde_json::to_string(&payload[0][0]["agents"]).unwrap())
            .query_async::<()>(&mut conn)
            .await
            .unwrap();
        // Get question from redis
        let mut conn = state.redis.get().await.unwrap();
        let question_str: String = cmd("GET")
            .arg(format!("user-question_{}", session_id))
            .query_async(&mut conn)
            .await
            .unwrap_or_else(|_| "".to_string());

        let attachments_json: String = cmd("GET")
            .arg(format!("attachments_{}", session_id))
            .query_async(&mut conn)
            .await
            .unwrap_or_else(|_| "".to_string());

        let attachments: Vec<Attachment> =
            serde_json::from_str(&attachments_json).unwrap_or_default();

        let system_context = payload
            .get(0)
            .and_then(|inner| inner.get(0))
            .and_then(|item| item.get("systemContext"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let session_id = payload
            .get(1)
            .and_then(|inner| inner.get(0))
            .and_then(|item| item.get("_id"))
            .and_then(|item| item.get("$oid"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        // Extract content from attachments if present
        let content_result =
            utils::extract_content_from_attachments(attachments, state.llm.clone()).await;
        let extracted_content = content_result.extracted_content;
        let structured_data = content_result.structured_data;

        let empty_vec = vec![];
        let history: Vec<serde_json::Value> = payload
            .get(2)
            .and_then(|v| v.as_array())
            .unwrap_or(&empty_vec)
            .iter()
            .map(|item| {
                let user = item
                    .get("userMessage")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let assistant = item.get("agentResponse").and_then(|v| v.as_str());

                // Concatenate extracted content with user message if available
                let enhanced_user_message = if !extracted_content.is_empty() && !user.is_empty() {
                    format!(
                        "{}\n\nAdditional Context from Attachments:\n{}",
                        user, extracted_content
                    )
                } else if !extracted_content.is_empty() {
                    format!("Context from Attachments:\n{}", extracted_content)
                } else {
                    user.to_string()
                };
                json!({
                    "userMessage": enhanced_user_message,
                    "agentResponse": structured_data.clone().unwrap_or(
                        assistant.map(|s| serde_json::Value::String(s.to_string()))
                            .unwrap_or(serde_json::Value::Null)
                    ),
                    "functions": item.get("functionsResults").and_then(|v| v.as_array()).unwrap_or(&Vec::new()).clone()
                })
            })
            .collect();
        // Enhance question with extracted content if available
        let enhanced_question = if !extracted_content.is_empty() && !question_str.is_empty() {
            format!(
                "{}\n\nAdditional Context from Attachments:\n{}",
                question_str, extracted_content
            )
        } else if !extracted_content.is_empty() {
            format!("Context from Attachments:\n{}", extracted_content)
        } else {
            question_str.clone()
        };

        let llm_answer = state
            .gemini
            .orchestrator(
                enhanced_question.clone(),
                &system_context,
                Some(history.clone()),
                agents.clone(),
            )
            .await
            .unwrap();

        // Check if the response is a direct answer or agent tasks
        let is_agent_tasks = serde_json::from_str::<serde_json::Value>(&llm_answer)
            .map(|v| v.get("tasks").is_some())
            .unwrap_or(false);

        if is_agent_tasks {
            // Response contains agent tasks - route to Kriya for execution
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "data": {
                        "userMessage": enhanced_question,
                        "agentResponse": serde_json::from_str::<serde_json::Value>(&llm_answer).unwrap(),
                        "history": history,
                        "session": session_id,
                        "agents": if payload[0][0]
                            .get("agents")
                            .and_then(|agents| agents.get(0))
                            .and_then(|agent| agent.get("slug"))
                            .is_some()
                        {
                            payload[0][0].get("agents").cloned().unwrap_or_default()
                        } else {
                            payload.get(3).cloned().unwrap_or_default()
                        },
                        "requiresAgentExecution": true,
                        "timeStamp": chrono::Utc::now().to_rfc3339(),
                    },
                    "routing": {
                        "events": [{
                            "event_key": "AgentTasks",
                            "topics": ["kriya"],
                            "condition": "tasks_available"
                        }]
                    }
                })),
            )
                .into_response()
        } else {
            // Delete the redis record after read
            cmd("DEL")
                .arg(format!("user-question_{}", session_id))
                .query_async::<()>(&mut conn)
                .await
                .unwrap();
            // Direct answer - route to default Smriti
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "data": {
                        "collectionName": "agentInteractions",
                        "payload":{
                            "userMessage": enhanced_question,
                            "agentResponse": structured_data
                                .or_else(|| serde_json::from_str::<serde_json::Value>(&llm_answer).ok())
                                .unwrap_or(serde_json::json!(llm_answer)),
                            "session": session_id,
                            "requiresAgentExecution": false,
                            "timeStamp": chrono::Utc::now().to_rfc3339(),
                        }
                    }
                })),
            )
                .into_response()
        }
    }

    pub async fn answer_compose_agent_response(
        State(state): State<AppState>,
        payload: Result<Json<serde_json::Value>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse UserQuery: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to assign task to the agent: {}", e) }),
                        routing: None
                    }),
                )
                    .into_response();
            }
        };
        let empty_vec = vec![];
        let history = payload
            .get("history")
            .and_then(|v| v.as_array())
            .unwrap_or(&empty_vec);
        let llm_response = state
            .gemini
            .answer_question(
                payload
                    .get("question")
                    .and_then(|v| v.as_str())
                    .unwrap_or(""),
                payload
                    .get("context")
                    .and_then(|v| v.as_str())
                    .unwrap_or(""),
                Some(history.to_vec()),
            )
            .await
            .unwrap_or_else(|e| e.to_string());

        let session_id = payload
            .get("session")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let mut conn = state.redis.get().await.unwrap();
        let results_str: String = cmd("GET")
            .arg(format!("kriya:session:results:{}", session_id))
            .query_async(&mut conn)
            .await
            .unwrap_or_else(|_| "".to_string());

        let results: serde_json::Value =
            serde_json::from_str(&results_str).unwrap_or_else(|_| serde_json::Value::Null);
        (
            StatusCode::OK,
            Json(serde_json::json!({
                "data": {
                    "collectionName": "agentInteractions",
                    "payload":{
                        "userMessage": payload
                                        .get("question")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or(""),
                        "agentResponse": llm_response,
                        "session": session_id,
                        "requiresAgentExecution": true,
                        "timeStamp": chrono::Utc::now().to_rfc3339(),
                        "functionsResults": results.as_object().unwrap_or(&serde_json::Map::new()).clone().get("results")
                    }
                }
            })),
        )
            .into_response()
    }

    pub async fn ask_llm_structured(
        State(state): State<AppState>,
        payload: Result<Json<serde_json::Value>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse UserQuery: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to assign task to the agent: {}", e) }),
                        routing: None
                    }),
                )
                    .into_response();
            }
        };
        // Need to get only 1 event
        let payload = payload.get("event").unwrap();
        let agents = payload.get("agent").and_then(|v| v.as_array()).unwrap();
        let agents_str = agents
            .iter()
            .map(|agent| {
                let name = agent
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Unknown");
                let description = agent
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("No description");
                let skills = agent
                    .get("skills")
                    .and_then(|v| v.as_array())
                    .map(|skills_array| {
                        skills_array
                            .iter()
                            .map(|skill| {
                                let skill_name = skill
                                    .get("name")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("Unknown skill");
                                let skill_desc = skill
                                    .get("description")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("No description");
                                let empty_map = serde_json::Map::new();
                                let skill_args = skill
                                    .get("arguments")
                                    .and_then(|v| v.as_object())
                                    .unwrap_or(&empty_map);
                                let skill_type = skill
                                    .get("type")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("No type");
                                format!(
                                    "  - {}: {}, [arguments: {:#?}, type: {}]",
                                    skill_name, skill_desc, skill_args, skill_type
                                )
                            })
                            .collect::<Vec<String>>()
                            .join("\n")
                    })
                    .unwrap_or_else(|| "  No skills available".to_string());

                format!(
                    "Agent: {}\nDescription: {}\nSkills:\n{}",
                    name, description, skills
                )
            })
            .collect::<Vec<String>>()
            .join("\n\n");

        let empty_vec = vec![];
        let history = Some(
            payload
                .get("history")
                .and_then(|v| v.as_array())
                .unwrap_or(&empty_vec)
                .to_vec(),
        );
        let question = payload
            .get("user_message")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let context = payload
            .get("context")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let session_id = payload
            .get("session")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let task = payload.get("task");
        let step_index = payload.get("step_index");

        // Default schema for skill execution if not provided
        let default_schema = json!({
            "type": "object",
            "properties": {
            "skill_id": {
                "type": "string",
                "description": "The ID of the skill to execute. Ensure this value matches one of the existing skills defined in the agent configuration."
            },
            "input_data": {
                "type": "object",
                "description": "Input parameters for the Skill",
                "properties": {
                    "arguments": {
                        "type": "string",
                        "description": "Arguments to be passed to the skill execution. Provide values that match the 'arguments' field in the skill configuration. Include all required parameters as specified in the skill's argument schema. Strictly compose this as object which will have values from 'arguments' fields.",
                        // "additionalProperties": false
                    }
                },
                "additionalProperties": false,
                "required": ["arguments"]
            },
            "reasoning": {
                "type": "string",
                "description": "Explanation of why this skill was chosen"
            }
            },
            "required": ["skill_id", "input_data", "reasoning"],
            "additionalProperties": false
        });

        let schema = payload.get("schema").cloned().unwrap_or(default_schema);

        let name = payload
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("skill_selection");

        // Enhanced context for skill selection
        let history_context = if let Some(hist) = &history {
            if !hist.is_empty() {
                format!(
                    "\n\nConversation History:\n{}",
                    serde_json::to_string_pretty(hist).unwrap_or_default()
                )
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let enhanced_context = if let Some(task_value) = task {
            format!(
                "{}{}\n\nTask to execute: {}\nSelect the appropriate skill from the available agents and provide the necessary input parameters.",
                context,
                history_context,
                serde_json::to_string_pretty(task_value).unwrap_or_default()
            )
        } else {
            format!("{}{}", context, history_context)
        };

        let llm_response = match state
            .gemini
            .structured_output(
                name.to_string(),
                question,
                &agents_str,
                &enhanced_context,
                schema,
            )
            .await
        {
            Ok(response) => response,
            Err(e) => {
                error!("LLM structured output error: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({"error": format!("Failed to get structured output: {}", e)}),
                        routing: None,
                    }),
                )
                    .into_response();
            }
        };

        // Check if the LLM response contains skill execution information
        let has_skill_info = llm_response.get("skill_id").is_some();

        if has_skill_info {
            // Response contains skill execution info - route to Kriya for execution
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "data": {
                        "session": session_id,
                        "skill_id": llm_response.get("skill_id"),
                        "input_data": llm_response.get("input_data"),
                        "context": {
                            "user_message": question,
                            "task": task,
                            "step_index": step_index,
                            "reasoning": llm_response.get("reasoning")
                        }
                    },
                    "routing": {
                        "events": [{
                            "event_key": "ExecuteSkill",
                            "topics": ["kriya"],
                            "condition": "skill_selected"
                        }]
                    }
                })),
            )
                .into_response()
        } else {
            // Response is a general structured output
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "data": {
                        "userMessage": question,
                        "agentResponse": llm_response,
                        "session": session_id,
                        "requiresSkillExecution": false
                    }
                })),
            )
                .into_response()
        }
    }

    pub async fn extract_content_from_file(
        State(state): State<AppState>,
        payload: Result<
            Json<FileContentExtractionRequest>,
            axum::extract::rejection::JsonRejection,
        >,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse FileContentExtractionRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({
                        "data": null,
                        "error": format!("Failed to parse request: {}", e)
                    })),
                )
                    .into_response();
            }
        };

        let mut results = Vec::new();
        let mut overall_status = StatusCode::OK;

        for file_item in payload.files {
            // Validate outputType and structuredJson
            if file_item.output_type == "application/json" && file_item.structured_json.is_empty() {
                error!(
                    "structuredJson is required when outputType is application/json for file: {}",
                    file_item.file_name
                );
                let error_result = utils::FileExtractionResponse {
                    timestamp: chrono::Utc::now().to_rfc3339(),
                    extracted_data: None,
                    status_code: 400,
                    status_message: format!(
                        "structuredJson is required when outputType is application/json for file: {}",
                        file_item.file_name
                    ),
                    file_name: file_item.file_name,
                    mime_type: file_item.mime_type,
                };
                results.push(error_result);
                overall_status = StatusCode::BAD_REQUEST;
                continue;
            }

            // Convert FileContentItem to Attachment format
            let mime_type = match file_item.mime_type.as_str() {
                "pdf" => utils::MimeType::Pdf,
                "docx" => utils::MimeType::Docx,
                "doc" => utils::MimeType::Doc,
                "ppt" => utils::MimeType::Ppt,
                "pptx" => utils::MimeType::Pptx,
                _ => {
                    error!("Unsupported mime type: {}", file_item.mime_type);
                    let error_result = utils::FileExtractionResponse {
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        extracted_data: None,
                        status_code: 400,
                        status_message: format!("Unsupported mime type: {}", file_item.mime_type),
                        file_name: file_item.file_name,
                        mime_type: file_item.mime_type,
                    };
                    results.push(error_result);
                    overall_status = StatusCode::BAD_REQUEST;
                    continue;
                }
            };

            let attachment = utils::Attachment {
                file_name: file_item.file_name.clone(),
                mime_type,
                content: file_item.content.clone(),
                output_type: file_item.output_type.clone(),
                structured_json: file_item.structured_json.clone(),
            };

            // Handle different output types
            let result = match file_item.output_type.as_str() {
                "application/json" => {
                    // For JSON output, use structured_output function
                    let extraction_result = utils::extract_content_from_attachments(
                        vec![attachment],
                        state.gemini.clone(),
                    )
                    .await;

                    match extraction_result.structured_data {
                        Some(data) => utils::FileExtractionResponse {
                            timestamp: chrono::Utc::now().to_rfc3339(),
                            extracted_data: Some(data),
                            status_code: 200,
                            status_message: "Success".to_string(),
                            file_name: file_item.file_name,
                            mime_type: file_item.mime_type,
                        },
                        None => utils::FileExtractionResponse {
                            timestamp: chrono::Utc::now().to_rfc3339(),
                            extracted_data: None,
                            status_code: 500,
                            status_message: "Failed to extract structured data".to_string(),
                            file_name: file_item.file_name,
                            mime_type: file_item.mime_type,
                        },
                    }
                }
                "text/plain" => {
                    // For text output, just extract content without structured_output
                    let extracted_content = match file_item.mime_type.as_str() {
                        "pdf" => match utils::extract_pdf_content(&file_item.content).await {
                            Ok(content) => content,
                            Err(err) => {
                                error!(
                                    "Failed to extract PDF content from {}: {}",
                                    file_item.file_name, err
                                );
                                // Return error response for this file and continue
                                let error_result = utils::FileExtractionResponse {
                                    timestamp: chrono::Utc::now().to_rfc3339(),
                                    extracted_data: None,
                                    status_code: 500,
                                    status_message: format!(
                                        "Failed to extract PDF content: {}",
                                        err
                                    ),
                                    file_name: file_item.file_name.clone(),
                                    mime_type: file_item.mime_type.clone(),
                                };
                                results.push(error_result);
                                overall_status = StatusCode::INTERNAL_SERVER_ERROR;
                                continue;
                            }
                        },
                        "docx" => match utils::extract_docx_content(&file_item.content).await {
                            Ok(content) => content,
                            Err(err) => {
                                error!(
                                    "Failed to extract DOCX content from {}: {}",
                                    file_item.file_name, err
                                );
                                // Return error response for this file and continue
                                let error_result = utils::FileExtractionResponse {
                                    timestamp: chrono::Utc::now().to_rfc3339(),
                                    extracted_data: None,
                                    status_code: 500,
                                    status_message: format!(
                                        "Failed to extract DOCX content: {}",
                                        err
                                    ),
                                    file_name: file_item.file_name.clone(),
                                    mime_type: file_item.mime_type.clone(),
                                };
                                results.push(error_result);
                                overall_status = StatusCode::INTERNAL_SERVER_ERROR;
                                continue;
                            }
                        },
                        "doc" => match utils::extract_doc_content(&file_item.content).await {
                            Ok(content) => content,
                            Err(err) => {
                                error!(
                                    "Failed to extract DOC content from {}: {}",
                                    file_item.file_name, err
                                );
                                // Return error response for this file and continue
                                let error_result = utils::FileExtractionResponse {
                                    timestamp: chrono::Utc::now().to_rfc3339(),
                                    extracted_data: None,
                                    status_code: 500,
                                    status_message: format!(
                                        "Failed to extract DOC content: {}",
                                        err
                                    ),
                                    file_name: file_item.file_name.clone(),
                                    mime_type: file_item.mime_type.clone(),
                                };
                                results.push(error_result);
                                overall_status = StatusCode::INTERNAL_SERVER_ERROR;
                                continue;
                            }
                        },
                        "ppt" => match utils::extract_ppt_content(&file_item.content).await {
                            Ok(content) => content,
                            Err(err) => {
                                error!(
                                    "Failed to extract PPT content from {}: {}",
                                    file_item.file_name, err
                                );
                                // Return error response for this file and continue
                                let error_result = utils::FileExtractionResponse {
                                    timestamp: chrono::Utc::now().to_rfc3339(),
                                    extracted_data: None,
                                    status_code: 500,
                                    status_message: format!(
                                        "Failed to extract PPT content: {}",
                                        err
                                    ),
                                    file_name: file_item.file_name.clone(),
                                    mime_type: file_item.mime_type.clone(),
                                };
                                results.push(error_result);
                                overall_status = StatusCode::INTERNAL_SERVER_ERROR;
                                continue;
                            }
                        },
                        "pptx" => match utils::extract_pptx_content(&file_item.content).await {
                            Ok(content) => content,
                            Err(err) => {
                                error!(
                                    "Failed to extract PPTX content from {}: {}",
                                    file_item.file_name, err
                                );
                                // Return error response for this file and continue
                                let error_result = utils::FileExtractionResponse {
                                    timestamp: chrono::Utc::now().to_rfc3339(),
                                    extracted_data: None,
                                    status_code: 500,
                                    status_message: format!(
                                        "Failed to extract PPTX content: {}",
                                        err
                                    ),
                                    file_name: file_item.file_name.clone(),
                                    mime_type: file_item.mime_type.clone(),
                                };
                                results.push(error_result);
                                overall_status = StatusCode::INTERNAL_SERVER_ERROR;
                                continue;
                            }
                        },
                        _ => {
                            error!(
                                "Unsupported mime type for text extraction: {}",
                                file_item.mime_type
                            );
                            // Return error response for this file and continue
                            let error_result = utils::FileExtractionResponse {
                                timestamp: chrono::Utc::now().to_rfc3339(),
                                extracted_data: None,
                                status_code: 400,
                                status_message: format!(
                                    "Unsupported mime type for text extraction: {}",
                                    file_item.mime_type
                                ),
                                file_name: file_item.file_name.clone(),
                                mime_type: file_item.mime_type.clone(),
                            };
                            results.push(error_result);
                            overall_status = StatusCode::BAD_REQUEST;
                            continue;
                        }
                    };

                    // Return extracted content as JSON value
                    utils::FileExtractionResponse {
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        extracted_data: Some(serde_json::json!({
                            "content": extracted_content
                        })),
                        status_code: 200,
                        status_message: "Success".to_string(),
                        file_name: file_item.file_name,
                        mime_type: file_item.mime_type,
                    }
                }
                _ => {
                    error!("Unsupported output type: {}", file_item.output_type);
                    utils::FileExtractionResponse {
                        timestamp: chrono::Utc::now().to_rfc3339(),
                        extracted_data: None,
                        status_code: 400,
                        status_message: format!(
                            "Unsupported output type: {}. Supported types are 'application/json' and 'text/plain'",
                            file_item.output_type
                        ),
                        file_name: file_item.file_name,
                        mime_type: file_item.mime_type,
                    }
                }
            };

            // Update overall status if there's an error
            if result.status_code != 200 {
                overall_status = match result.status_code {
                    400 => StatusCode::BAD_REQUEST,
                    500 => StatusCode::INTERNAL_SERVER_ERROR,
                    _ => StatusCode::INTERNAL_SERVER_ERROR,
                };
            }

            results.push(result);
        }

        let successful_count = results.iter().filter(|r| r.status_code == 200).count();
        let failed_count = results.len() - successful_count;
        let overall_status_message = if failed_count == 0 {
            "All files processed successfully".to_string()
        } else if successful_count == 0 {
            "All files failed to process".to_string()
        } else {
            format!(
                "{} files processed successfully, {} failed",
                successful_count, failed_count
            )
        };

        let response = utils::BatchExtractionResponse {
            timestamp: Utc::now().to_rfc3339(),
            results: results.clone(),
            total_files: results.len(),
            successful_extractions: successful_count,
            failed_extractions: failed_count,
            overall_status: overall_status_message,
        };

        (
            overall_status,
            Json(serde_json::json!({
                "data": response
            })),
        )
            .into_response()
    }

    pub async fn voice_text(
        State(state): State<AppState>,
        payload: Result<Json<VoiceToTextRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse VoiceToTextRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({
                        "data": null,
                        "error": format!("Failed to parse request: {}", e)
                    })),
                )
                    .into_response();
            }
        };

        let audio_content = payload.audio.clone();

        if audio_content.is_empty() {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "data": null,
                    "error": "Audio content cannot be empty".to_string()
                })),
            )
                .into_response();
        }

        // Call LLM to convert voice input to text
        let llm_response = state
            .gemini
            .voice_to_text(audio_content)
            .await
            .unwrap_or_else(|e| e.to_string());

        (
            StatusCode::OK,
            Json(serde_json::json!({
                "data": {
                    "transcription": serde_json::from_str::<serde_json::Value>(&llm_response).unwrap_or_default()
                }
            })),
        )
            .into_response()
    }
    pub async fn generate_embedding(
        State(state): State<AppState>,
        payload: Result<Json<GetEmbeddingRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        info!("Received get_embedding request");

        // Validate payload
        let embedding_request = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse GetEmbeddingRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: json!({"error": format!("Failed to parse body: {}", e)}),
                        routing: None,
                    }),
                );
            }
        };

        // Text chunking parameters
        let chunk_size = embedding_request.chunk_size;
        let overlap = embedding_request.overlap;
        let text = &embedding_request.content;
        let file_name = embedding_request
            .metadata
            .as_object()
            .and_then(|obj| obj.get("fileName"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown_file");

        // Create chunks
        let chunks = Self::create_text_chunks(text, chunk_size, overlap, Some(embedding_request.metadata.clone()));
        info!(
            "Created {} chunks from text, -- {}",
            chunks.len(),
            file_name
        );

        // Generate embeddings for each chunk using LLM
        let mut embeddings_data = Vec::new();

        for chunk in chunks {
            // Use LLM's get_embedding function
            let embedding = match state
                .gemini
                .get_embedding(&chunk.text, "gemini-embedding-001", 1536)
                .await
            {
                Ok(emb) => emb,
                Err(e) => {
                    error!(
                        "Failed to generate embedding for chunk {}: {}",
                        chunk.chunk_id, e
                    );
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(PayloadResponse {
                            data: json!({"error": format!("Failed to generate embedding: {}", e)}),
                            routing: None,
                        }),
                    );
                }
            };

            info!("Generated embeddings for {:?} chunks", embedding);
            embeddings_data.push(EmbeddingData {
                payload: chunk,
                vector: embedding,
            });
        }
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!({
                    "vectors": embeddings_data,
                    "collectionName": embedding_request.collection_name.clone(),
                }),
                routing: None,
            }),
        )
    }

    pub async fn gemini_multimedia_structured_output(
        State(state): State<AppState>,
        payload: Result<
            Json<MultimediaStructuredOutputRequest>,
            axum::extract::rejection::JsonRejection,
        >,
    ) -> impl IntoResponse {
        info!("Received Gemini Multimedia Structured Output request");

        let input_data = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse MultimediaStructuredOutputRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: json!({"error": format!("Failed to parse body: {}", e)}),
                        routing: None,
                    }),
                );
            }
        };

        info!("Processing {} multimedia items", input_data.multimedia_data.len());
        
        // Convert MultimediaItem to tuple format
        let multimedia_tuples: Vec<(String, String)> = input_data.multimedia_data
            .into_iter()
            .map(|item| (item.base64_data, item.mime_type))
            .collect();
        
        match state.gemini.multimedia_structured_output(
            &input_data.prompt,
            multimedia_tuples,
            input_data.schema,
        ).await {
            Ok(result) => {
                info!("Multimedia structured output successful");
                (
                    StatusCode::OK,
                    Json(PayloadResponse {
                        data: result,
                        routing: None,
                    }),
                )
            }
            Err(e) => {
                error!("Multimedia structured output failed: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({"error": format!("Multimedia analysis failed: {}", e)}),
                        routing: None,
                    }),
                )
            }
        }
    }

    pub async fn openai_multimedia_structured_output(
        State(state): State<AppState>,
        payload: Result<
            Json<MultimediaStructuredOutputRequest>,
            axum::extract::rejection::JsonRejection,
        >,
    ) -> impl IntoResponse {
        info!("Received OpenAI Multimedia Structured Output request");

        let input_data = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse MultimediaStructuredOutputRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: json!({"error": format!("Failed to parse body: {}", e)}),
                        routing: None,
                    }),
                );
            }
        };

        info!("Processing {} multimedia items with OpenAI", input_data.multimedia_data.len());
        
        // Convert MultimediaItem to tuple format
        let multimedia_tuples: Vec<(String, String)> = input_data.multimedia_data
            .into_iter()
            .map(|item| (item.base64_data, item.mime_type))
            .collect();
        
        match state.llm.multimedia_structured_output(
            &input_data.prompt,
            multimedia_tuples,
            input_data.schema,
        ).await {
            Ok(result) => {
                info!("OpenAI multimedia structured output successful");
                (
                    StatusCode::OK,
                    Json(PayloadResponse {
                        data: result,
                        routing: None,
                    }),
                )
            }
            Err(e) => {
                error!("OpenAI multimedia structured output failed: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({"error": format!("OpenAI multimedia analysis failed: {}", e)}),
                        routing: None,
                    }),
                )
            }
        }
    }

    fn create_text_chunks(
        text: &str,
        chunk_size: usize,
        overlap: usize,
        meta_data: Option<serde_json::Value>,
    ) -> Vec<TextChunk> {
        let mut chunks = Vec::new();
        let text_chars: Vec<char> = text.chars().collect();
        let text_len = text_chars.len();

        // Extract file_name from meta_data JSON and prepare metadata
        let file_name = meta_data
            .as_ref()
            .and_then(|m| m.get("file_name"))
            .and_then(|f| f.as_str())
            .unwrap_or("unknown_file")
            .to_string();

        // Use the full metadata or create empty object if None
        let metadata = meta_data.unwrap_or_else(|| serde_json::json!({}));

        if text_len <= chunk_size {
            // If text is smaller than chunk size, return as single chunk
            chunks.push(TextChunk {
                chunk_id: 0,
                text: text.to_string(),
                start_index: 0,
                end_index: text_len,
                file_name: file_name.clone(),
                metadata: metadata.clone(),
            });
            return chunks;
        }

        let mut start = 0;
        let mut chunk_id = 0;

        while start < text_len {
            let end = std::cmp::min(start + chunk_size, text_len);

            // Extract chunk text
            let chunk_text: String = text_chars[start..end].iter().collect();

            chunks.push(TextChunk {
                chunk_id,
                text: chunk_text,
                start_index: start,
                end_index: end,
                file_name: file_name.clone(),
                metadata: metadata.clone(),
            });

            // Move start position for next chunk, considering overlap
            start = if end == text_len {
                break;
            } else {
                std::cmp::max(start + 1, end - overlap)
            };
            chunk_id += 1;
        }

        chunks
    }
}
