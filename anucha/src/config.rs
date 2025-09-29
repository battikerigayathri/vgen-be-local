use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Clone)]
pub struct AnuchaConfig {
    pub service_id: String,
    pub dhara: DharaConfig,
    pub routes: Vec<RouteConfig>,
    pub pubsub: Option<PubSubConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct PubSubConfig {
    pub prefix: String,
    pub events: Vec<PubSubEventMapping>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct PubSubEventMapping {
    #[serde(default = "default_event_type")]
    pub event_type: String, // "redis_to_kafka" or "kafka_to_redis"
    pub subscribe_channel: String,
    pub publish_channel: String,
    pub kafka_topic: String,
    pub kafka_event: String,
}

fn default_event_type() -> String {
    "redis_to_kafka".to_string() // Default to existing behavior
}

#[derive(Debug, Deserialize, Clone)]
#[allow(dead_code)]
pub struct DharaConfig {
    pub brokers: String,
    pub input_topics: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct RouteConfig {
    pub match_event: String,
    pub http: HttpRoute,
    #[serde(rename = "description")]
    pub _description: String,
    pub success_event: String,
    pub error_event: String,
    pub response_topics: Vec<String>,
    pub error_fallback_topics: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct EventRouting {
    pub event_key: String,
    pub topics: Vec<String>,
    #[serde(default)]
    pub condition: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct RoutingInfo {
    pub events: Vec<EventRouting>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct HttpRoute {
    pub target: String,
    pub route: String,
    pub method: String,
    pub timeout_ms: Option<u64>,
}
