//! Fuentes de búsqueda: local y web detrás de un mismo trait.
//!
//! Cada fuente devuelve candidatos con su [`Origin`](crate::Origin); el orquestador
//! ([`Registry`]) las consulta en paralelo, cada una con su timeout, y fusiona las listas en
//! un solo ranking. Las fuentes externas se puntúan por título y descripción (ver `rank`).
pub mod answers;
pub mod apis;
pub(crate) mod extract;
mod guard;
mod keys;
mod local;
mod merge;
mod net;
#[cfg(test)]
mod net_tests;
mod penalty;
mod rank;
mod registry;
mod robots;
mod sse;
mod store;
#[cfg(test)]
mod tests;
pub(crate) mod web;

use std::time::Duration;

use anyhow::Result;

pub(crate) use keys::Auth;
pub use keys::{KeyStore, MemoryKeyStore, default_store};
pub(crate) use local::LocalSource;
pub use net::Client;
pub(crate) use net::{NetError, Policy, SourceClient};
pub(crate) use penalty::google as google_failure;
pub use penalty::{Classifier, Failure, Penalties};
pub use registry::Registry;
pub(crate) use sse::read_chat;
pub(crate) use store::definition_hash;
pub use store::{Store, WebLogContext, WebLogEntry};
pub use web::{
    PAID as PAID_CHAIN, PaidChain, WebReader, WebSource, html_document, keyed as keyed_engines,
    presets as web_presets, register as register_web, register_with_log as register_web_with_log,
};

use crate::{Candidate, Query, Retrieved};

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
    /// `id` de los títulos de la página: `(texto del título, id)`, para las anclas.
    pub anchors: Vec<(String, String)>,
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
