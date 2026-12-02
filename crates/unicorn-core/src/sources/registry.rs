//! Registro de fuentes y orquestador: elige lo nombrado en la consulta, lo consulta en
//! paralelo con el timeout de cada fuente y fusiona los resultados.
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Instant;

use anyhow::{Result, bail};

use super::merge::merge;
use super::{Source, SourceKind};
use crate::{Query, Retrieved, SourceStatus};

/// Una fuente que existe pero no se ofrece, y por qué.
struct Disabled {
    kind: SourceKind,
    name: String,
    reason: String,
}

/// Fuentes externas disponibles. La CLI registra las reales; los tests, fuentes falsas.
#[derive(Default)]
pub struct Registry {
    sources: Vec<Arc<dyn Source>>,
    /// Fuentes que existen pero la salud dejó desactivadas.
    disabled: Vec<Disabled>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, source: impl Source + 'static) {
        self.sources.push(Arc::new(source));
    }

    /// Anota una fuente desactivada: no se ofrece, pero pedirla explica por qué.
    pub fn disable(&mut self, kind: SourceKind, name: &str, reason: &str) {
        self.disabled.push(Disabled {
            kind,
            name: name.to_owned(),
            reason: reason.to_owned(),
        });
    }

    /// Las fuentes registradas de un tipo, en el orden de registro.
    pub fn sources(&self, kind: SourceKind) -> impl Iterator<Item = &dyn Source> {
        let of_kind = move |s: &&Arc<dyn Source>| s.kind() == kind;
        self.sources.iter().filter(of_kind).map(|s| s.as_ref())
    }

    /// Nombre y motivo de las fuentes desactivadas de un tipo.
    pub fn disabled(&self, kind: SourceKind) -> impl Iterator<Item = (&str, &str)> {
        let of_kind = move |d: &&Disabled| d.kind == kind;
        let found = self.disabled.iter().filter(of_kind);
        found.map(|d| (d.name.as_str(), d.reason.as_str()))
    }

    /// La fuente `name` de tipo `kind`; si no existe, el error dice por qué o lista las
    /// disponibles.
    fn find(&self, kind: SourceKind, flag: &str, name: &str) -> Result<Arc<dyn Source>> {
        let found = self
            .sources
            .iter()
            .find(|s| s.kind() == kind && s.name() == name);
        if let Some(source) = found {
            return Ok(Arc::clone(source));
        }
        if let Some((_, reason)) = self.disabled(kind).find(|(n, _)| *n == name) {
            bail!("fuente `{name}` desactivada por un rato: {reason}")
        }
        let names: Vec<&str> = self.sources(kind).map(Source::name).collect();
        let available = if names.is_empty() {
            "ninguna".to_owned()
        } else {
            names.join(", ")
        };
        bail!("fuente desconocida `{name}` en {flag}; disponibles: {available}")
    }

    /// Fuentes que busca `q`: lo nombrado en `web` y, si no hay nada nombrado o se pasó una
    /// ruta, el proyecto local (primero).
    fn select(&self, q: &Query, local: Arc<dyn Source>) -> Result<Vec<Arc<dyn Source>>> {
        let named = !q.web.is_empty();
        let mut selected = vec![];
        if !q.paths.is_empty() || !named {
            selected.push(local);
        }
        for name in &q.web {
            let source = self.find(SourceKind::Web, "web", name)?;
            if !selected.iter().any(|s| Arc::ptr_eq(s, &source)) {
                selected.push(source);
            }
        }
        Ok(selected)
    }

    /// Busca en las fuentes que nombra `q`. Con solo local, es su recuperación tal cual;
    /// con más, el fallo de una fuente no rompe la búsqueda: queda en `Retrieved::sources`.
    pub fn retrieve(&self, q: &Query, local: Arc<dyn Source>) -> Result<Retrieved> {
        let selected = self.select(q, local)?;
        if let [only] = selected.as_slice()
            && only.kind() == SourceKind::Local
        {
            return only.retrieve(q);
        }
        let mut statuses = vec![];
        let mut lists = vec![];
        let mut warnings = vec![];
        for (source, outcome) in selected.iter().zip(run(&selected, q)) {
            let settled = self.settle(source.as_ref(), outcome);
            statuses.push(settled.status);
            lists.extend(settled.lists);
            warnings.extend(settled.warnings);
        }
        let mut merged = merge(lists);
        merged.sources = statuses;
        merged.warnings.extend(warnings);
        Ok(merged)
    }

    /// Cierra la consulta de una fuente: su estado y su lista para la fusión.
    fn settle(&self, source: &dyn Source, outcome: Result<Retrieved, String>) -> Settled {
        let name = source.name();
        let warnings = vec![];
        let status = match &outcome {
            Ok(found) => SourceStatus::found(name, found.ranked.len()),
            Err(reason) => SourceStatus::failed(name, reason),
        };
        let lists: Vec<Retrieved> = outcome.into_iter().collect();
        Settled {
            status,
            lists,
            warnings,
        }
    }
}

/// Lo que aporta una fuente a la fusión.
struct Settled {
    status: SourceStatus,
    lists: Vec<Retrieved>,
    warnings: Vec<String>,
}

/// Consulta todas las fuentes a la vez; cada una responde dentro de su timeout o falla.
fn run(sources: &[Arc<dyn Source>], q: &Query) -> Vec<Result<Retrieved, String>> {
    let started = Instant::now();
    let pending: Vec<_> = sources
        .iter()
        .map(|source| {
            let (tx, rx) = mpsc::channel();
            let (worker, query) = (Arc::clone(source), q.clone());
            thread::spawn(move || {
                let _ = tx.send(worker.retrieve(&query));
            });
            (source, rx)
        })
        .collect();
    pending
        .into_iter()
        .map(|(source, rx)| {
            let reply = match source.timeout() {
                Some(limit) => rx.recv_timeout(limit.saturating_sub(started.elapsed())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match reply {
                Ok(found) => found.map_err(|e| e.to_string()),
                Err(RecvTimeoutError::Timeout) => Err("timeout".to_owned()),
                Err(RecvTimeoutError::Disconnected) => Err("falló".to_owned()),
            }
        })
        .collect()
}
