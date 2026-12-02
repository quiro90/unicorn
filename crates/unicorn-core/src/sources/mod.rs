//! Fuentes de búsqueda: local y web detrás de un mismo trait.
//!
//! Cada fuente devuelve candidatos con su [`Origin`](crate::Origin); el orquestador
//! ([`Registry`]) las consulta en paralelo, cada una con su timeout, y fusiona las listas en
//! un solo ranking. Las fuentes externas se puntúan por título y descripción (ver `rank`).
#[cfg(feature = "web")]
pub(crate) mod extract;
#[cfg(feature = "web")]
mod guard;
mod keys;
mod local;
mod merge;
#[cfg(feature = "web")]
mod net;
#[cfg(all(test, feature = "web"))]
mod net_tests;
mod rank;
mod registry;
#[cfg(feature = "web")]
mod robots;
mod store;
#[cfg(test)]
mod tests;
#[cfg(feature = "web")]
pub(crate) mod web;

use std::time::Duration;

use anyhow::Result;

pub use keys::{KeyStore, MemoryKeyStore, OsKeyStore, default_store, resolve as resolve_key};
pub use local::LocalSource;
#[cfg(feature = "web")]
pub use net::{Client, NetError, Page, Policy, SourceClient, user_agent};
pub use registry::Registry;
pub use store::{Cached, DISABLED_FOR, Health, MAX_TIMEOUTS, Store, definition_hash};
#[cfg(feature = "web")]
pub use web::{WebReader, WebSource, presets as web_presets, register as register_web};

use crate::{Candidate, Query, Retrieved};

/// Timeout por defecto de una fuente externa.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// Margen que el orquestador da a una fuente sobre su propio timeout, para que el fallo de la
/// fuente (y la salud) llegue antes que el corte del orquestador.
#[cfg(feature = "web")]
const TIMEOUT_GRACE: Duration = Duration::from_secs(1);

/// Tipo de fuente: decide cómo se nombra en la consulta y cómo se puntúa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Local,
    Web,
}

/// Página leída por [`WebReader`]: título (si lo tiene), texto (Markdown si era HTML), lo que
/// se omitió y los enlaces de la página.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    pub url: String,
    pub title: Option<String>,
    pub content: String,
    pub warnings: Vec<String>,
    /// Imágenes, videos y gráficos que el extractor quitó.
    pub images: usize,
    /// Enlaces de la página, con la URL ya absoluta y sin fragmento: `(texto, url)`.
    pub links: Vec<(String, String)>,
    /// El contenido vino como JSON (una línea `clave: valor` por campo).
    pub json: bool,
}

pub trait Source: Send + Sync {
    /// Nombre con el que se elige la fuente.
    fn name(&self) -> &str;

    fn kind(&self) -> SourceKind;

    /// Para qué sirve la fuente, en una línea y en inglés (lo lee la IA para elegirla).
    fn purpose(&self) -> Option<&str> {
        None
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
        Ok(rank::rank(q, self.search(q)?))
    }
}
