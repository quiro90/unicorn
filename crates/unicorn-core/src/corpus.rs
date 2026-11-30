//! De dónde salen los archivos que procesa la recuperación: el disco (búsqueda
//! directa) o el índice con el disco para los archivos obsoletos. Ambos
//! entregan lo mismo (`Loaded`) a un único código de fragmentación y puntuación.
use std::collections::BTreeSet;
use std::fs;

use anyhow::Result;
use rayon::prelude::*;

use crate::index::{self, FileKind, FileState, Index};
use crate::model::Filters;
use crate::model::Query;
use crate::prefilter::Prefilter;
use crate::syntax::Structure;
use crate::walk::{MAX_FILE_BYTES, SourceFile, walk_all};

/// Bytes iniciales que se inspeccionan para detectar archivos binarios.
const BINARY_PROBE: usize = 8 * 1024;

/// El archivo supera el tamaño máximo legible.
pub(crate) fn is_large(size: u64) -> bool {
    size > MAX_FILE_BYTES
}

/// Hay bytes nulos al principio: no es texto.
pub(crate) fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_PROBE).any(|&b| b == 0)
}

/// Texto UTF-8 con pérdida, sin copiar si ya era válido.
pub(crate) fn decode(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// Texto de un archivo y su esquema estructural (por calcular o ya guardado).
pub struct FileText {
    pub text: String,
    pub structure: Structure,
    pub(crate) line_tokens: Option<String>,
}

/// Lo que se sabe de un archivo al procesarlo.
pub enum Loaded {
    Large,
    Binary,
    Text(FileText),
}

/// Trabajo de un archivo dentro de `process`.
enum Job {
    /// Leer del disco (búsqueda directa o archivo obsoleto del índice).
    Disk,
    /// Ya resuelto con el índice.
    Ready(Loaded),
}

enum Backend {
    Direct,
    Indexed {
        index: Index,
        /// Un estado por cada archivo de `Corpus::files`, en el mismo orden.
        states: Vec<FileState>,
    },
}

/// Los archivos de una búsqueda y la forma de leerlos.
pub struct Corpus {
    files: Vec<SourceFile>,
    backend: Backend,
    warnings: Vec<String>,
    filters: Option<Filters>,
    partial: bool,
}

impl Corpus {
    /// Recorre los archivos de la consulta y, si hay un índice utilizable que
    /// cubre las rutas buscadas, lo compara con ellos (solo metadatos).
    pub fn open(q: &Query) -> Result<Corpus> {
        let walked = walk_all(q, q.deadline)?;
        let (files, filters, partial) = (walked.files, walked.filters, walked.partial);
        let mut warnings = Vec::new();
        let backend = match open_index(q, &files) {
            Ok(Some(backend)) => backend,
            Ok(None) => Backend::Direct,
            Err(e) => {
                warnings.push(format!("index ignored: {e:#}"));
                Backend::Direct
            }
        };
        Ok(Corpus {
            files,
            backend,
            warnings,
            filters,
            partial,
        })
    }

    /// Archivos que devolvió el recorrido, ordenados por ruta de salida.
    pub fn files(&self) -> &[SourceFile] {
        &self.files
    }

    /// Texto completo para detail=full, de la misma fuente que el fragmento.
    pub fn whole_text(&self, path: &str) -> Option<String> {
        let i = self
            .files
            .binary_search_by(|f| f.display.as_str().cmp(path))
            .ok()?;
        if let Backend::Indexed { index, states } = &self.backend
            && let FileState::Fresh {
                id,
                kind: FileKind::Text,
            } = states[i]
            && let Ok(text) = index.text(id)
        {
            return Some(text);
        }
        fs::read(&self.files[i].abs).ok().map(decode)
    }

    /// Archivos nuevos o modificados desde el último índice (0 sin índice).
    pub fn stale(&self) -> usize {
        match &self.backend {
            Backend::Direct => 0,
            Backend::Indexed { states, .. } => states.iter().filter(|s| s.is_stale()).count(),
        }
    }

    /// Avisos de la apertura (índice descartado y por qué).
    /// Filtros de ruta aplicados al recorrido (`None` sin `--include`/`--exclude`).
    pub fn filters(&self) -> Option<&Filters> {
        self.filters.as_ref()
    }

    /// El recorrido se cortó por el plazo de la consulta.
    pub fn partial(&self) -> bool {
        self.partial
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Aplica `f` a cada archivo (salvo los de `skip`, por ruta de salida), en
    /// orden de recorrido y en paralelo. Con índice, solo se cargan los
    /// archivos que pasan el `prefilter` (más los obsoletos, que se leen del disco).
    pub fn process<R: Send>(
        &self,
        prefilter: &Prefilter,
        skip: &BTreeSet<&str>,
        f: impl Fn(&SourceFile, Loaded) -> R + Sync,
    ) -> Vec<R> {
        let jobs = self.jobs(prefilter, skip);
        let files = &self.files;
        jobs.into_par_iter()
            .filter_map(|(i, job)| {
                let file = &files[i];
                let loaded = match job {
                    Job::Disk => read_from_disk(file)?,
                    Job::Ready(loaded) => loaded,
                };
                Some(f(file, loaded))
            })
            .collect()
    }

    fn jobs(&self, prefilter: &Prefilter, skip: &BTreeSet<&str>) -> Vec<(usize, Job)> {
        let wanted = |i: usize| !skip.contains(self.files[i].display.as_str());
        match &self.backend {
            Backend::Direct => (0..self.files.len())
                .filter(|&i| wanted(i))
                .map(|i| (i, Job::Disk))
                .collect(),
            Backend::Indexed { index, states } => {
                // un fallo del índice nunca rompe la búsqueda: se lee del disco
                let candidates = index.matching(prefilter).unwrap_or(None);
                let selected: Vec<_> = (0..self.files.len())
                    .filter(|&i| wanted(i))
                    .filter(|&i| {
                        !matches!(states[i], FileState::Fresh { id, kind: FileKind::Text, .. }
                            if candidates.as_ref().is_some_and(|c| !c.contains(&id)))
                    })
                    .collect();
                let ids: Vec<_> = selected
                    .iter()
                    .filter_map(|&i| match states[i] {
                        FileState::Fresh {
                            id,
                            kind: FileKind::Text,
                            ..
                        } => Some(id),
                        _ => None,
                    })
                    .collect();
                let mut loaded = if ids.is_empty() {
                    Default::default()
                } else {
                    index.load(&ids).unwrap_or_default()
                };
                selected
                    .into_iter()
                    .map(|i| {
                        let job = match states[i] {
                            FileState::Fresh {
                                kind: FileKind::Large,
                                ..
                            } => Job::Ready(Loaded::Large),
                            FileState::Fresh {
                                kind: FileKind::Binary,
                                ..
                            } => Job::Ready(Loaded::Binary),
                            FileState::Fresh {
                                kind: FileKind::Text,
                                id,
                                ..
                            } => match loaded.remove(&id) {
                                Some(text) => Job::Ready(Loaded::Text(text)),
                                None => Job::Disk,
                            },
                            FileState::Fresh {
                                kind: FileKind::Unreadable,
                                ..
                            }
                            | FileState::Modified
                            | FileState::New => Job::Disk,
                        };
                        (i, job)
                    })
                    .collect()
            }
        }
    }
}

/// Abre el índice si existe, es de esta versión y cubre las rutas buscadas.
fn open_index(q: &Query, files: &[SourceFile]) -> Result<Option<Backend>> {
    let Some(db) = index::locate(q) else {
        return Ok(None);
    };
    let index = Index::open(&db)?;
    if !index.covers(q) {
        return Ok(None);
    }
    let states = index.classify(files)?;
    Ok(Some(Backend::Indexed { index, states }))
}

/// Lee y clasifica un archivo del disco; `None` si no se puede leer.
fn read_from_disk(f: &SourceFile) -> Option<Loaded> {
    if is_large(f.size) {
        return Some(Loaded::Large);
    }
    let bytes = fs::read(&f.abs).ok()?;
    if is_binary(&bytes) {
        return Some(Loaded::Binary);
    }
    Some(Loaded::Text(FileText {
        text: decode(bytes),
        structure: Structure::Parse,
        line_tokens: None,
    }))
}
