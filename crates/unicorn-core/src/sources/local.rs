use std::time::Duration;

use anyhow::Result;

use super::{Source, SourceKind};
use crate::neural::{self, NeuralOptions};
use crate::{Candidate, Query, Retrieved};

/// El proyecto local: envuelve la recuperación existente sin cambiarla.
pub struct LocalSource {
    options: NeuralOptions,
}

impl LocalSource {
    pub fn new(options: NeuralOptions) -> Self {
        Self { options }
    }
}

impl Source for LocalSource {
    fn name(&self) -> &str {
        "local"
    }

    fn kind(&self) -> SourceKind {
        SourceKind::Local
    }

    /// La búsqueda local recorre el proyecto: no se corta por tiempo.
    fn timeout(&self) -> Option<Duration> {
        None
    }

    fn search(&self, q: &Query) -> Result<Vec<Candidate>> {
        let found = self.retrieve(q)?;
        Ok(found.ranked.into_iter().map(|r| r.candidate).collect())
    }

    fn retrieve(&self, q: &Query) -> Result<Retrieved> {
        neural::retrieve(q, &self.options)
    }
}
