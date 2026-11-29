//! Cliente MCP por stdio: arranca el servidor como proceso hijo, hace `initialize`, corre una
//! operación y lo cierra. Cada sesión usa un runtime propio de un solo hilo, local a la
//! llamada: el resto del código es síncrono.
use std::ffi::OsString;
use std::process::Stdio;
use std::time::Duration;

use anyhow::Result;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::RunningService;
use rmcp::transport::TokioChildProcess;
use rmcp::{Peer, RoleClient, serve_client};
use tokio::process::Command;
use tokio::time::{Instant, timeout, timeout_at};

use super::mapping::{self, Call};
use crate::sources::McpServer;

/// Tiempo para que el servidor salga solo al cerrarle stdin; pasado, se lo mata.
const CLOSE_GRACE: Duration = Duration::from_secs(1);

/// Por qué no se pudo completar una sesión.
#[derive(Debug)]
pub(super) enum Failure {
    /// Se agotó el tiempo (arranque, `initialize` o la operación).
    Timeout,
    /// No arrancó o el `initialize` falló: el servidor no se puede usar.
    Start(String),
    /// Falló la operación (listar o llamar herramientas).
    Call(String),
}

type Service = RunningService<RoleClient, ()>;

/// Corre `op` contra el servidor, con `limit` para toda la sesión (sin contar el cierre).
pub(super) fn session<T>(
    server: &McpServer,
    limit: Duration,
    op: impl AsyncFnOnce(&Peer<RoleClient>) -> Result<T>,
) -> Result<T, Failure> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Failure::Start(format!("sin runtime: {e}")))?;
    runtime.block_on(async {
        let deadline = Instant::now() + limit;
        let mut service = timeout_at(deadline, connect(server))
            .await
            .map_err(|_| Failure::Timeout)??;
        let outcome = timeout_at(deadline, op(service.peer())).await;
        // El cierre ordenado (stdin) tiene su propio plazo; si no alcanza, el proceso hijo
        // muere al soltarlo (`kill_on_drop`).
        let _ = timeout(CLOSE_GRACE, service.close()).await;
        match outcome {
            Ok(result) => result.map_err(|e| Failure::Call(format!("{e:#}"))),
            Err(_) => Err(Failure::Timeout),
        }
    })
}

/// Arranca el servidor y completa el `initialize`. El `env` va solo al proceso hijo; su
/// stdin es el canal MCP (nunca el de la terminal) y su stderr se descarta.
async fn connect(server: &McpServer) -> Result<Service, Failure> {
    let mut command = Command::new(resolve(&server.command));
    command
        .args(&server.args)
        .envs(&server.env)
        .kill_on_drop(true);
    let (transport, _) = TokioChildProcess::builder(command)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Failure::Start(format!("no arranca `{}`: {e}", server.command)))?;
    serve_client((), transport)
        .await
        .map_err(|e| Failure::Start(format!("initialize falló: {e}")))
}

/// Llama a la herramienta con `input` como único argumento de texto. Una respuesta marcada
/// como error es un error.
pub(super) async fn invoke(
    peer: &Peer<RoleClient>,
    call: &Call,
    input: &str,
) -> Result<CallToolResult> {
    let mut params = CallToolRequestParams::new(call.tool.clone());
    params.arguments = Some(mapping::arguments(call, input));
    let result = peer.call_tool(params).await?;
    mapping::ensure_success(&result)?;
    Ok(result)
}

/// En Windows `npx` y similares son `.cmd`, que `CreateProcess` no busca solo: se resuelven
/// con `PATH` y `PATHEXT`.
#[cfg(windows)]
fn resolve(command: &str) -> OsString {
    use std::path::Path;

    let path = Path::new(command);
    if path.extension().is_some() || path.components().count() > 1 {
        return command.into();
    }
    let extensions = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    let dirs = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&dirs)
        .flat_map(|dir| {
            let extensions = extensions.split(';').filter(|e| !e.is_empty());
            extensions
                .map(|ext| dir.join(format!("{command}{ext}")))
                .collect::<Vec<_>>()
        })
        .find(|candidate| candidate.is_file())
        .map_or_else(|| command.into(), Into::into)
}

#[cfg(not(windows))]
fn resolve(command: &str) -> OsString {
    command.into()
}
