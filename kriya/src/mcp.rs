use async_trait::async_trait;
use rust_mcp_sdk::schema::{
    CallToolRequestParams, ClientCapabilities, Implementation, InitializeRequestParams, RpcError,
    ServerRequest,
    schema_utils::{NotificationFromServer, RequestFromServer, ResultFromClient},
};
use rust_mcp_sdk::{
    McpClient, StdioTransport, TransportOptions,
    mcp_client::{ClientHandlerCore, client_runtime_core},
};
use std::sync::Arc;
use tracing::info;

pub async fn mcp_client(
    url: String,
    tool_request: CallToolRequestParams,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let client_details: InitializeRequestParams = InitializeRequestParams {
        capabilities: ClientCapabilities::default(),
        client_info: Implementation {
            name: "vgenvit-ai-mcp-client-core".into(),
            version: "0.1.0".into(),
        },
        protocol_version: "2024-11-05".into(),
    };
    info!("INTO this client --- ---------{:#?}", client_details);
    // Step2 : Create a transport, with options to launch/connect to a MCP Server
    // In this example we launch @modelcontextprotocol/server-everything (needs node.js and npm to be installed)
    // Set environment variable to ignore SSL certificate issues
    unsafe { std::env::set_var("NODE_TLS_REJECT_UNAUTHORIZED", "0") };
    
    let mut transport_options = TransportOptions::default();
    // Add additional environment variables for the spawned process
    let mut env_vars = std::collections::HashMap::new();
    env_vars.insert("NODE_TLS_REJECT_UNAUTHORIZED".to_string(), "0".to_string());
    
    let transport = StdioTransport::create_with_server_launch(
        "npx",
        vec!["-y".into(), "mcp-remote".into(), url.to_owned()],
        Some(env_vars),
        transport_options,
    )
    .map_err(|e| format!("Transport error: {}", e))?;

    let handler = MyClientHandler {};

    let client = client_runtime_core::create_client(client_details, transport, handler);

    // STEP 5: start the MCP client
    let client = Arc::clone(&client);
    client.clone().start().await.unwrap();

    info!(
        "server version number :  {:#?}",
        client.server_version().unwrap()
    );
    // let tools = client.list_tools(None).await.unwrap();

    // info!("here are the tools for mcp - {:#?}", tools);
    // Invoke the "add" tool with 100 and 25 as arguments, and display the result
    info!("Calling the mcp server ...");

    // Create a `Map<String, Value>` to represent the tool parameters
    // let params = json!({}).as_object().unwrap().clone();

    // invoke the tool
    let result = client.call_tool(tool_request).await.unwrap();

    // Retrieve the result content and print it to the stdout
    let result_content = result.content.first().unwrap().as_text_content()?;
    client.shut_down().await.unwrap();

    Ok(result_content.text.to_string())
}

pub struct MyClientHandler;

// To check out a list of all the methods in the trait that you can override, take a look at
// https://github.com/rust-mcp-stack/rust-mcp-sdk/blob/main/crates/rust-mcp-sdk/src/mcp_handlers/mcp_client_handler_core.rs

#[async_trait]
impl ClientHandlerCore for MyClientHandler {
    async fn handle_request(
        &self,
        request: RequestFromServer,
        _runtime: &dyn McpClient,
    ) -> std::result::Result<ResultFromClient, RpcError> {
        match request {
            RequestFromServer::ServerRequest(server_request) => match server_request {
                ServerRequest::PingRequest(_) => {
                    return Ok(rust_mcp_sdk::schema::Result::default().into());
                }
                ServerRequest::CreateMessageRequest(_create_message_request) => {
                    Err(RpcError::internal_error().with_message(
                        "CreateMessageRequest handler is not implemented".to_string(),
                    ))
                }
                ServerRequest::ListRootsRequest(_list_roots_request) => {
                    Err(RpcError::internal_error()
                        .with_message("ListRootsRequest handler is not implemented".to_string()))
                }
            },
            RequestFromServer::CustomRequest(_value) => Err(RpcError::internal_error()
                .with_message("CustomRequest handler is not implemented".to_string())),
        }
    }

    async fn handle_notification(
        &self,
        _notification: NotificationFromServer,
        _runtime: &dyn McpClient,
    ) -> std::result::Result<(), RpcError> {
        Err(RpcError::internal_error()
            .with_message("handle_notification() Not implemented".to_string()))
    }

    async fn handle_error(
        &self,
        _error: RpcError,
        _runtime: &dyn McpClient,
    ) -> std::result::Result<(), RpcError> {
        Err(RpcError::internal_error().with_message("handle_error() Not implemented".to_string()))
    }
}
