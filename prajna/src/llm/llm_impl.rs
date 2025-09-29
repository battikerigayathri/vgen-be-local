use async_trait::async_trait;
use serde_json::Value;

#[async_trait]
pub trait Llm {
    async fn answer_question(
        &self,
        question: &str,
        context: &str,
        history: Option<Vec<serde_json::Value>>,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>>;
    async fn get_embedding(
        &self,
        text: &str,
        model_name: &str,
        dimensions: i32,
    ) -> Result<Vec<f32>, Box<dyn std::error::Error + Send + Sync>>;
    #[allow(dead_code)]
    async fn structured_output(
        &self,
        name: String,
        query: &str,
        agents: &str,
        context: &str,
        schema: serde_json::Value,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>>;

    async fn orchestrator(
        &self,
        query: String,
        context: &str,
        history: Option<Vec<serde_json::Value>>,
        agents: Vec<serde_json::Value>,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>>;

    async fn voice_to_text(
        &self,
        audio: String,
    ) -> Result<String, Box<dyn std::error::Error + Send + Sync>>;
}
