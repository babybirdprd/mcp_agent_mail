use rmcp::Service;
use rmcp::service::{ServiceRole, RequestContext, NotificationContext};
use rmcp::RoleServer;
use rmcp::model::{ProtocolVersion, Tool, CallToolResult, Content, ClientRequest, ServerResult, InitializeResult, ListToolsResult, JsonObject};
use std::sync::Arc;
use crate::logic::Logic;
use sqlx::SqlitePool;
use crate::storage::Settings;
use serde_json::Value;

#[derive(Clone)]
pub struct MyServer {
    logic: Arc<Logic>,
}

impl MyServer {
    pub fn new(pool: SqlitePool, settings: Settings) -> Self {
        Self {
            logic: Arc::new(Logic::new(pool, settings)),
        }
    }
}

impl Service<RoleServer> for MyServer {
    async fn handle_request(
        &self,
        req: <RoleServer as ServiceRole>::PeerReq,
        _ctx: RequestContext<RoleServer>,
    ) -> Result<<RoleServer as ServiceRole>::Resp, rmcp::ErrorData> {
        println!("Received request: {:?}", req);

        match req {
            ClientRequest::InitializeRequest(inner) => {
                let params = inner.params;
                let result = InitializeResult {
                    protocol_version: params.protocol_version,
                    capabilities: Default::default(),
                    server_info: rmcp::model::Implementation {
                        name: "mcp-agent-mail".to_string(),
                        version: "0.1.0".to_string(),
                        title: Some("MCP Agent Mail".to_string()),
                        website_url: None,
                        icons: None,
                    },
                    instructions: None,
                };
                Ok(ServerResult::InitializeResult(result))
            },
            ClientRequest::ListToolsRequest(_inner) => {
                let tools = vec![
                    Tool::new(
                        "health_check",
                        "Health check",
                        serde_json::from_value::<JsonObject>(serde_json::json!({ "type": "object", "properties": {} })).unwrap()
                    ),
                    Tool::new(
                        "ensure_project",
                        "Ensure project exists",
                        serde_json::from_value::<JsonObject>(serde_json::json!({
                            "type": "object",
                            "properties": { "human_key": { "type": "string" } },
                            "required": ["human_key"]
                        })).unwrap()
                    ),
                    Tool::new(
                        "register_agent",
                        "Register agent",
                        serde_json::from_value::<JsonObject>(serde_json::json!({
                            "type": "object",
                            "properties": {
                                "project_key": { "type": "string" },
                                "program": { "type": "string" },
                                "model": { "type": "string" },
                                "name": { "type": "string" },
                                "task_description": { "type": "string" }
                            },
                            "required": ["project_key", "program", "model"]
                        })).unwrap()
                    )
                ];
                let result = ListToolsResult {
                    tools,
                    next_cursor: None,
                    meta: None,
                };
                Ok(ServerResult::ListToolsResult(result))
            },
            ClientRequest::CallToolRequest(inner) => {
                let params = inner.params;
                match params.name.as_ref() {
                    "health_check" => {
                        let result = CallToolResult {
                            content: vec![Content::text("ok")],
                            is_error: None,
                            meta: None,
                            structured_content: None,
                        };
                        Ok(ServerResult::CallToolResult(result))
                    },
                    "ensure_project" => {
                        let args_val = if let Some(map) = params.arguments {
                             Value::Object(map.clone())
                        } else {
                            Value::Null
                        };

                        let key = args_val.get("human_key").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        match self.logic.ensure_project(&key).await {
                            Ok(proj) => {
                                let json = serde_json::to_string(&proj).unwrap_or_default();
                                let result = CallToolResult {
                                    content: vec![Content::text(json)],
                                    is_error: None,
                                    meta: None,
                                    structured_content: None,
                                };
                                Ok(ServerResult::CallToolResult(result))
                            },
                            Err(e) => {
                                Err(rmcp::ErrorData {
                                    code: rmcp::model::ErrorCode(-32000),
                                    message: e.to_string().into(),
                                    data: None,
                                })
                            }
                        }
                    },
                    "register_agent" => {
                        let args_val = if let Some(map) = params.arguments {
                             Value::Object(map.clone())
                        } else {
                            Value::Null
                        };

                        let key = args_val.get("project_key").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let program = args_val.get("program").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let model = args_val.get("model").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let name = args_val.get("name").and_then(|v| v.as_str()).map(|s| s.to_string());
                        let desc = args_val.get("task_description").and_then(|v| v.as_str()).map(|s| s.to_string());

                        match self.logic.register_agent(&key, &program, &model, name, desc).await {
                            Ok(agent) => {
                                let json = serde_json::to_string(&agent).unwrap_or_default();
                                let result = CallToolResult {
                                    content: vec![Content::text(json)],
                                    is_error: None,
                                    meta: None,
                                    structured_content: None,
                                };
                                Ok(ServerResult::CallToolResult(result))
                            },
                            Err(e) => {
                                Err(rmcp::ErrorData {
                                    code: rmcp::model::ErrorCode(-32000),
                                    message: e.to_string().into(),
                                    data: None,
                                })
                            }
                        }
                    },
                    _ => Err(rmcp::ErrorData {
                        code: rmcp::model::ErrorCode(-32601),
                        message: format!("Tool {} not found", params.name).into(),
                        data: None,
                    })
                }
            },
            _ => Err(rmcp::ErrorData {
                code: rmcp::model::ErrorCode(-32601),
                message: "Method not found / Not implemented".to_string().into(),
                data: None,
            })
        }
    }

    async fn handle_notification(
        &self,
        not: <RoleServer as ServiceRole>::PeerNot,
        _ctx: NotificationContext<RoleServer>,
    ) -> Result<(), rmcp::ErrorData> {
        println!("Received notification: {:?}", not);
        Ok(())
    }

    fn get_info(&self) -> <RoleServer as ServiceRole>::Info {
        // HACK: Use serde to bypass private constructor for ProtocolVersion
        let pv: ProtocolVersion = serde_json::from_str("\"2024-11-05\"").unwrap();

        rmcp::model::InitializeResult {
            protocol_version: pv,
            capabilities: Default::default(),
            server_info: rmcp::model::Implementation {
                name: "mcp-agent-mail".to_string(),
                version: "0.1.0".to_string(),
                title: Some("MCP Agent Mail".to_string()),
                website_url: None,
                icons: None,
            },
            instructions: None,
        }
    }
}
