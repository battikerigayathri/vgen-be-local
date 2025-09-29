use async_trait::async_trait;
use reqwest::Client;
use std::time::Duration;

use crate::config::RouteConfig;

#[async_trait]
pub trait EventHandler {
    async fn handle_event(
        &self,
        route: &RouteConfig,
        payload: &[u8],
    ) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>>;
}

pub struct HttpEventHandler;

#[async_trait]
impl EventHandler for HttpEventHandler {
    async fn handle_event(
        &self,
        route: &RouteConfig,
        payload: &[u8],
    ) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
        println!("Handling event for route: {:?}", route);
        let url = format!("{}{}", route.http.target, route.http.route);
        let client = Client::builder()
            .timeout(Duration::from_millis(route.http.timeout_ms.unwrap_or(40000)))
            .build()?;

        let request_builder = match route.http.method.as_str() {
            "GET" => client.get(&url),
            "POST" => client.post(&url),
            "PUT" => client.put(&url),
            "DELETE" => client.delete(&url),
            other => return Err(format!("Unsupported HTTP method: {}", other).into()),
        };
        println!("Sending request to: {}", url);
        println!("Payload: {}", String::from_utf8_lossy(payload));
        let response = request_builder
            .header("Content-Type", "application/json")
            .body(payload.to_vec())
            .send()
            .await?;

        if response.status().is_success() {
            let response_bytes = response.bytes().await?.to_vec();
            Ok(response_bytes)
        } else {
            let status = response.status();
            let err_body = response.text().await.unwrap_or_else(|_| "".to_string());
            Err(format!("HTTP error {}: {}", status, err_body).into())
        }
    }
}
