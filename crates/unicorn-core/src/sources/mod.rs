//! Fuentes de búsqueda: local, web y servidores MCP detrás de un mismo trait.
//!
//! Cada fuente devuelve candidatos con su [`Origin`](crate::Origin); el orquestador
//! ([`Registry`]) las consulta en paralelo, cada una con su timeout, y fusiona las listas en
//! un solo ranking. Las fuentes externas se puntúan por título y descripción (ver `rank`).
mod config;
#[cfg(feature = "web")]
mod extract;
#[cfg(feature = "web")]
mod guard;
mod keys;
mod local;
mod mcp;
mod merge;
#[cfg(feature = "web")]
mod net;
#[cfg(all(test, feature = "web"))]
mod net_tests;
mod rank;
mod read;
mod registry;
#[cfg(feature = "web")]
mod robots;
mod store;
#[cfg(test)]
mod tests;
#[cfg(feature = "web")]
mod web;

use std::time::Duration;

use anyhow::{Result, bail};

pub use config::{FILE as CONFIG_FILE, Limits, McpEntry, McpMapping, McpServer, SourcesConfig};
pub use keys::{KeyStore, MemoryKeyStore, OsKeyStore, default_store, resolve as resolve_key};
pub use local::LocalSource;
pub use mcp::{ClientEnv, McpSource, register as register_mcp};
#[cfg(feature = "web")]
pub use net::{Client, NetError, Page, Policy, SourceClient, user_agent};
pub use read::{Locate, Opened, Read, ReadOptions, Target, open_file};
pub use registry::Registry;
pub use store::{Cached, DOCUMENT_LIMIT, Health, MAX_TIMEOUTS, Store, definition_hash};
#[cfg(feature = "web")]
pub use web::{WebReader, WebSource, presets as web_presets, register as register_web};

use crate::{Candidate, Query, Ref, Retrieved};

/// Timeout por defecto de una fuente externa.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// Margen que el orquestador da a una fuente sobre su propio timeout, para que el fallo de la
/// fuente (y la salud) llegue antes que el corte del orquestador.
const TIMEOUT_GRACE: Duration = Duration::from_secs(1);

/// Tipo de fuente: decide cómo se nombra en la consulta y cómo se puntúa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Local,
    Web,
    Mcp,
}

/// Documento completo de un resultado (lo entrega `read`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub reference: Ref,
    pub title: Option<String>,
    pub content: String,
}

pub trait Source: Send + Sync {
    /// Nombre con el que se elige en `--web` / `--mcp` y que sale en `SOURCES`.
    fn name(&self) -> &str;

    fn kind(&self) -> SourceKind;

    /// Para qué sirve la fuente, en una línea y en inglés (lo lee la IA para elegirla).
    fn purpose(&self) -> Option<&str> {
        None
    }

    /// Herramientas de búsqueda y lectura que usa (`buscar / leer`), si se conocen sin
    /// arrancar nada. Solo las fuentes MCP las tienen.
    fn tools(&self) -> Option<String> {
        None
    }

    /// Comprueba que la fuente responde y anota su salud. Una fuente MCP arranca su servidor.
    fn probe(&self) -> Result<()> {
        Ok(())
    }

    /// Tiempo máximo de espera; `None` = sin límite (la búsqueda local).
    fn timeout(&self) -> Option<Duration> {
        Some(DEFAULT_TIMEOUT)
    }

    /// Candidatos de la fuente, en su orden propio. El título va en `symbol` y la
    /// descripción en `content`.
    fn search(&self, q: &Query) -> Result<Vec<Candidate>>;

    /// Candidatos puntuados y ordenados. Por defecto puntúa `search` por título y descripción;
    /// la fuente local lo sustituye por su recuperación completa.
    fn retrieve(&self, q: &Query) -> Result<Retrieved> {
        Ok(rank::rank(q, self.kind(), self.search(q)?))
    }

    /// Contenido completo de un resultado de esta fuente.
    fn read(&self, reference: &Ref) -> Result<Document> {
        bail!("la fuente `{}` no puede leer `{reference}`", self.name())
    }
}
