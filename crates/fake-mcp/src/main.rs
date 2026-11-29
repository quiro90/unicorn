//! Servidor MCP falso por stdio para las pruebas de las fuentes MCP de Unicorn.
//!
//! La variante se elige con el primer argumento:
//! - `json`: `search_items` devuelve `structuredContent` con objetos; `get_item` lee uno.
//! - `text`: `search_docs` devuelve un bloque de texto plano por resultado.
//! - `auth`: lista las herramientas, pero toda llamada falla con un 401.
//! - `write`: solo expone `delete_search`, una herramienta de escritura que nunca se elige.
//! - `hang`: no contesta nunca (el cliente tiene que cortar por tiempo).
//!
//! Si `FAKE_TOKEN` está definida, `json` lo avisa en la descripción sin repetir su valor
//! (así las pruebas ven que el `env` llegó al proceso sin que el valor salga de él). Además de
//! sus herramientas de lectura, `json` expone `delete_item`, que tampoco se elige jamás.
use std::sync::Arc;

use anyhow::{Result, bail};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    Implementation, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    Tool,
};
use rmcp::service::RequestContext;
use rmcp::transport::stdio;
use rmcp::{RoleServer, ServerHandler, ServiceExt};
use serde_json::{Map, Value, json};

#[derive(Clone, Copy)]
enum Variant {
    Json,
    Text,
    Auth,
    Write,
}

struct Fake(Variant);

/// Esquema de una herramienta con un único parámetro de texto obligatorio.
fn schema(param: &str) -> Arc<Map<String, Value>> {
    let Value::Object(map) = json!({
        "type": "object",
        "properties": { param: {"type": "string"} },
        "required": [param],
    }) else {
        unreachable!("literal de objeto")
    };
    Arc::new(map)
}

fn tools(variant: Variant) -> Vec<Tool> {
    match variant {
        Variant::Text => vec![Tool::new("search_docs", "Search the docs", schema("query"))],
        Variant::Write => vec![Tool::new(
            "delete_search",
            "Delete a saved search",
            schema("query"),
        )],
        Variant::Json | Variant::Auth => vec![
            Tool::new("delete_item", "Delete one issue", schema("id")),
            Tool::new("search_items", "Search the issue tracker", schema("query")),
            Tool::new("get_item", "Read one issue", schema("id")),
        ],
    }
}

fn items() -> Value {
    let described = if std::env::var_os("FAKE_TOKEN").is_some() {
        "Retries the billing job twice (token received)"
    } else {
        "Retries the billing job twice"
    };
    json!({
        "results": [
            {"id": "PROJ-1", "title": "Billing retry bug", "url": "https://fake.test/PROJ-1", "description": described},
            {"id": "PROJ-2", "title": "Billing invoice export", "url": "https://fake.test/PROJ-2", "description": "Exports invoices as CSV"},
            {"id": "PROJ-3", "title": "Unrelated chore", "description": "Nothing to see"}
        ]
    })
}

fn call(variant: Variant, request: CallToolRequestParams) -> CallToolResult {
    let text = |text: &str| CallToolResult::success(vec![ContentBlock::text(text)]);
    match (variant, request.name.as_ref()) {
        (Variant::Auth, _) => {
            CallToolResult::error(vec![ContentBlock::text("401 Unauthorized: login required")])
        }
        (Variant::Json, "search_items") => CallToolResult::structured(items()),
        (Variant::Json, "get_item") => {
            let id = request
                .arguments
                .and_then(|a| a.get("id")?.as_str().map(str::to_owned))
                .unwrap_or_default();
            text(&format!("Full body of {id}"))
        }
        (Variant::Text, "search_docs") => CallToolResult::success(vec![
            ContentBlock::text("Billing guide\nHow to configure billing and invoices"),
            ContentBlock::text("Invoice formats\nPDF and CSV exports"),
        ]),
        _ => CallToolResult::error(vec![ContentBlock::text("unknown tool")]),
    }
}

impl ServerHandler for Fake {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("fake-mcp", "0.0.0"))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult {
            tools: tools(self.0),
            ..Default::default()
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        Ok(call(self.0, request).into())
    }
}

fn main() -> Result<()> {
    let variant = match std::env::args().nth(1).as_deref() {
        Some("json") => Variant::Json,
        Some("text") => Variant::Text,
        Some("auth") => Variant::Auth,
        Some("write") => Variant::Write,
        Some("hang") => loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        },
        other => bail!("variante desconocida: {other:?} (json, text, auth, write o hang)"),
    };
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            Fake(variant).serve(stdio()).await?.waiting().await?;
            anyhow::Ok(())
        })
}
