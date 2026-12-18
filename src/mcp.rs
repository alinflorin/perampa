//! The MCP server: two tools, `read_instructions` and `execute`.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock as Content, Implementation, ServerCapabilities, ServerConfig as ServerInfo};
use rmcp::service::{Peer, RequestContext};
use rmcp::{tool, tool_handler, tool_router, ErrorData, RoleServer, ServerHandler};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::Identity;
use crate::cli::{self, BoxFuture, Ctx, Elicit};

#[derive(Clone)]
pub struct Perampa {
    st: AppState,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ExecuteParams {
    /// One command of the perampa CLI, for example `services list` or `customers list --q ionescu`. Run `read_instructions` first for the command reference.
    pub command: String,
}

/// Asked when the user has several services and no default.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ServiceChoice {
    /// The name of the service to use
    pub service: String,
}
rmcp::elicit_safe!(ServiceChoice);

struct McpElicit {
    peer: Peer<RoleServer>,
}

impl Elicit for McpElicit {
    fn choose_service<'a>(&'a self, options: &'a [(Uuid, String)]) -> BoxFuture<'a, Option<Uuid>> {
        Box::pin(async move {
            if self.peer.supported_elicitation_modes().is_empty() {
                return None;
            }
            let names = options.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ");
            let answer = self.peer.elicit::<ServiceChoice>(format!("Which service do you want to use? Options: {names}")).await.ok()??;
            let wanted = answer.service.trim().to_lowercase();
            options.iter().find(|(_, n)| n.to_lowercase() == wanted).map(|(id, _)| *id)
        })
    }
}

/// Input schema of `execute` without the `$schema` keyword: Gemini rejects tool schemas that contain it.
fn execute_schema() -> std::sync::Arc<rmcp::model::JsonObject> {
    let mut schema = (*rmcp::handler::server::common::schema_for_input::<ExecuteParams>().expect("execute schema")).clone();
    schema.remove("$schema");
    std::sync::Arc::new(schema)
}

#[tool_router]
impl Perampa {
    pub fn new(st: AppState) -> Self {
        Self { st }
    }

    #[tool(description = "Returns the usage notes and the full command reference of the perampa CLI. Call this first, once per conversation, before using `execute`. perampa manages a car repair shop: customers, cars and repair quotes (devize).")]
    async fn read_instructions(&self) -> Result<CallToolResult, ErrorData> {
        Ok(CallToolResult::success(vec![Content::text(cli::instructions())]))
    }

    #[tool(input_schema = execute_schema(), description = "Runs one perampa CLI command (customers, cars, repair quotes, services, PDFs). Read the reference with `read_instructions` first. Example: services list")]
    async fn execute(&self, Parameters(params): Parameters<ExecuteParams>, ctx: RequestContext<RoleServer>) -> Result<CallToolResult, ErrorData> {
        let identity = ctx.extensions.get::<http::request::Parts>().and_then(|p| p.extensions.get::<Identity>()).cloned();
        let Some(identity) = identity else {
            return Ok(CallToolResult::error(vec![Content::text("not authenticated")]));
        };
        let elicit = McpElicit { peer: ctx.peer.clone() };
        let cctx = Ctx { st: &self.st, email: identity.email, elicit: &elicit };
        match cli::execute(&cctx, &params.command).await {
            Ok(text) => Ok(CallToolResult::success(vec![Content::text(text)])),
            Err(msg) => Ok(CallToolResult::error(vec![Content::text(msg)])),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_schemas_have_no_dollar_schema_keyword() {
        let tools = Perampa::tool_router().list_all();
        assert_eq!(tools.len(), 2);
        for t in tools {
            assert!(!t.input_schema.contains_key("$schema"), "{} has $schema", t.name);
            assert_eq!(t.input_schema.get("type").and_then(|v| v.as_str()), Some("object"));
        }
    }
}

#[tool_handler]
impl ServerHandler for Perampa {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("perampa", env!("CARGO_PKG_VERSION")))
            .with_instructions("perampa manages a car repair shop: customers, cars and repair quotes (devize). Call the read_instructions tool first, then use the execute tool with the commands it describes.")
    }
}
