use deadpool_redis::Pool;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone)]
pub struct AppState {
    pub _agent_server: AgentServer,
    pub redis: Pool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub name: String,
    pub value: i32,
    pub correlation_id: String,
    pub router: RouterParams,
    #[serde(flatten)]
    pub payload: serde_json::Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RouterParams {
    pub path_params: HashMap<String, String>,
    pub query_params: HashMap<String, String>,
}
#[derive(Clone)]
pub struct AgentServer {}

impl AgentServer {
    pub fn new() -> Self {
        AgentServer {}
    }
}
