use axum::{
    extract::{Json, Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use rusty_v8::Integer;
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value, json};
use std::collections::HashMap;

use crate::{
    a2a::{
        protocol::{AgentCapabilities, AgentCard, AgentProvider, AgentSkill},
        server::AppState,
    },
    mcp::mcp_client,
    utils::{ExecutionStateUtils, RedisUtils, ResponseUtils, SkillExecutionHandler, SkillUtils},
};
use redis::cmd;
use rust_mcp_sdk::schema::CallToolRequestParams;
use tracing::{error, info};

#[derive(Serialize, Deserialize)]
pub struct AgentStepsRequest {
    #[serde(rename = "agentResponse")]
    pub agent_response: AgentTask,
    pub agents: Vec<AgentObject>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<History>>,
    pub session: String,
    #[serde(rename = "userMessage")]
    pub user_message: String,
}

#[derive(Serialize, Deserialize)]
pub struct AgentObject {
    pub name: String,
    pub description: String,
    pub slug: String,
    pub version: String,
    pub skills: Vec<Skills>,
}

#[derive(Serialize, Deserialize)]
pub struct Skills {
    pub name: String,
    pub description: String,
    pub version: String,
    pub r#type: SkillType,
    pub code: Option<String>,
    #[serde(rename = "remoteUrl")]
    pub remote_url: Option<String>,
    pub arguments: Option<Value>,
}

#[derive(Serialize, Deserialize)]
pub enum SkillType {
    JS,
    MCP,
}

#[derive(Serialize, Deserialize)]
pub struct History {
    #[serde(rename = "userMessage")]
    user_message: String,
    #[serde(rename = "agentResponse")]
    agent_response: String,
}

#[derive(Serialize, Deserialize)]
pub struct AgentTask {
    notes: String,
    tasks: Vec<Task>,
}

#[derive(Serialize, Deserialize)]
pub struct Task {
    assigned_agent: String,
    description: String,
    reason: String,
    step: String,
}

#[derive(Serialize, Deserialize)]
pub struct McpRequest {
    pub url: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

#[derive(Serialize, Deserialize)]
pub struct ExecuteSkillRequest {
    pub session: String,
    pub skill_id: String,
    pub input_data: Option<serde_json::Value>,
    pub context: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize)]
pub struct CreateAgentRequest {
    pub name: String,
    pub description: String,
    pub slug: String,
    #[serde(rename = "systemInstructions")]
    pub system_instructions: Vec<String>,
    pub version: String,
    pub skills: Vec<String>,
    pub icon: Option<String>,
    #[serde(default)]
    pub is_public: bool,
    #[serde(default)]
    pub roles: Vec<String>,
    #[serde(rename = "createdBy")]
    pub created_by: String,
    #[serde(rename = "managedBy")]
    pub managed_by: Vec<String>,
    pub admins: Vec<AdminRequest>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AdminRequest {
    pub id: String,
    pub email: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CreateHITLRequest {
    pub name: String,
    pub slug: String,
    pub config: serde_json::Value,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CreateSkillRequest {
    pub name: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub examples: Option<Vec<String>>,
    #[serde(rename = "systemInstructions")]
    pub system_instructions: Vec<String>,
    pub input_modes: Vec<String>,
    pub output_modes: Vec<String>,
    pub version: String,
    #[serde(rename = "type")]
    pub r#type: AgentType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    pub arguments: Option<serde_json::Value>,
    #[serde(rename = "createdBy")]
    pub created_by: String,
    #[serde(rename = "managedBy")]
    pub managed_by: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "UPPERCASE")]
pub enum AgentType {
    MCP,
    JS,
}

#[derive(Serialize)]
pub struct PayloadResponse {
    pub data: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routing: Option<serde_json::Value>,
}

// GraphQL structures for status values query
#[derive(Serialize, Deserialize, Debug)]
pub struct StatusValuesQueryRequest {
    pub query: String,
    pub variables: serde_json::Value,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct StatusValuesQueryResponse {
    pub data: Option<StatusValuesQueryData>,
    pub errors: Option<Vec<GraphQLError>>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct StatusValuesQueryData {
    #[serde(rename = "listRolesConfigStatusValues")]
    pub list_roles_config_status_values: Option<StatusValuesListResponse>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct StatusValuesListResponse {
    pub docs: Vec<StatusValueDoc>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct StatusValueDoc {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub value_type: String,
    pub value: String,
}

// GraphQL error structure
#[derive(Serialize, Deserialize, Debug)]
pub struct GraphQLError {
    pub message: String,
    pub locations: Option<Vec<GraphQLErrorLocation>>,
    pub path: Option<Vec<serde_json::Value>>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct GraphQLErrorLocation {
    pub line: i32,
    pub column: i32,
}

// GraphQL structures for ListRoles query
#[derive(Serialize, Deserialize, Debug)]
pub struct ListRolesQueryRequest {
    pub query: String,
    pub variables: ListRolesQueryVariables,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ListRolesQueryVariables {
    #[serde(rename = "where")]
    pub where_clause: Option<WhereRoleInput>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct WhereRoleInput {
    #[serde(rename = "userId")]
    pub user_id: Option<UserIdFilter>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct UserIdFilter {
    #[serde(rename = "is")]
    pub is_value: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ListRolesQueryResponse {
    pub data: Option<ListRolesQueryData>,
    pub errors: Option<Vec<GraphQLError>>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ListRolesQueryData {
    #[serde(rename = "listRoles")]
    pub list_roles: Option<ListRolesResponse>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct ListRolesResponse {
    pub docs: Vec<RoleDoc>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct RoleDoc {
    pub id: String,
    #[serde(rename = "roleAttributeConfigId")]
    pub role_attribute_config_id: Option<RoleAttributeConfig>,
    #[serde(rename = "appId")]
    pub app_id: Option<AppConfig>,
    pub value: Option<RoleValue>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct RoleAttributeConfig {
    pub id: String,
    pub slug: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct AppConfig {
    pub id: String,
    pub slug: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct RoleValue {
    pub id: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CreateAgentAccessRequest {
    pub slug: String,
    pub user: String,
}

// GraphQL structures for GetRoleConfig query
#[derive(Serialize, Deserialize, Debug)]
pub struct GetRoleConfigQueryRequest {
    pub query: String,
    pub variables: GetRoleConfigQueryVariables,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct GetRoleConfigQueryVariables {
    #[serde(rename = "where")]
    pub where_clause: WhereGetRoleConfigInput,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct WhereGetRoleConfigInput {
    pub slug: Option<SlugFilter>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct SlugFilter {
    #[serde(rename = "is")]
    pub is_value: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct GetRoleConfigQueryResponse {
    pub data: Option<GetRoleConfigQueryData>,
    pub errors: Option<Vec<GraphQLError>>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct GetRoleConfigQueryData {
    #[serde(rename = "getRoleConfig")]
    pub get_role_config: Option<RoleConfigData>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct RoleConfigData {
    pub id: String,
    #[serde(rename = "appId")]
    pub app_id: AppConfig,
    #[serde(rename = "defaultValue")]
    pub default_value: RoleValue,
}

// GraphQL structures for CreateRole mutation
#[derive(Serialize, Deserialize, Debug)]
pub struct CreateRoleMutationRequest {
    pub query: String,
    pub variables: CreateRoleMutationVariables,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CreateRoleMutationVariables {
    pub input: RoleInput,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct RoleInput {
    #[serde(rename = "userId")]
    pub user_id: String,
    #[serde(rename = "updatedBy")]
    pub updated_by: String,
    #[serde(rename = "roleAttributeConfigId")]
    pub role_attribute_config_id: String,
    #[serde(rename = "value")]
    pub role_status_value_id: String,
    #[serde(rename = "appId")]
    pub app: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CreateRoleMutationResponse {
    pub data: Option<CreateRoleMutationData>,
    pub errors: Option<Vec<GraphQLError>>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CreateRoleMutationData {
    #[serde(rename = "createRole")]
    pub create_role: Option<CreatedRole>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CreatedRole {
    pub id: String,
}

pub struct Routes;

impl Routes {
    pub async fn validate_create_agent(
        payload: Result<Json<CreateAgentRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse CreateAgentRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error":format!("Failed to parse body {}", e) }),
                        routing: None,
                    }),
                );
            }
        };
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!({
                    "collectionName": "agentConfig",
                    "payload":payload
                }),
                routing: None,
            }),
        )
    }
    pub async fn validate_create_tool(
        payload: Result<Json<CreateSkillRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse CreateSkillRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error":format!("Failed to parse body {}", e) }),
                        routing: None,
                    }),
                );
            }
        };
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!({
                    "collectionName": "skillConfig",
                    "payload":payload
                }),
                routing: None,
            }),
        )
    }
    pub async fn get_agent_card(
        State(state): State<AppState>,
        Path(agent_slug): Path<String>,
        Query(query_params): Query<HashMap<String, String>>,
    ) -> impl IntoResponse {
        let slug = agent_slug;
        info!("{:#?} - here is the slug", slug);
        info!("{:#?} - here are the query params", query_params);
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!({
                   "documentQueries": [
                        {
                            "collectionName": "agentConfig",
                            "query": {
                                "slug": slug
                            },
                            "options": {
                                "populate": [{ "path": "skills", "from": "skillConfig"}]
                            }
                        }
                   ]
                }),
                routing: None,
            }),
        )
    }

    pub async fn structure_agent_card(
        payload: Result<Json<serde_json::Value>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let Ok(Json(value)) = payload else {
            return (
                StatusCode::BAD_REQUEST,
                Json(PayloadResponse {
                    data: json!({"error": "Invalid JSON payload"}),
                    routing: None,
                }),
            );
        };

        // Drill into outer array
        let Some(agent_list) = value
            .as_array()
            .and_then(|arr| arr.get(0).and_then(|a| a.as_array()))
        else {
            return (
                StatusCode::BAD_REQUEST,
                Json(PayloadResponse {
                    data: json!({"error": "Expected array inside array"}),
                    routing: None,
                }),
            );
        };

        let mut cards: Vec<AgentCard> = Vec::new();

        for agent in agent_list {
            let name = agent
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Unnamed Agent")
                .to_string();
            let description = agent
                .get("description")
                .and_then(Value::as_str)
                .map(|s| s.to_string());
            let version = agent
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or("1.0.0")
                .to_string();
            let slug = agent
                .get("slug")
                .and_then(Value::as_str)
                .unwrap_or("agent")
                .to_string();

            let skills_json = agent
                .get("skills")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            let skills: Vec<AgentSkill> = skills_json
                .into_iter()
                .filter_map(|skill| {
                    Some(AgentSkill {
                        id: skill.get("_id")?.get("$oid")?.as_str()?.to_string(),
                        name: skill.get("name")?.as_str()?.to_string(),
                        description: skill
                            .get("description")
                            .and_then(|v| v.as_str().map(|s| s.to_string())),
                        tags: skill.get("tags").and_then(|v| {
                            v.as_array().map(|arr| {
                                arr.iter()
                                    .filter_map(|s| s.as_str().map(|s| s.to_string()))
                                    .collect()
                            })
                        }),
                        examples: skill.get("examples").and_then(|v| {
                            v.as_array().map(|arr| {
                                arr.iter()
                                    .filter_map(|s| s.as_str().map(|s| s.to_string()))
                                    .collect()
                            })
                        }),
                        input_modes: skill.get("input_modes").and_then(|v| {
                            v.as_array().map(|arr| {
                                arr.iter()
                                    .filter_map(|s| s.as_str().map(|s| s.to_string()))
                                    .collect()
                            })
                        }),
                        output_modes: skill.get("output_modes").and_then(|v| {
                            v.as_array().map(|arr| {
                                arr.iter()
                                    .filter_map(|s| s.as_str().map(|s| s.to_string()))
                                    .collect()
                            })
                        }),
                    })
                })
                .collect();

            let card = AgentCard {
                name,
                description,
                url: format!(
                    "{}/agents/{}",
                    std::env::var("SERVER_URL").unwrap_or("https://ai.resmed.com".to_string()),
                    slug
                ),
                provider: Some(AgentProvider {
                    organization: "Resmed".to_string(),
                    url: Some(String::from("https://resmed.com")),
                }),
                version,
                documentation_url: None,
                capabilities: AgentCapabilities {
                    streaming: Some(false),
                    push_notifications: Some(false),
                    state_transition_history: Some(false),
                },
                authentication: None,
                default_input_modes: None,
                default_output_modes: None,
                skills,
            };

            cards.push(card);
        }

        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!(cards[0]),
                routing: None,
            }),
        )
    }

    pub async fn execute_steps(
        State(state): State<AppState>,
        payload: Result<Json<AgentStepsRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        // Validate payload
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse AgentStepsRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: json!({ "error": format!("Failed to parse body: {}", e) }),
                        routing: None,
                    }),
                );
            }
        };

        // Compose Redis key for this session
        let redis_key = format!("kriya:session:{}", payload.session);

        // Prepare execution state to store in Redis
        let execution_state = json!({
            "session": payload.session,
            "user_message": payload.user_message,
            "history": payload.history,
            "agent_response": payload.agent_response,
            "agents": payload.agents,
            "status": "pending",
            "tasks": payload.agent_response.tasks,
            "results": [],
        });

        // Store execution state in Redis with TTL (1 hour)
        let mut conn = match state.redis.get().await {
            Ok(conn) => conn,
            Err(e) => {
                error!("Failed to get Redis connection: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({ "error": "Failed to connect to Redis" }),
                        routing: None,
                    }),
                );
            }
        };

        let execution_state_str = match serde_json::to_string(&execution_state) {
            Ok(state_str) => state_str,
            Err(e) => {
                error!("Failed to serialize execution state: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({ "error": "Failed to serialize execution state" }),
                        routing: None,
                    }),
                );
            }
        };

        if let Err(e) = cmd("SET")
            .arg(&redis_key)
            .arg(execution_state_str)
            .query_async::<()>(&mut conn)
            .await
        {
            error!("Failed to store execution state in Redis: {}", e);
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(PayloadResponse {
                    data: json!({ "error": "Failed to store execution state" }),
                    routing: None,
                }),
            );
        }

        // Prepare tasks for LLM (Prajna) - send each task for structuring
        // We'll return a response that Anucha can route to Prajna for each task
        let tasks = &payload.agent_response.tasks;
        let mut llm_events = Vec::new();

        for (idx, task) in tasks.iter().enumerate() {
            llm_events.push(json!({
                "eventType": "AskLLM",
                "session": payload.session,
                "step_index": idx,
                "task": task,
                "user_message": payload.user_message,
                "history": payload.history,
                "agent": payload.agents,
                // Optionally: include schema or context for Prajna
            }));
        }

        // Check if tasks is empty
        let first_task = match tasks.first() {
            Some(task) => task,
            None => {
                error!("No tasks found in agent response");
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: json!({ "error": "No tasks found in agent response" }),
                        routing: None,
                    }),
                );
            }
        };

        // Respond with events for Anucha to route to Prajna
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!({
                    "event": json!({
                        "session": payload.session,
                        "task": first_task,
                        "user_message": payload.user_message,
                        "history": payload.history,
                        "agent": payload.agents,
                    }),
                    "redis_key": redis_key,
                    "status": "pending",
                }),
                routing: None,
            }),
        )
    }

    pub async fn execute_skill(
        State(state): State<AppState>,
        Query(query_params): Query<HashMap<String, String>>,
        payload: Result<Json<ExecuteSkillRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        // Validate payload
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse ExecuteSkillRequest: {}", e);
                return ResponseUtils::error_response(
                    StatusCode::BAD_REQUEST,
                    &format!("Failed to parse body: {}", e),
                );
            }
        };

        // Get Redis connection and execution state
        let mut conn = match RedisUtils::get_connection(&state).await {
            Ok(conn) => conn,
            Err(e) => {
                error!("Failed to get Redis connection: {}", e);
                return ResponseUtils::error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to connect to Redis",
                );
            }
        };

        let mut execution_state =
            match RedisUtils::get_execution_state(&mut conn, &payload.session).await {
                Ok(state) => state,
                Err(e) => {
                    error!("{}", e);
                    return ResponseUtils::error_response(
                        StatusCode::NOT_FOUND,
                        "Session not found or expired",
                    );
                }
            };

        // Get next task and find skill
        let next_task = match ExecutionStateUtils::get_next_task(&execution_state) {
            Some(task) => task,
            None => {
                return ResponseUtils::error_response(
                    StatusCode::BAD_REQUEST,
                    "No next task available",
                );
            }
        };

        let assigned_agent = next_task
            .get("assigned_agent")
            .and_then(|a| a.as_str())
            .unwrap_or("");

        let skill =
            match SkillUtils::find_skill_by_id(&execution_state, &payload.skill_id, assigned_agent)
            {
                Some(skill) => skill,
                None => {
                    error!("Skill with ID {} not found in session", payload.skill_id);
                    return ResponseUtils::error_response(
                        StatusCode::NOT_FOUND,
                        &format!("Skill with ID {} not found", payload.skill_id),
                    );
                }
            };

        info!("Skill details {:?}", skill);

        // Handle MCP skills
        if SkillUtils::is_mcp_skill(&skill) {
            return SkillExecutionHandler::handle_mcp_skill(
                &mut conn,
                &mut execution_state,
                &payload,
                &skill,
            )
            .await;
        }

        // Handle JavaScript skills
        SkillExecutionHandler::handle_js_skill(
            &mut conn,
            &mut execution_state,
            &payload,
            &skill,
            query_params
                .get("session")
                .unwrap_or(&"".to_string())
                .to_string(),
        )
        .await
    }

    pub async fn mcp_client(
        payload: Result<Json<McpRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse UserQuery: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to assign task to the agent: {}", e) }),
                    routing: None,
                    }),
                )
                    .into_response();
            }
        };
        let arguments = match payload.arguments.as_object() {
            Some(obj) => obj.clone(),
            None => {
                error!("Invalid arguments format - expected object");
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": "Invalid arguments format - expected object" }),
                        routing: None,
                    }),
                )
                    .into_response();
            }
        };
        let tool_req = CallToolRequestParams {
            name: payload.name.clone(),
            arguments: Some(arguments),
        };
        let llm_response = mcp_client(payload.url.clone(), tool_req.clone())
            .await
            .unwrap_or_else(|e| e.to_string());

        (
            StatusCode::OK,
            Json(serde_json::json!({
                "data": {
                    "toolRequested": &payload.name,
                    "agentResponse": llm_response,
                    "requiresSkillExecution": true
                }
            })),
        )
            .into_response()
    }

    pub async fn validate_create_hitl(
        payload: Result<Json<CreateHITLRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        info!("Validating HITL creation request {:#?}", payload);
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse HITL request: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to parse body {}", e) }),
                        routing: None,
                    }),
                );
            }
        };
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!({
                    "collectionName": "hitlConfig",
                    "payload": payload
                }),
                routing: None,
            }),
        )
    }

    pub async fn get_status_value() -> impl IntoResponse {
        info!("Getting status values from GraphQL");

        // Read environment variables
        let roc_backend_url = std::env::var("ROC_BACKEND_URL")
            .unwrap_or_else(|_| "https://b2baccounts.resmed.com/graphql".to_string());
        let roc_auth_key = std::env::var("ROC_AUTH_KEY").unwrap_or_else(|_| "ROC TEST".to_string());

        info!("Using ROC_BACKEND_URL: {}", roc_backend_url);
        let auth_key_display = if roc_auth_key.is_empty() {
            "EMPTY".to_string()
        } else {
            format!(
                "{}...{}",
                &roc_auth_key[..10.min(roc_auth_key.len())],
                if roc_auth_key.len() > 10 {
                    &roc_auth_key[roc_auth_key.len() - 4..]
                } else {
                    ""
                }
            )
        };
        info!("Using ROC_AUTH_KEY: {}", auth_key_display);

        let client = reqwest::Client::new();

        // GraphQL query to get status values
        let query_request = StatusValuesQueryRequest {
            query: r#"query Docs {
                listRolesConfigStatusValues {
                    docs {
                    id
                    label
                    type
                    value
                    }
                }
                }"#
            .to_string(),
            variables: serde_json::json!({}),
        };

        info!(
            "Making GraphQL request for status values: {:?}",
            query_request
        );

        let response = match client
            .post(&roc_backend_url)
            .header("Authorization", &roc_auth_key)
            .header("Content-Type", "application/json")
            .json(&query_request)
            .send()
            .await
        {
            Ok(response) => {
                let status = response.status();
                info!("GraphQL status values response status: {}", status);

                match response.text().await {
                    Ok(response_text) => {
                        info!("GraphQL status values raw response: {}", response_text);
                        match serde_json::from_str::<StatusValuesQueryResponse>(&response_text) {
                            Ok(data) => {
                                // Check for GraphQL errors
                                if let Some(errors) = &data.errors {
                                    error!(
                                        "GraphQL status values query returned errors: {:?}",
                                        errors
                                    );
                                    return (
                                        StatusCode::BAD_REQUEST,
                                        Json(PayloadResponse {
                                            data: serde_json::json!({
                                                "error": "GraphQL status values query errors",
                                                "graphql_errors": errors
                                            }),
                                            routing: None,
                                        }),
                                    );
                                }

                                // Return the successful response
                                (
                                    StatusCode::OK,
                                    Json(PayloadResponse {
                                        data: serde_json::json!({
                                            "statusValues": data.data
                                        }),
                                        routing: None,
                                    }),
                                )
                            }
                            Err(e) => {
                                error!(
                                    "Failed to parse GraphQL status values response: {} | Response: {}",
                                    e, response_text
                                );
                                (
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    Json(PayloadResponse {
                                        data: serde_json::json!({
                                            "error": format!("Failed to parse GraphQL status values response: {}", e),
                                            "raw_response": response_text
                                        }),
                                        routing: None,
                                    }),
                                )
                            }
                        }
                    }
                    Err(e) => {
                        error!("Failed to get status values response text: {}", e);
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(PayloadResponse {
                                data: serde_json::json!({ "error": format!("Failed to get status values response text: {}", e) }),
                                routing: None,
                            }),
                        )
                    }
                }
            }
            Err(e) => {
                error!("Failed to call GraphQL status values API: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to call GraphQL status values API: {}", e) }),
                        routing: None,
                    }),
                )
            }
        };

        response
    }

    pub async fn get_marketplace_agent_value(
        State(state): State<AppState>,
        Path(user_id): Path<String>,
        Query(query_params): Query<HashMap<String, String>>,
    ) -> impl IntoResponse {
        let mut conn = state.redis.get().await.unwrap();
        cmd("SET")
            .arg(format!("user_id"))
            .arg(user_id)
            .query_async::<()>(&mut conn)
            .await
            .unwrap();
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!({
                   "documentQueries": [
                        {
                            "collectionName": "agentConfig",
                            "query": {},
                            "options": {
                                "populate": [{ "path": "skills", "from": "skillConfig"}]
                            }
                        }
                   ]
                }),
                routing: None,
            }),
        )
    }

    pub async fn compose_market_place_agents(
        State(state): State<AppState>,
        Query(query_params): Query<HashMap<String, String>>,
        payload: Result<Json<serde_json::Value>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        info!(
            "Received compose_market_place_agents request with query params: {:#?}",
            query_params
        );
        let mut conn = state.redis.get().await.unwrap();
        let user_id = cmd("GET")
            .arg("user_id")
            .query_async(&mut conn)
            .await
            .unwrap_or_else(|_| "".to_string());

        let session_data = cmd("GET")
            .arg(query_params.get("session").unwrap_or(&"".to_string()))
            .query_async(&mut conn)
            .await
            .unwrap_or_else(|_| "".to_string());

        info!(
            "Session data from Redis: {:#?}",
            serde_json::from_str::<serde_json::Value>(&session_data)
        );
        // Parse payload first
        let mut payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse compose_market_place_agents payload: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to parse body: {}", e) }),
                        routing: None,
                    }),
                );
            }
        };

        if let Some(array) = payload.as_array() {
            info!("Payload array length: {}", array.len());
            for (i, item) in array.iter().enumerate() {
                info!(
                    "Item {}: type={}, keys={:?}",
                    i,
                    if item.is_array() {
                        "array"
                    } else if item.is_object() {
                        "object"
                    } else {
                        "other"
                    },
                    if let Some(obj) = item.as_object() {
                        obj.keys().collect::<Vec<_>>()
                    } else {
                        vec![]
                    }
                );
                if let Some(roles) = item.get("roles") {
                    info!("Item {} has roles: {:?}", i, roles);
                }
            }
        }

        // Read environment variables
        let roc_backend_url =
            std::env::var("ROC_BACKEND_URL").unwrap_or_else(|_| "ROC URL".to_string());
        let roc_auth_key = std::env::var("ROC_AUTH_KEY").unwrap_or_else(|_| "ROC TEST".to_string());

        info!("Using ROC_BACKEND_URL: {}", roc_backend_url);
        let auth_key_display = if roc_auth_key.is_empty() {
            "EMPTY".to_string()
        } else {
            format!(
                "{}...{}",
                &roc_auth_key[..10.min(roc_auth_key.len())],
                if roc_auth_key.len() > 10 {
                    &roc_auth_key[roc_auth_key.len() - 4..]
                } else {
                    ""
                }
            )
        };
        info!("Using ROC_AUTH_KEY: {}", auth_key_display);

        let client = reqwest::Client::new();

        // GraphQL query to list roles
        let query_request = ListRolesQueryRequest {
            query: r#"query ListRoles($where: whereRoleInput,) {
                listRoles(where: $where, limit: 50) {
                    docs {
                    id
                    roleAttributeConfigId {
                        id
                        slug
                    }
                    appId {
                        id
                        slug
                    }
                    value {
                        id
                        value
                    }
                    }
                }
                }"#
            .to_string(),
            variables: ListRolesQueryVariables {
                where_clause: Some(WhereRoleInput {
                    user_id: Some(UserIdFilter {
                        is_value: user_id.clone(),
                    }),
                }),
            },
        };

        info!(
            "Making GraphQL request for list roles with userId: {}",
            user_id
        );
        info!(
            "GraphQL query structure: {}",
            query_request.query.replace("\n", " ")
        );

        let response = match client
            .post(&roc_backend_url)
            .header("Authorization", &roc_auth_key)
            .header("Content-Type", "application/json")
            .json(&query_request)
            .send()
            .await
        {
            Ok(response) => response,
            Err(e) => {
                error!("Failed to call GraphQL list roles API: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": format!("Failed to call GraphQL API: {}", e)
                        }),
                        routing: None,
                    }),
                );
            }
        };
        let status = response.status();
        info!("GraphQL list roles response status: {}", status);

        // Get response text
        let response_text = match response.text().await {
            Ok(text) => {
                info!("GraphQL list roles raw response: {}", text);
                text
            }
            Err(e) => {
                error!("Failed to get list roles response text: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": format!("Failed to get response text: {}", e)
                        }),
                        routing: None,
                    }),
                );
            }
        };

        // Check if HTTP status is successful
        if !status.is_success() {
            error!("GraphQL API returned non-success status: {}", status);
            return (
                StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                Json(PayloadResponse {
                    data: json!({
                        "success": false,
                        "error": format!("GraphQL API returned status: {}", status),
                        "response": response_text
                    }),
                    routing: None,
                }),
            );
        }

        // Parse GraphQL response
        match serde_json::from_str::<ListRolesQueryResponse>(&response_text) {
            Ok(data) => {
                info!(
                    "Successfully parsed GraphQL list roles response: {:#?}",
                    data.data
                );

                // Check for GraphQL errors
                if let Some(errors) = &data.errors {
                    error!("GraphQL list roles query returned errors: {:?}", errors);
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(PayloadResponse {
                            data: json!({
                                "success": false,
                                "error": "GraphQL query errors",
                                "graphql_errors": errors
                            }),
                            routing: None,
                        }),
                    );
                }

                // Extract roles data more safely
                let empty_vec = vec![];
                let roles_data = data
                    .data
                    .as_ref()
                    .and_then(|d| d.list_roles.as_ref())
                    .map(|lr| &lr.docs)
                    .unwrap_or(&empty_vec);

                info!("Extracted {} roles from response", roles_data.len());

                // Log each role for debugging
                for (index, role) in roles_data.iter().enumerate() {
                    info!(
                        "Role {}: ID={}, ConfigId={:?}, Value={:?}",
                        index,
                        role.id,
                        role.role_attribute_config_id.as_ref().map(|c| &c.slug),
                        role.value.as_ref().map(|v| &v.value)
                    );
                }

                // Process payload to add access information
                let processed_payload = Self::add_access_to_agents(&mut payload, &roles_data);

                // Return successful response with roles data and processed payload
                (
                    StatusCode::OK,
                    Json(PayloadResponse {
                        data: json!({
                            "success": true,
                            "agents": processed_payload,
                            // "roles_data": data.data,
                            // "roles_count": roles_data.len()
                        }),
                        routing: None,
                    }),
                )
            }
            Err(e) => {
                error!(
                    "Failed to parse GraphQL list roles response: {} | Response: {}",
                    e, response_text
                );

                // Try to parse as generic JSON to see if we can extract roles manually
                if let Ok(generic_json) = serde_json::from_str::<serde_json::Value>(&response_text)
                {
                    info!("Successfully parsed as generic JSON, attempting manual extraction");

                    if let Some(data) = generic_json.get("data") {
                        if let Some(list_roles) = data.get("listRoles") {
                            if let Some(docs) = list_roles.get("docs") {
                                info!(
                                    "Found roles data in manual extraction: {} roles",
                                    docs.as_array().map_or(0, |a| a.len())
                                );
                                // Process payload with manually extracted roles
                                let manual_roles: Vec<RoleDoc> = docs
                                    .as_array()
                                    .unwrap_or(&vec![])
                                    .iter()
                                    .filter_map(|role_json| {
                                        // Try to convert JSON to RoleDoc manually
                                        if let Ok(role_doc) =
                                            serde_json::from_value::<RoleDoc>(role_json.clone())
                                        {
                                            Some(role_doc)
                                        } else {
                                            None
                                        }
                                    })
                                    .collect();
                                let processed_payload =
                                    Self::add_access_to_agents(&mut payload, &manual_roles);

                                return (
                                    StatusCode::OK,
                                    Json(PayloadResponse {
                                        data: json!({
                                            "success": true,
                                            "agents": processed_payload,
                                            "roles_data": {
                                                "listRoles": {
                                                    "docs": docs
                                                }
                                            },
                                            "roles_count": docs.as_array().map_or(0, |a| a.len()),
                                            "note": "Data extracted manually due to parsing error"
                                        }),
                                        routing: None,
                                    }),
                                );
                            }
                        }
                    }
                }

                // Check if response looks like it has roles data even if parsing failed
                if response_text.contains("listRoles") && response_text.contains("docs") {
                    info!("Response appears to contain roles data despite parsing error");
                    // Try to count roles from raw response
                    let estimated_count = response_text.matches("\"id\":").count();
                    return (
                        StatusCode::OK,
                        Json(PayloadResponse {
                            data: json!({
                                "success": true,
                                "message": "Roles data retrieved but parsing failed",
                                "estimated_roles_count": estimated_count,
                                "raw_response": response_text
                            }),
                            routing: None,
                        }),
                    );
                }

                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": format!("Failed to parse GraphQL response: {}", e),
                            "raw_response": response_text
                        }),
                        routing: None,
                    }),
                )
            }
        }
    }

    pub async fn create_agent_access_request(
        payload: Result<Json<CreateAgentAccessRequest>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse CreateAgentAccessRequest: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to parse body: {}", e) }),
                        routing: None,
                    }),
                );
            }
        };

        info!("Creating agent access request: {:?}", payload);

        // Read environment variables
        let roc_backend_url = std::env::var("ROC_BACKEND_URL")
            .unwrap_or_else(|_| "https://b2baccounts.resmed.com/graphql".to_string());
        let roc_auth_key = std::env::var("ROC_AUTH_KEY").unwrap_or_else(|_| "ROC TEST".to_string());

        info!("Using ROC_BACKEND_URL: {}", roc_backend_url);
        let auth_key_display = if roc_auth_key.is_empty() {
            "EMPTY".to_string()
        } else {
            format!(
                "{}...{}",
                &roc_auth_key[..10.min(roc_auth_key.len())],
                if roc_auth_key.len() > 10 {
                    &roc_auth_key[roc_auth_key.len() - 4..]
                } else {
                    ""
                }
            )
        };
        info!("Using ROC_AUTH_KEY: {}", auth_key_display);

        let client = reqwest::Client::new();

        // Step 1: Query getRoleConfig to get role configuration details
        let query_request = GetRoleConfigQueryRequest {
            query: r#"query GetRoleConfig($where: whereRoleConfigInput!) {
                getRoleConfig(where: $where) {
                    id
                    appId {
                        id
                        slug
                    }
                    defaultValue {
                        id
                        value
                    }
                }
            }"#
            .to_string(),
            variables: GetRoleConfigQueryVariables {
                where_clause: WhereGetRoleConfigInput {
                    slug: Some(SlugFilter {
                        is_value: payload.slug.clone(),
                    }),
                },
            },
        };

        info!("Making GraphQL getRoleConfig query: {:?}", query_request);

        // Execute getRoleConfig query
        let query_response = match client
            .post(&roc_backend_url)
            .header("Authorization", &roc_auth_key)
            .header("Content-Type", "application/json")
            .json(&query_request)
            .send()
            .await
        {
            Ok(response) => {
                let status = response.status();
                info!("GraphQL getRoleConfig response status: {}", status);

                if !status.is_success() {
                    error!("GraphQL API returned non-success status: {}", status);
                    return (
                        StatusCode::from_u16(status.as_u16())
                            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                        Json(PayloadResponse {
                            data: serde_json::json!({
                                "success": false,
                                "error": format!("GraphQL API returned status: {}", status)
                            }),
                            routing: None,
                        }),
                    );
                }

                match response.text().await {
                    Ok(text) => {
                        info!("GraphQL getRoleConfig raw response: {:#?}", text);
                        text
                    }
                    Err(e) => {
                        error!("Failed to get getRoleConfig response text: {}", e);
                        return (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(PayloadResponse {
                                data: serde_json::json!({
                                    "success": false,
                                    "error": format!("Failed to get response text: {}", e)
                                }),
                                routing: None,
                            }),
                        );
                    }
                }
            }
            Err(e) => {
                error!("Failed to call GraphQL getRoleConfig API: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: serde_json::json!({
                            "success": false,
                            "error": format!("Failed to call GraphQL API: {}", e)
                        }),
                        routing: None,
                    }),
                );
            }
        };

        // Parse getRoleConfig response
        let role_config_data = match serde_json::from_str::<GetRoleConfigQueryResponse>(
            &query_response,
        ) {
            Ok(data) => {
                info!("Successfully parsed getRoleConfig response: {:#?}", data);

                // Check for GraphQL errors
                if let Some(errors) = &data.errors {
                    error!("GraphQL getRoleConfig query returned errors: {:?}", errors);
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(PayloadResponse {
                            data: serde_json::json!({
                                "success": false,
                                "error": "GraphQL query errors",
                                "graphql_errors": errors
                            }),
                            routing: None,
                        }),
                    );
                }

                // Extract role config data
                match data.data.and_then(|d| d.get_role_config) {
                    Some(config) => config,
                    None => {
                        error!("No role config found for agent: {}", payload.slug);
                        return (
                            StatusCode::NOT_FOUND,
                            Json(PayloadResponse {
                                data: serde_json::json!({
                                    "success": false,
                                    "error": format!("Role config not found for agent: {}", payload.slug)
                                }),
                                routing: None,
                            }),
                        );
                    }
                }
            }
            Err(e) => {
                error!(
                    "Failed to parse getRoleConfig response: {} | Response: {}",
                    e, query_response
                );
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: serde_json::json!({
                            "success": false,
                            "error": format!("Failed to parse GraphQL response: {}", e),
                            "raw_response": query_response
                        }),
                        routing: None,
                    }),
                );
            }
        };

        info!("Role config data extracted: {:#?}", role_config_data);
        info!("role Config id: {:#?}", role_config_data.id.clone());
        info!("userid: {:#?}", payload.user.clone());
        info!(
            "default value Id: {:#?}",
            role_config_data.default_value.id.clone()
        );
        info!("app Id: {:#?}", role_config_data.app_id.id.clone());

        // Step 2: Create role using the extracted configuration
        let mutation_request = CreateRoleMutationRequest {
            query: r#"mutation CreateRole($input: RoleInput!) {
                createRole(input: $input) {
                    id
                }
            }"#
            .to_string(),
            variables: CreateRoleMutationVariables {
                input: RoleInput {
                    user_id: payload.user.clone(),
                    updated_by: payload.user.clone(),
                    role_attribute_config_id: role_config_data.id.clone(),
                    role_status_value_id: role_config_data.default_value.id.clone(),
                    app: role_config_data.app_id.id.clone(),
                },
            },
        };

        info!("Making GraphQL createRole mutation: {:?}", mutation_request);

        // Execute createRole mutation
        match client
            .post(&roc_backend_url)
            .header("Authorization", &roc_auth_key)
            .header("Content-Type", "application/json")
            .json(&mutation_request)
            .send()
            .await
        {
            Ok(response) => {
                let status = response.status();
                info!("GraphQL createRole response status: {}", status);

                match response.text().await {
                    Ok(response_text) => {
                        info!("GraphQL createRole raw response: {}", response_text);

                        if !status.is_success() {
                            error!("GraphQL API returned non-success status: {}", status);
                            return (
                                StatusCode::from_u16(status.as_u16())
                                    .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                                Json(PayloadResponse {
                                    data: serde_json::json!({
                                        "success": false,
                                        "error": format!("GraphQL API returned status: {}", status),
                                        "response": response_text
                                    }),
                                    routing: None,
                                }),
                            );
                        }

                        match serde_json::from_str::<CreateRoleMutationResponse>(&response_text) {
                            Ok(data) => {
                                info!("Successfully parsed createRole response: {:?}", data);

                                // Check for GraphQL errors
                                if let Some(errors) = &data.errors {
                                    error!(
                                        "GraphQL createRole mutation returned errors: {:?}",
                                        errors
                                    );
                                    return (
                                        StatusCode::BAD_REQUEST,
                                        Json(PayloadResponse {
                                            data: serde_json::json!({
                                                "success": false,
                                                "error": "GraphQL mutation errors",
                                                "graphql_errors": errors
                                            }),
                                            routing: None,
                                        }),
                                    );
                                }

                                // Extract role ID
                                let role_id = data
                                    .data
                                    .as_ref()
                                    .and_then(|d| d.create_role.as_ref())
                                    .map(|r| r.id.clone());

                                info!("Role created successfully with ID: {:?}", role_id);

                                // Return successful response
                                (
                                    StatusCode::OK,
                                    Json(PayloadResponse {
                                        data: serde_json::json!({
                                            "success": true,
                                            "message": "Agent access request created successfully",
                                            "role_id": role_id,
                                            "role_config": {
                                                "id": role_config_data.id,
                                                "app_id": role_config_data.app_id.id,
                                                "default_value": role_config_data.default_value.value
                                            }
                                        }),
                                        routing: None,
                                    }),
                                )
                            }
                            Err(e) => {
                                error!(
                                    "Failed to parse createRole response: {} | Response: {}",
                                    e, response_text
                                );

                                // Fallback success detection
                                if response_text.contains("createRole")
                                    && response_text.contains("id")
                                {
                                    info!(
                                        "Role appears to be created successfully despite parsing error"
                                    );
                                    return (
                                        StatusCode::OK,
                                        Json(PayloadResponse {
                                            data: serde_json::json!({
                                                "success": true,
                                                "message": "Agent access request created successfully",
                                                "note": "Response parsing failed but operation appears successful",
                                                "raw_response": response_text
                                            }),
                                            routing: None,
                                        }),
                                    );
                                }

                                (
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    Json(PayloadResponse {
                                        data: serde_json::json!({
                                            "success": false,
                                            "error": format!("Failed to parse GraphQL response: {}", e),
                                            "raw_response": response_text
                                        }),
                                        routing: None,
                                    }),
                                )
                            }
                        }
                    }
                    Err(e) => {
                        error!("Failed to get createRole response text: {}", e);
                        (
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(PayloadResponse {
                                data: serde_json::json!({
                                    "success": false,
                                    "error": format!("Failed to get response text: {}", e)
                                }),
                                routing: None,
                            }),
                        )
                    }
                }
            }
            Err(e) => {
                error!("Failed to call GraphQL createRole API: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: serde_json::json!({
                            "success": false,
                            "error": format!("Failed to call GraphQL API: {}", e)
                        }),
                        routing: None,
                    }),
                )
            }
        }
    }

    pub async fn get_agent_details(
        State(state): State<AppState>,
        Path((agent, user_id)): Path<(String, String)>,
    ) -> impl IntoResponse {
        let mut conn = state.redis.get().await.unwrap();
        cmd("SET")
            .arg(format!("user_id"))
            .arg(user_id)
            .query_async::<()>(&mut conn)
            .await
            .unwrap();

        info!("--agent--{}", agent);
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data: json!({
                   "documentQueries": [
                        {
                            "collectionName": "agentConfig",
                            "query": {
                                "slug":agent
                            },
                            "options": {
                                "populate": [{ "path": "skills", "from": "skillConfig"}]
                            }
                        }
                   ]
                }),
                routing: None,
            }),
        )
    }

    pub async fn compose_agent_details(
        State(state): State<AppState>,
        payload: Result<Json<serde_json::Value>, axum::extract::rejection::JsonRejection>,
    ) -> impl IntoResponse {
        let mut conn = state.redis.get().await.unwrap();
        let user_id = cmd("GET")
            .arg("user_id")
            .query_async(&mut conn)
            .await
            .unwrap_or_else(|_| "".to_string());
        // Parse payload first
        let mut payload = match payload {
            Ok(Json(payload)) => payload,
            Err(e) => {
                error!("Failed to parse compose_market_place_agents payload: {}", e);
                return (
                    StatusCode::BAD_REQUEST,
                    Json(PayloadResponse {
                        data: serde_json::json!({ "error": format!("Failed to parse body: {}", e) }),
                        routing: None,
                    }),
                );
            }
        };

        info!("Compose market place agents payload: {:#?}", payload);

        // Debug payload structure
        info!(
            "Payload type: {}",
            if payload.is_array() {
                "array"
            } else if payload.is_object() {
                "object"
            } else {
                "other"
            }
        );
        if let Some(array) = payload.as_array() {
            info!("Payload array length: {}", array.len());
            for (i, item) in array.iter().enumerate() {
                info!(
                    "Item {}: type={}, keys={:?}",
                    i,
                    if item.is_array() {
                        "array"
                    } else if item.is_object() {
                        "object"
                    } else {
                        "other"
                    },
                    if let Some(obj) = item.as_object() {
                        obj.keys().collect::<Vec<_>>()
                    } else {
                        vec![]
                    }
                );
                if let Some(roles) = item.get("roles") {
                    info!("Item {} has roles: {:?}", i, roles);
                }
            }
        }

        // Read environment variables
        let roc_backend_url =
            std::env::var("ROC_BACKEND_URL").unwrap_or_else(|_| "ROC URL".to_string());
        let roc_auth_key = std::env::var("ROC_AUTH_KEY").unwrap_or_else(|_| "ROC TEST".to_string());

        info!("Using ROC_BACKEND_URL: {}", roc_backend_url);
        let auth_key_display = if roc_auth_key.is_empty() {
            "EMPTY".to_string()
        } else {
            format!(
                "{}...{}",
                &roc_auth_key[..10.min(roc_auth_key.len())],
                if roc_auth_key.len() > 10 {
                    &roc_auth_key[roc_auth_key.len() - 4..]
                } else {
                    ""
                }
            )
        };
        info!("Using ROC_AUTH_KEY: {}", auth_key_display);

        let client = reqwest::Client::new();

        // GraphQL query to list roles
        let query_request = ListRolesQueryRequest {
            query: r#"query ListRoles($where: whereRoleInput,) {
                listRoles(where: $where, limit: 50) {
                    docs {
                    id
                    roleAttributeConfigId {
                        id
                        slug
                    }
                    appId {
                        id
                        slug
                    }
                    value {
                        id
                        value
                    }
                    }
                }
                }"#
            .to_string(),
            variables: ListRolesQueryVariables {
                where_clause: Some(WhereRoleInput {
                    user_id: Some(UserIdFilter {
                        is_value: user_id.clone(),
                    }),
                }),
            },
        };

        info!(
            "Making GraphQL request for list roles with userId: {}",
            user_id
        );
        info!(
            "GraphQL query structure: {}",
            query_request.query.replace("\n", " ")
        );

        let response = match client
            .post(&roc_backend_url)
            .header("Authorization", &roc_auth_key)
            .header("Content-Type", "application/json")
            .json(&query_request)
            .send()
            .await
        {
            Ok(response) => response,
            Err(e) => {
                error!("Failed to call GraphQL list roles API: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": format!("Failed to call GraphQL API: {}", e)
                        }),
                        routing: None,
                    }),
                );
            }
        };
        let status = response.status();
        info!("GraphQL list roles response status: {}", status);

        // Get response text
        let response_text = match response.text().await {
            Ok(text) => {
                info!("GraphQL list roles raw response: {:#?}", text);
                text
            }
            Err(e) => {
                error!("Failed to get list roles response text: {}", e);
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": format!("Failed to get response text: {}", e)
                        }),
                        routing: None,
                    }),
                );
            }
        };

        // Check if HTTP status is successful
        if !status.is_success() {
            error!("GraphQL API returned non-success status: {}", status);
            return (
                StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                Json(PayloadResponse {
                    data: json!({
                        "success": false,
                        "error": format!("GraphQL API returned status: {}", status),
                        "response": response_text
                    }),
                    routing: None,
                }),
            );
        }

        // Parse GraphQL response
        match serde_json::from_str::<ListRolesQueryResponse>(&response_text) {
            Ok(data) => {
                info!(
                    "Successfully parsed GraphQL list roles response: {:#?}",
                    data.data
                );

                // Check for GraphQL errors
                if let Some(errors) = &data.errors {
                    error!("GraphQL list roles query returned errors: {:?}", errors);
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(PayloadResponse {
                            data: json!({
                                "success": false,
                                "error": "GraphQL query errors",
                                "graphql_errors": errors
                            }),
                            routing: None,
                        }),
                    );
                }

                // Extract roles data more safely
                let empty_vec = vec![];
                let roles_data = data
                    .data
                    .as_ref()
                    .and_then(|d| d.list_roles.as_ref())
                    .map(|lr| &lr.docs)
                    .unwrap_or(&empty_vec);

                info!("Extracted {} roles from response", roles_data.len());

                // Log each role for debugging
                for (index, role) in roles_data.iter().enumerate() {
                    info!(
                        "Role {}: ID={}, ConfigId={:?}, Value={:?}",
                        index,
                        role.id,
                        role.role_attribute_config_id.as_ref().map(|c| &c.slug),
                        role.value.as_ref().map(|v| &v.value)
                    );
                }

                // Process payload to add access information
                let processed_payload = Self::add_access_to_agents(&mut payload, &roles_data);

                // Return successful response with roles data and processed payload
                (
                    StatusCode::OK,
                    Json(PayloadResponse {
                        data: json!({
                            "success": true,
                            "agents": processed_payload,
                            // "roles_data": data.data,
                            // "roles_count": roles_data.len()
                        }),
                        routing: None,
                    }),
                )
            }
            Err(e) => {
                error!(
                    "Failed to parse GraphQL list roles response: {} | Response: {}",
                    e, response_text
                );

                // Try to parse as generic JSON to see if we can extract roles manually
                if let Ok(generic_json) = serde_json::from_str::<serde_json::Value>(&response_text)
                {
                    info!("Successfully parsed as generic JSON, attempting manual extraction");

                    if let Some(data) = generic_json.get("data") {
                        if let Some(list_roles) = data.get("listRoles") {
                            if let Some(docs) = list_roles.get("docs") {
                                info!(
                                    "Found roles data in manual extraction: {} roles",
                                    docs.as_array().map_or(0, |a| a.len())
                                );
                                // Process payload with manually extracted roles
                                let manual_roles: Vec<RoleDoc> = docs
                                    .as_array()
                                    .unwrap_or(&vec![])
                                    .iter()
                                    .filter_map(|role_json| {
                                        // Try to convert JSON to RoleDoc manually
                                        if let Ok(role_doc) =
                                            serde_json::from_value::<RoleDoc>(role_json.clone())
                                        {
                                            Some(role_doc)
                                        } else {
                                            None
                                        }
                                    })
                                    .collect();
                                let processed_payload =
                                    Self::add_access_to_agents(&mut payload, &manual_roles);

                                return (
                                    StatusCode::OK,
                                    Json(PayloadResponse {
                                        data: json!({
                                            "success": true,
                                            "agents": processed_payload,
                                            "roles_data": {
                                                "listRoles": {
                                                    "docs": docs
                                                }
                                            },
                                            "roles_count": docs.as_array().map_or(0, |a| a.len()),
                                            "note": "Data extracted manually due to parsing error"
                                        }),
                                        routing: None,
                                    }),
                                );
                            }
                        }
                    }
                }

                // Check if response looks like it has roles data even if parsing failed
                if response_text.contains("listRoles") && response_text.contains("docs") {
                    info!("Response appears to contain roles data despite parsing error");
                    // Try to count roles from raw response
                    let estimated_count = response_text.matches("\"id\":").count();
                    return (
                        StatusCode::OK,
                        Json(PayloadResponse {
                            data: json!({
                                "success": true,
                                "message": "Roles data retrieved but parsing failed",
                                "estimated_roles_count": estimated_count,
                                "raw_response": response_text
                            }),
                            routing: None,
                        }),
                    );
                }

                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(PayloadResponse {
                        data: json!({
                            "success": false,
                            "error": format!("Failed to parse GraphQL response: {}", e),
                            "raw_response": response_text
                        }),
                        routing: None,
                    }),
                )
            }
        }
    }

    // Helper function to add access information to agents based on roles
    fn add_access_to_agents(
        payload: &mut serde_json::Value,
        roles_data: &[RoleDoc],
    ) -> serde_json::Value {
        info!("Processing payload to add access information");

        let payload_clone = payload.clone();

        // Debug the payload structure
        info!(
            "Payload type: {}",
            if payload_clone.is_array() {
                "array"
            } else if payload_clone.is_object() {
                "object"
            } else {
                "other"
            }
        );

        // Handle different payload structures
        if payload.is_array() {
            info!(
                "Processing payload as array with {} items",
                payload.as_array().unwrap().len()
            );
            let agents_array = payload.as_array_mut().unwrap();
            Self::process_agents_array(agents_array, roles_data)
        } else if payload.is_object() {
            // Check if the object contains an array of agents (nested structure)
            let has_agents =
                payload.get("agents").is_some() && payload.get("agents").unwrap().is_array();
            let has_data = payload.get("data").is_some() && payload.get("data").unwrap().is_array();

            if has_agents {
                info!("Found agents array in payload");
                if let Some(nested_array) = payload.get_mut("agents") {
                    let agents_array = nested_array.as_array_mut().unwrap();
                    let _result = Self::process_agents_array(agents_array, roles_data);
                }
                return payload.clone();
            } else if has_data {
                info!("Found data array in payload");
                if let Some(nested_array) = payload.get_mut("data") {
                    let agents_array = nested_array.as_array_mut().unwrap();
                    let _result = Self::process_agents_array(agents_array, roles_data);
                }
                return payload.clone();
            } else {
                // If it's a single agent object, process it directly
                info!("Processing single agent object");
                Self::process_single_agent(payload, roles_data);
                return payload.clone();
            }
        } else {
            info!("Payload is neither array nor object, returning as-is");
            payload.clone()
        }
    }

    fn process_agents_array(
        agents: &mut Vec<serde_json::Value>,
        roles_data: &[RoleDoc],
    ) -> serde_json::Value {
        info!("Processing agents array with {} items", agents.len());

        for (index, agent_item) in agents.iter_mut().enumerate() {
            info!(
                "Processing agent item {} of type: {}",
                index,
                if agent_item.is_array() {
                    "array"
                } else if agent_item.is_object() {
                    "object"
                } else {
                    "other"
                }
            );

            // Check if agent_item is an array of agents or a single agent
            if agent_item.is_array() {
                // If it's an array, process each agent in the nested array
                if let Some(nested_agents) = agent_item.as_array_mut() {
                    info!("Found nested array with {} agents", nested_agents.len());
                    for (nested_index, nested_agent) in nested_agents.iter_mut().enumerate() {
                        info!("Processing nested agent {}", nested_index);
                        Self::process_single_agent(nested_agent, roles_data);
                    }
                }
            } else if agent_item.is_object() {
                // If it's a single agent object, process it directly
                info!("Processing single agent object");
                Self::process_single_agent(agent_item, roles_data);
            } else {
                info!("Agent item {} is not an array or object, skipping", index);
            }
        }

        json!(agents)
    }

    fn process_single_agent(agent: &mut serde_json::Value, roles_data: &[RoleDoc]) {
        // Debug agent structure
        if let Some(agent_obj) = agent.as_object() {
            info!("Agent keys: {:?}", agent_obj.keys().collect::<Vec<_>>());
            if let Some(roles) = agent_obj.get("roles") {
                info!("Agent roles value: {:?}", roles);
            }
        }

        // Extract role first to avoid borrowing conflicts
        let first_role_opt = agent
            .get("roles")
            .and_then(|r| {
                info!("Found roles field: {:?}", r);
                r.as_array()
            })
            .and_then(|arr| {
                info!("Roles array length: {}", arr.len());
                arr.first()
            })
            .and_then(|r| {
                info!("First role value: {:?}", r);
                r.as_str()
            })
            .map(|s| s.to_string());

        if let Some(first_role) = first_role_opt {
            // Find matching role in roles_data
            let mut access_object = None;
            for role_doc in roles_data {
                if let Some(role_config) = &role_doc.role_attribute_config_id {
                    if role_config.slug == first_role {
                        info!("Found matching role: {} -> {:?}", first_role, role_doc);

                        // Create access object
                        access_object = Some(json!({
                            "slug": role_config.slug,
                            "roleConfigId": role_config.id,
                            "appId": role_doc.app_id.as_ref().map(|v| &v.id).unwrap_or(&String::new()),
                            "valueId": role_doc.value.as_ref().map(|v| &v.id).unwrap_or(&String::new()),
                            "value": role_doc.value.as_ref().map(|v| &v.value).unwrap_or(&String::new())
                        }));
                        break;
                    }
                }
            }

            // Add access object to agent
            if let Some(agent_obj) = agent.as_object_mut() {
                if let Some(access) = access_object {
                    agent_obj.insert("access".to_string(), access);
                    info!(
                        "Added access object to agent: {:?}",
                        agent_obj.get("access")
                    );
                } else {
                    info!("No matching role found for: {}", first_role);
                    let empty_access = json!({
                        "slug": first_role,
                        "app": "",
                        "valueId": "",
                        "value": "NOT_FOUND"
                    });
                    agent_obj.insert("access".to_string(), empty_access);
                }
            }
        } else {
            info!("Agent has no roles or roles array is empty");
        }
    }
}
