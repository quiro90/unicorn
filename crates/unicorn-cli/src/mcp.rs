//! Servidor MCP por stdio (`unicorn mcp`): una sola herramienta `unicorn` que recibe la línea
//! de comando (`rg -i decode src/ --words "batch"`) y responde lo mismo que la terminal.
use std::sync::Arc;

use anyhow::{Context, Result, anyhow};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    Implementation, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    Tool,
};
use rmcp::service::RequestContext;
use rmcp::transport::stdio;
use rmcp::{RoleServer, ServerHandler, ServiceExt};
use serde_json::{Map, Value, json};
use unicorn_core::run::{execute_measured, guide, split_command};
use unicorn_core::stats;

/// Nombre de la única herramienta.
const TOOL: &str = "unicorn";

fn tool() -> Tool {
    let Value::Object(schema) = json!({
        "type": "object",
        "properties": {
            "command": {
                "type": "string",
                "description": "The command line without `unicorn`, e.g. `rg -i decode src/ --words \"batch\"`.",
            },
        },
        "required": ["command"],
    }) else {
        unreachable!("literal de objeto")
    };
    Tool::new(TOOL, guide(), Arc::new(schema))
}

/// La línea de `command`, separada como en una shell pero sin pasar por ninguna.
/// Las estadísticas se escriben en otro hilo: la respuesta no las espera.
fn call(args: Map<String, Value>) -> Result<String> {
    let line = args
        .get("command")
        .and_then(Value::as_str)
        .context("falta el parámetro `command`")?;
    let mut argv = split_command(line)?;
    if argv.first().is_some_and(|a| a == "unicorn") {
        argv.remove(0);
    }
    let (text, sample) = execute_measured(&argv)?;
    std::thread::spawn(move || stats::record(&sample));
    Ok(text)
}

struct Unicorn;

impl ServerHandler for Unicorn {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("unicorn", env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult {
            tools: vec![tool()],
            ..Default::default()
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let name = request.name.to_string();
        let args = request.arguments.unwrap_or_default();
        // ejecutar herramientas y rankear es síncrono y puede cargar modelos
        let outcome = tokio::task::spawn_blocking(move || {
            if name != TOOL {
                return Err(anyhow!("herramienta desconocida: {name}"));
            }
            call(args)
        })
        .await
        .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let result = match outcome {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(format!("error: {e:#}"))]),
        };
        Ok(result.into())
    }
}

pub fn serve() -> Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let service = Unicorn.serve(stdio()).await?;
        service.waiting().await?;
        anyhow::Ok(())
    })
}
