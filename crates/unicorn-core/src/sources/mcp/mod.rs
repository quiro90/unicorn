//! Servidores MCP externos como fuente de búsqueda.
//!
//! Las definiciones salen de `sources.toml` y, con menos prioridad, de la configuración de
//! los clientes de IA (ver [`discover`]). Solo se usa stdio. Una búsqueda arranca el
//! servidor, usa su herramienta de búsqueda (elegida por [`mapping`]) y lo cierra.
//!
//! El `env` del servidor va solo al proceso hijo: no se escribe en `sources.db`, ni en los
//! mensajes (se tapa si el servidor lo repite) ni en la salida; el hash de salud usa solo
//! los nombres de sus variables.
mod client;
mod discover;
mod expand;
mod mapping;

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use rmcp::{Peer, RoleClient};

pub use discover::ClientEnv;

use self::client::{Failure, invoke, session};
use self::discover::{Definition, discover};
use self::expand::{Expanded, expand};
use super::rank::rank;
use super::{
    Cached, Document, KeyStore, Limits, McpServer, Registry, Source, SourceKind, SourcesConfig,
    Store, TIMEOUT_GRACE, definition_hash,
};
use crate::{Candidate, Query, Ref, Retrieved};

/// Motivo con el que queda desactivado un servidor remoto.
const REMOTE_REASON: &str = "remoto: solo stdio";

/// Motivo con el que queda desactivado un servidor que pide autenticarse.
const AUTH_REASON: &str = "requiere autenticación";

/// Pistas, en minúsculas, de que un error pide autenticación.
const AUTH_HINTS: [&str; 5] = ["401", "unauthorized", "auth", "login", "token"];

/// Largo máximo de un mensaje de error del servidor, en caracteres.
const MAX_MESSAGE: usize = 200;

/// Los valores de `env` más cortos que esto no se tapan en los mensajes (taparían texto común).
const MIN_SECRET: usize = 4;

/// Cuánto vale el mapeo de herramientas que dejó la última prueba (`unicorn sources --refresh`).
const TOOLS_TTL: Duration = Duration::from_secs(7 * 24 * 3600);

/// Un servidor MCP listo para consultar. No se arranca hasta que se lo usa.
pub struct McpSource {
    name: String,
    server: McpServer,
    /// Para qué sirve, para la IA (ver [`Source::purpose`]).
    purpose: String,
    candidates: usize,
    timeout: Duration,
    store: Arc<Store>,
    /// Command + args + nombres del `env` (sin expandir): si cambia, la salud guardada deja
    /// de valer.
    hash: String,
    /// Avisos de la expansión de `${VAR}` (variables sin definir), que salen con cada búsqueda.
    notices: Vec<String>,
}

/// Herramientas de búsqueda y de lectura de un servidor.
struct Tools {
    search: String,
    read: Option<String>,
}

impl Tools {
    /// `buscar / leer`, o solo `buscar` si no tiene lectura.
    fn label(&self) -> String {
        match &self.read {
            Some(read) => format!("{} / {read}", self.search),
            None => self.search.clone(),
        }
    }

    /// Una línea por herramienta: es lo que se guarda en la caché.
    fn encode(&self) -> String {
        format!(
            "{}\n{}",
            self.search,
            self.read.as_deref().unwrap_or_default()
        )
    }

    fn decode(text: &str) -> Option<Self> {
        let (search, read) = text.split_once('\n')?;
        Some(Self {
            search: search.to_owned(),
            read: Some(read.to_owned()).filter(|r| !r.is_empty()),
        })
    }
}

/// Qué salió mal con un servidor y qué consecuencia tiene para su salud.
#[derive(Debug)]
enum Fault {
    Timeout,
    /// Pide autenticarse: queda desactivado.
    Auth,
    /// No arranca o su `initialize` falla: queda desactivado.
    Unusable(String),
    /// La llamada falló: la salud no cambia.
    Failed(String),
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Timeout => f.write_str("timeout"),
            Fault::Auth => f.write_str(AUTH_REASON),
            Fault::Unusable(text) | Fault::Failed(text) => f.write_str(text),
        }
    }
}

impl std::error::Error for Fault {}

impl McpSource {
    pub fn new(name: &str, server: McpServer, store: Arc<Store>, limits: &Limits) -> Self {
        let names: Vec<&str> = server.env.keys().map(String::as_str).collect();
        let definition = format!(
            "{}\0{}\0{}",
            server.command,
            server.args.join("\0"),
            names.join("\0")
        );
        let mut source = Self {
            name: name.to_owned(),
            server,
            purpose: String::new(),
            candidates: limits.candidates,
            timeout: limits.timeout,
            store,
            hash: definition_hash(&definition),
            notices: vec![],
        };
        source.purpose = match source.known_tools() {
            Some(tools) => format!("External MCP server {name}: {}", tools.search),
            None => format!("External MCP server {name}"),
        };
        source
    }

    /// Lanza el servidor con las variables ya expandidas; el hash sigue siendo el de la
    /// definición original, así los valores nunca entran en él.
    fn expanded(mut self, expansion: Expanded) -> Self {
        self.server = expansion.server;
        self.notices = expansion.warnings;
        self
    }

    /// Las herramientas que se conocen sin arrancar el servidor: las del mapeo de
    /// `sources.toml` o, si no están, las que dejó la última prueba.
    fn known_tools(&self) -> Option<Tools> {
        let mapping = &self.server.mapping;
        if let Some(search) = &mapping.tool {
            return Some(Tools {
                search: search.clone(),
                read: mapping.read_tool.clone(),
            });
        }
        let cached = self
            .store
            .cache_get(&self.health_key(), &self.hash)
            .ok()??;
        Tools::decode(&String::from_utf8(cached.body).ok()?)
    }

    /// Clave de la salud en `sources.db`: no choca con una fuente web del mismo nombre.
    pub fn health_key(&self) -> String {
        format!("mcp:{}", self.name)
    }

    pub fn hash(&self) -> &str {
        &self.hash
    }

    /// Corre `op` en una sesión del servidor y anota el resultado en la salud.
    fn run<T>(&self, op: impl AsyncFnOnce(&Peer<RoleClient>) -> Result<T>) -> Result<T> {
        let outcome = session(&self.server, self.timeout, op).map_err(|f| self.judge(f));
        // La salud es un dato auxiliar: si no se puede anotar, la búsqueda sigue.
        let _ = self.record(&outcome);
        Ok(outcome?)
    }

    fn judge(&self, failure: Failure) -> Fault {
        match failure {
            Failure::Timeout => Fault::Timeout,
            Failure::Start(text) | Failure::Call(text) if looks_like_auth(&text) => Fault::Auth,
            Failure::Start(text) => Fault::Unusable(self.safe(&text)),
            Failure::Call(text) => Fault::Failed(self.safe(&text)),
        }
    }

    fn record<T>(&self, outcome: &Result<T, Fault>) -> Result<()> {
        let (key, hash) = (self.health_key(), &self.hash);
        match outcome {
            Ok(_) => self.store.record_ok(&key, hash),
            Err(Fault::Timeout) => self.store.record_timeout(&key, hash),
            Err(Fault::Auth) => self.store.disable(&key, hash, AUTH_REASON),
            Err(Fault::Unusable(reason)) => self.store.disable(&key, hash, reason),
            Err(Fault::Failed(_)) => Ok(()),
        }
    }

    /// Mensaje del servidor apto para mostrar y guardar: corto y sin los valores del `env`.
    fn safe(&self, text: &str) -> String {
        let secrets = self.server.env.values().filter(|v| v.len() >= MIN_SECRET);
        let hidden = secrets.fold(text.to_owned(), |text, secret| text.replace(secret, "***"));
        let mut hidden: String = hidden.chars().take(MAX_MESSAGE).collect();
        hidden.retain(|c| !c.is_control() || c == ' ');
        hidden
    }
}

fn looks_like_auth(text: &str) -> bool {
    let text = text.to_lowercase();
    AUTH_HINTS.iter().any(|hint| text.contains(hint))
}

impl Source for McpSource {
    fn name(&self) -> &str {
        &self.name
    }

    fn kind(&self) -> SourceKind {
        SourceKind::Mcp
    }

    fn purpose(&self) -> Option<&str> {
        Some(&self.purpose)
    }

    fn tools(&self) -> Option<String> {
        Some(self.known_tools()?.label())
    }

    /// Arranca el servidor, elige sus herramientas y las guarda para `tools`.
    fn probe(&self) -> Result<()> {
        let mapping = &self.server.mapping;
        let tools = self.run(async |peer| {
            let listed = peer.list_all_tools().await?;
            Ok(Tools {
                search: mapping::search_call(&listed, mapping)?.tool,
                read: mapping::read_call(&listed, mapping).ok().map(|c| c.tool),
            })
        })?;
        let cached = Cached {
            body: tools.encode().into_bytes(),
            truncated: false,
            content_type: None,
        };
        self.store
            .cache_put(&self.health_key(), &self.hash, &cached, TOOLS_TTL)
    }

    fn timeout(&self) -> Option<Duration> {
        Some(self.timeout + TIMEOUT_GRACE)
    }

    fn retrieve(&self, q: &Query) -> Result<Retrieved> {
        let mut found = rank(q, self.kind(), self.search(q)?);
        found.warnings.extend(self.notices.iter().cloned());
        Ok(found)
    }

    fn search(&self, q: &Query) -> Result<Vec<Candidate>> {
        let mapping = &self.server.mapping;
        let found = self.run(async |peer| {
            let tools = peer.list_all_tools().await?;
            let call = mapping::search_call(&tools, mapping)?;
            let result = invoke(peer, &call, q.text.trim()).await?;
            Ok(mapping::candidates(&self.name, &result, mapping))
        })?;
        Ok(found.into_iter().take(self.candidates).collect())
    }

    fn read(&self, reference: &Ref) -> Result<Document> {
        let id = mapping::id_of(reference.as_str(), &self.name)?;
        let mapping = &self.server.mapping;
        let content = self.run(async |peer| {
            let tools = peer.list_all_tools().await?;
            let call = mapping::read_call(&tools, mapping)?;
            Ok(mapping::text_of(&invoke(peer, &call, id).await?))
        })?;
        Ok(Document {
            reference: reference.clone(),
            title: None,
            content,
        })
    }
}

/// Registra los servidores MCP que `sources.toml` y los clientes de `env` definen, desde el
/// proyecto de `start` (la definición de `sources.toml` gana; una entrada sin `command` toma la
/// del cliente; si `sources.toml` define `mcp`, solo los que lista). Los remotos y los que la salud
/// del `store` dejó desactivados no se ofrecen: pedirlos explica el motivo. Un valor de `env` `key:ID`
/// se toma de `keys`; si no existe, el servidor queda desactivado.
pub fn register(
    registry: &mut Registry,
    store: Arc<Store>,
    config: &SourcesConfig,
    env: &ClientEnv,
    keys: &dyn KeyStore,
    start: &Path,
) -> Result<()> {
    let mut servers = discover(env, start);
    // Con `mcp` en `sources.toml` solo se ofrecen los servidores que lista.
    if let Some(chosen) = &config.mcp {
        servers.retain(|name, _| chosen.contains_key(name));
    }
    for (name, entry) in config.mcp.iter().flatten() {
        match (entry.server(), servers.get_mut(name)) {
            (Some(server), _) => {
                servers.insert(name.clone(), Definition::Stdio(Box::new(server)));
            }
            // Referencia a un servidor de un cliente: la definición sigue ahí; se aplica el
            // `mapping` y el `env` de la entrada pisa el del cliente (típicamente `key:ID`).
            // Si el cliente ya no lo tiene, no hay nada que ofrecer.
            (None, Some(Definition::Stdio(found))) => {
                found.mapping = entry.mapping.clone();
                found.env.extend(entry.env.clone());
            }
            (None, _) => {}
        }
    }
    for (name, definition) in servers {
        let Definition::Stdio(server) = definition else {
            registry.disable(SourceKind::Mcp, &name, REMOTE_REASON);
            continue;
        };
        let expansion = match expand(&server, &env.variables, keys) {
            Ok(expansion) => expansion,
            Err(reason) => {
                registry.disable(SourceKind::Mcp, &name, &reason);
                continue;
            }
        };
        let source =
            McpSource::new(&name, *server, Arc::clone(&store), &config.limits).expanded(expansion);
        let health = store.health(&source.health_key(), source.hash())?;
        if health.disabled {
            registry.disable(SourceKind::Mcp, &name, &health.reason);
        } else {
            registry.register(source);
        }
    }
    Ok(())
}
