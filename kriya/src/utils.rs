use axum::{Json, http::StatusCode};
use redis::cmd;
use rust_mcp_sdk::schema::CallToolRequestParams;
use serde_json::{Value, json};
use tracing::{error, info};

use crate::{
    a2a::server::AppState,
    mcp::mcp_client,
    routes::{ExecuteSkillRequest, PayloadResponse},
    v8::execute_javascript,
};

/// Redis utility functions
pub struct RedisUtils;

impl RedisUtils {
    /// Get Redis connection from the application state
    pub async fn get_connection(
        state: &AppState,
    ) -> Result<deadpool_redis::Connection, deadpool_redis::PoolError> {
        state.redis.get().await
    }

    /// Retrieve execution state from Redis by session ID
    pub async fn get_execution_state(
        conn: &mut deadpool_redis::Connection,
        session_id: &str,
    ) -> Result<Value, String> {
        let redis_key = format!("kriya:session:{}", session_id);
        let execution_state_str: String = cmd("GET")
            .arg(&redis_key)
            .query_async(conn)
            .await
            .map_err(|e| format!("Failed to retrieve execution state from Redis: {}", e))?;

        serde_json::from_str(&execution_state_str)
            .map_err(|e| format!("Failed to parse execution state: {}", e))
    }

    /// Save execution state to Redis
    pub async fn save_execution_state(
        conn: &mut deadpool_redis::Connection,
        session_id: &str,
        execution_state: &Value,
    ) -> Result<(), String> {
        let redis_key = format!("kriya:session:{}", session_id);
        cmd("SET")
            .arg(&redis_key)
            .arg(serde_json::to_string(execution_state).unwrap())
            .query_async::<()>(conn)
            .await
            .map_err(|e| format!("Failed to update execution state in Redis: {}", e))
    }

    pub async fn store_execution_results(
        conn: &mut deadpool_redis::Connection,
        session_id: &str,
        execution_state: &Value,
    ) -> Result<(), String> {
        let redis_key = format!("kriya:session:results:{}", session_id);
        let results = ExecutionStateUtils::get_results(execution_state);
        let final_answer = ExecutionStateUtils::compose_final_answer(execution_state);
        cmd("SET")
            .arg(&redis_key)
            .arg(
                serde_json::to_string(&json!({
                    "results": results,
                    "final_answer": final_answer
                }))
                .unwrap(),
            )
            .query_async::<()>(conn)
            .await
            .map_err(|e| format!("Failed to store execution results in Redis: {}", e))
    }
}

/// Response utility functions
pub struct ResponseUtils;

impl ResponseUtils {
    /// Create a standard error response
    pub fn error_response(
        status: StatusCode,
        message: &str,
    ) -> (StatusCode, Json<PayloadResponse>) {
        (
            status,
            Json(PayloadResponse {
                data: json!({ "error": message }),
                routing: None,
            }),
        )
    }

    /// Create a success response with data
    pub fn success_response(data: Value) -> (StatusCode, Json<PayloadResponse>) {
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data,
                routing: None,
            }),
        )
    }

    /// Create a success response with routing
    pub fn success_response_with_routing(
        data: Value,
        routing: Value,
    ) -> (StatusCode, Json<PayloadResponse>) {
        (
            StatusCode::OK,
            Json(PayloadResponse {
                data,
                routing: Some(routing),
            }),
        )
    }
}

/// Execution state utility functions
pub struct ExecutionStateUtils;

impl ExecutionStateUtils {
    /// Get tasks from execution state with fallback to empty vector
    pub fn get_tasks(execution_state: &Value) -> &Vec<Value> {
        static EMPTY_TASKS: Vec<Value> = vec![];
        execution_state
            .get("tasks")
            .and_then(|t| t.as_array())
            .unwrap_or(&EMPTY_TASKS)
    }

    /// Get results from execution state with fallback to empty vector
    pub fn get_results(execution_state: &Value) -> &Vec<Value> {
        static EMPTY_RESULTS: Vec<Value> = vec![];
        execution_state
            .get("results")
            .and_then(|r| r.as_array())
            .unwrap_or(&EMPTY_RESULTS)
    }

    /// Get next task based on current results count
    pub fn get_next_task(execution_state: &Value) -> Option<&Value> {
        let tasks = Self::get_tasks(execution_state);
        let results = Self::get_results(execution_state);
        tasks.get(results.len())
    }

    /// Check if all tasks are completed
    pub fn all_tasks_completed(execution_state: &Value) -> bool {
        let tasks = Self::get_tasks(execution_state);
        let results = Self::get_results(execution_state);
        tasks.len() == results.len()
    }

    /// Add result to execution state
    pub fn add_result(execution_state: &mut Value, skill_id: &str, result: Value) {
        let new_result = json!({
            "skill_id": skill_id,
            "result": result,
            "timestamp": chrono::Utc::now().to_rfc3339(),
        });

        if let Some(results) = execution_state.get_mut("results") {
            if let Some(results_array) = results.as_array_mut() {
                results_array.push(new_result);
            }
        } else {
            execution_state["results"] = json!([new_result]);
        }

        execution_state["status"] = json!("skill_executed");
    }

    /// Compose final answer from all results
    pub fn compose_final_answer(execution_state: &Value) -> String {
        let results = Self::get_results(execution_state);
        results
            .iter()
            .map(|r| {
                format!(
                    "Skill: {}, Extracted Answer: {}",
                    r.get("skill_id").unwrap_or(&json!("unknown")).to_string(),
                    r.get("result").unwrap_or(&json!("")).to_string()
                )
            })
            .collect::<Vec<String>>()
            .join(" ")
    }
}

/// Skill utility functions
pub struct SkillUtils;

impl SkillUtils {
    /// Find skill by ID from agents in execution state
    pub fn find_skill_by_id(
        execution_state: &Value,
        skill_id: &str,
        assigned_agent: &str,
    ) -> Option<Value> {
        let agents = execution_state.get("agents").and_then(|a| a.as_array())?;

        let agent = agents.iter().find(|agent| {
            agent
                .get("name")
                .and_then(|name| name.as_str())
                .map(|name| name == assigned_agent)
                .unwrap_or(false)
        })?;

        let skills = agent.get("skills").and_then(|s| s.as_array())?;

        skills
            .iter()
            .find(|skill| {
                skill
                    .get("name")
                    .and_then(|name| name.as_str())
                    .map(|name| name == skill_id)
                    .unwrap_or(false)
            })
            .cloned()
    }

    /// Check if skill is MCP type
    pub fn is_mcp_skill(skill: &Value) -> bool {
        skill
            .get("type")
            .and_then(|t| t.as_str())
            .map(|t| t == "MCP")
            .unwrap_or(false)
    }

    /// Extract MCP skill details
    pub fn extract_mcp_details(skill: &Value) -> Result<(String, String), String> {
        let remote_url = skill
            .get("remoteUrl")
            .and_then(|url| url.as_str())
            .ok_or("MCP skill missing remoteUrl".to_string())?
            .to_string();

        let skill_name = skill
            .get("name")
            .and_then(|n| n.as_str())
            .ok_or("MCP skill missing name".to_string())?
            .to_string();

        Ok((remote_url, skill_name))
    }

    /// Get skill code for JavaScript execution
    pub fn get_skill_code(skill: &Value) -> Result<String, String> {
        skill
            .get("code")
            .and_then(|code| code.as_str())
            .map(|code| code.to_string())
            .ok_or("Skill code not found".to_string())
    }
}

/// Task completion response builders
pub struct TaskResponseBuilder;

impl TaskResponseBuilder {
    /// Build response for completed tasks
    pub fn build_completed_response(
        skill_id: &str,
        result: Value,
        session: &str,
        execution_state: &Value,
    ) -> Value {
        let results = ExecutionStateUtils::get_results(execution_state);
        let final_answer = ExecutionStateUtils::compose_final_answer(execution_state);
        json!({
            "skill_id": skill_id,
            "result": result,
            "session": session,
            "status": "all_tasks_completed",
            "final_results": results,
            "context": format!(
                "You are a answer composer, based on the agent results implemented for user question compose answer. Do not change the results or the agent answers, just return the final answer as per the agent answers: <AgentsResults>{}</AgentsResults>",
                final_answer
            ),
            "question": execution_state.get("user_message"),
            "history": execution_state.get("history"),
            "agents": execution_state.get("agents")
        })
    }

    /// Build response for next task execution
    pub fn build_next_task_response(
        session: &str,
        execution_state: &Value,
        redis_key: &str,
    ) -> (Value, Value) {
        let next_task = ExecutionStateUtils::get_next_task(execution_state);

        let data = json!({
            "event": json!({
                "session": session,
                "task": next_task,
                "user_message": execution_state.get("user_message"),
                "history": execution_state.get("history"),
                "agent": execution_state.get("agents"),
            }),
            "redis_key": redis_key,
            "status": "pending",
        });

        let routing = json!({
            "events": [{
                "event_key": "ComposeStructuredAgentAnswer",
                "topics": ["prajna"],
                "condition": "next_task_available"
            }]
        });

        (data, routing)
    }

    /// Build error response for task execution
    pub fn build_task_error_response(
        skill_id: &str,
        result: Value,
        session: &str,
        error: &str,
    ) -> Value {
        json!({
            "skill_id": skill_id,
            "result": result,
            "session": session,
            "status": "error",
            "error": error
        })
    }
}

/// Skill execution handler functions
pub struct SkillExecutionHandler;

impl SkillExecutionHandler {
    pub async fn handle_mcp_skill(
        conn: &mut deadpool_redis::Connection,
        execution_state: &mut Value,
        payload: &ExecuteSkillRequest,
        skill: &Value,
    ) -> (StatusCode, Json<PayloadResponse>) {
        let (remote_url, skill_name) = match SkillUtils::extract_mcp_details(skill) {
            Ok(details) => details,
            Err(e) => {
                error!("{}", e);
                return ResponseUtils::error_response(StatusCode::BAD_REQUEST, &e);
            }
        };

        let arguments = Some(
            payload
                .input_data
                .as_ref()
                .and_then(|data| data.get("arguments"))
                .and_then(|args| args.as_str())
                .and_then(|arg_str| serde_json::from_str(arg_str).ok())
                .unwrap_or_default(),
        );
        info!("{:#?}  here are the arguments", arguments);
        let tool_req = CallToolRequestParams {
            name: skill_name,
            arguments: arguments,
        };

        let mcp_result = match mcp_client(remote_url, tool_req).await {
            Ok(res) => res,
            Err(e) => {
                error!("MCP client call failed: {}", e);
                return ResponseUtils::error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &format!("MCP client call failed: {}", e),
                );
            }
        };

        Self::finalize_skill_execution(conn, execution_state, payload, json!(mcp_result)).await
    }

    pub async fn handle_js_skill(
        conn: &mut deadpool_redis::Connection,
        execution_state: &mut Value,
        payload: &ExecuteSkillRequest,
        skill: &Value,
        session: String,
    ) -> (StatusCode, Json<PayloadResponse>) {
        let skill_code = match SkillUtils::get_skill_code(skill) {
            Ok(code) => code,
            Err(e) => {
                error!("{}", e);
                return ResponseUtils::error_response(StatusCode::NOT_FOUND, &e);
            }
        };

        let session_data: Result<String, redis::RedisError> = match cmd("GET")
            .arg(session)
            .query_async(conn)
            .await
        {
            Ok(data) => Ok(data),
            Err(e) => {
                error!("Failed to retrieve execution state from Redis: {}", e);
                Err(e)
            }
        };


        let arguments = payload
            .input_data
            .as_ref()
            .and_then(|data| data.get("arguments"))
            .and_then(|args| args.as_str())
            .and_then(|arg_str| serde_json::from_str::<Value>(arg_str).ok())
            .or_else(|| Some(Value::Null));

        // Prepare JavaScript execution context
        let session_data_parsed = session_data
            .map(|data: String| serde_json::from_str::<Value>(&data).unwrap_or_else(|_| json!({})))
            .unwrap_or_else(|_| json!({}));

        let js_context = json!({
            "input": arguments.as_ref().unwrap_or(&json!({})),
            "context": payload.context.as_ref().unwrap_or(&json!({})),
            "session": payload.session,
            "history": execution_state.get("history").unwrap_or(&json!([])),
            "user_message": execution_state.get("user_message").unwrap_or(&json!("")),
            "roc_user_session": session_data_parsed,
        });

        // Create the complete JavaScript code with context injection
        let complete_js_code = format!(
            r#"
            const context = {};
            const input = context.input;
            const sessionData = context;

            {}
            "#,
            serde_json::to_string(&js_context).unwrap_or_else(|_| "{}".to_string()),
            skill_code
        );

        // Execute JavaScript code using V8
        let execution_result = match execute_javascript(&complete_js_code) {
            Ok(result) => result,
            Err(e) => {
                error!("JavaScript execution failed: {}", e);
                return ResponseUtils::error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    &format!("Skill execution failed: {}", e),
                );
            }
        };

        info!("Execution results {:?}", execution_result);
        Self::finalize_skill_execution(conn, execution_state, payload, execution_result).await
    }

    pub async fn finalize_skill_execution(
        conn: &mut deadpool_redis::Connection,
        execution_state: &mut Value,
        payload: &ExecuteSkillRequest,
        result: Value,
    ) -> (StatusCode, Json<PayloadResponse>) {
        // Add result to execution state
        ExecutionStateUtils::add_result(execution_state, &payload.skill_id, result.clone());

        // Save updated execution state to Redis
        if let Err(e) =
            RedisUtils::save_execution_state(conn, &payload.session, execution_state).await
        {
            error!("{}", e);
            return ResponseUtils::error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Failed to save execution result",
            );
        }

        info!(
            "Successfully executed skill {} for session {}",
            payload.skill_id, payload.session
        );

        // Check if all tasks are completed
        if ExecutionStateUtils::all_tasks_completed(execution_state) {
            let response_data = TaskResponseBuilder::build_completed_response(
                &payload.skill_id,
                result,
                &payload.session,
                execution_state,
            );
            if let Err(e) =
                RedisUtils::store_execution_results(conn, &payload.session, execution_state).await
            {
                error!("{}", e);
                return ResponseUtils::error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to store execution results",
                );
            }
            return ResponseUtils::success_response(response_data);
        }

        // More tasks to process
        if ExecutionStateUtils::get_next_task(execution_state).is_some() {
            let redis_key = format!("kriya:session:{}", payload.session);
            let (data, routing) = TaskResponseBuilder::build_next_task_response(
                &payload.session,
                execution_state,
                &redis_key,
            );
            return ResponseUtils::success_response_with_routing(data, routing);
        }

        // Fallback case - no next task but not all completed
        let error_data = TaskResponseBuilder::build_task_error_response(
            &payload.skill_id,
            result,
            &payload.session,
            "No next task found but not all tasks completed",
        );
        ResponseUtils::success_response(error_data)
    }
}
