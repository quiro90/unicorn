//! Qué hay listo para procesar: compara cada historial con lo guardado, lee lo nuevo con los
//! secretos censurados y lo corta en bloques. Lo que no tiene nada listo queda anotado para la
//! próxima vez.
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::super::history::{self, Source};
use super::block::{self, Block};
use super::pipeline::Origin;
use super::redact::redact;
use super::store::{self, SourceRow, Store};
use super::transcript::{self, Message};

/// Palabras de un bloque, aproximadas: se corta entre intercambios, así que unos quedan más
/// cortos y alguno un poco más largo. Con 5.000 casi todos entran en el contexto de 16K con
/// lugar para el prompt y la respuesta; el que no entra se achica (`pipeline::fit`).
pub const BLOCK_WORDS: usize = 5_000;
/// Una sesión quieta este tiempo ya se puede procesar aunque el bloque no esté lleno.
const IDLE: u64 = 10 * 60;
/// Lo pendiente más viejo que esto se procesa igual (sesiones que nunca quedan quietas).
const MAX_PENDING_AGE: u64 = 4 * 60 * 60;

/// Un historial con bloques listos.
pub(super) struct Ready {
    pub source: Source,
    pub path: String,
    pub project: i64,
    pub session: String,
    /// Fecha del archivo (para procesar lo reciente primero).
    pub modified: u64,
    pub head_hash: u64,
    pub size: u64,
    /// Cada bloque con el offset donde sigue el historial después de él.
    pub blocks: Vec<(Block, u64)>,
    /// `true` si después del último bloque no queda nada sin leer.
    pub complete: bool,
}

impl Ready {
    pub fn origin(&self) -> Origin<'_> {
        Origin {
            agent: self.source.agent.name(),
            session: &self.session,
        }
    }
}

/// Lo nuevo de un historial desde lo guardado.
struct News {
    head_hash: u64,
    /// Desde dónde se leyó y hasta dónde.
    offset: u64,
    end: u64,
    size: u64,
    modified: u64,
    messages: Vec<Message>,
}

impl News {
    /// Leído entero: la próxima vez solo cuenta lo que se agregue.
    fn read_row(&self) -> SourceRow {
        SourceRow {
            head_hash: self.head_hash,
            offset: self.end,
            size: self.size,
            modified: self.modified,
        }
    }

    /// Nada listo todavía: el offset no avanza y tamaño y fecha en 0 lo vuelven a mirar.
    fn waiting_row(&self) -> SourceRow {
        SourceRow {
            head_hash: self.head_hash,
            offset: self.offset,
            size: 0,
            modified: 0,
        }
    }
}

/// Los historiales con bloques listos a la hora `now` (`home` y `env`, como `history::discover`).
pub(super) fn explore(
    store: &mut Store,
    home: &Path,
    env: &dyn Fn(&str) -> Option<PathBuf>,
    now: u64,
) -> Result<Vec<Ready>> {
    let mut out = Vec::new();
    for source in history::discover(home, env) {
        if let Some(ready) = examine(store, source, now)? {
            out.push(ready);
        }
    }
    Ok(out)
}

/// Bloques listos en total.
pub(super) fn blocks_in(ready: &[Ready]) -> usize {
    ready.iter().map(|r| r.blocks.len()).sum()
}

/// Por historial, su fecha y cuántos bloques listos tiene (lo que necesita `plan`).
pub(super) fn shape(ready: &[Ready]) -> Vec<(u64, usize)> {
    ready.iter().map(|r| (r.modified, r.blocks.len())).collect()
}

/// Clave del estado con la hora en que lo pendiente de `path` empezó a esperar.
pub(super) fn pending_key(path: &str) -> String {
    format!("pending:{path}")
}

/// Id de la sesión: el nombre del historial sin extensión.
pub fn session_id(source: &Source) -> String {
    source
        .path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Un historial: sus bloques listos, o `None` si no hay nada (queda anotado).
fn examine(store: &mut Store, source: Source, now: u64) -> Result<Option<Ready>> {
    let path = source.path.to_string_lossy().to_string();
    let Some(news) = news(store, &source, &path)? else {
        return Ok(None);
    };
    let Some(project) = project_of(store, &news.messages)? else {
        store.write(|c| store::set_source(c, &path, news.read_row()))?;
        return Ok(None);
    };
    let all = take_all(store, &path, news.modified, now)?;
    let (blocks, complete) = ready_blocks(&news.messages, news.end, all);
    if blocks.is_empty() {
        store.write(|c| store::set_source(c, &path, news.waiting_row()))?;
        return Ok(None);
    }
    Ok(Some(Ready {
        session: session_id(&source),
        source,
        path,
        project,
        modified: news.modified,
        head_hash: news.head_hash,
        size: news.size,
        blocks,
        complete,
    }))
}

/// Lo nuevo del historial; `None` si no cambió desde lo guardado o no se puede leer.
fn news(store: &Store, source: &Source, path: &str) -> Result<Option<News>> {
    let Some((size, modified)) = transcript::stamp(source) else {
        return Ok(None);
    };
    let row = store::source(store.conn(), path)?;
    if row.is_some_and(|r| r.size == size && r.modified == modified) {
        return Ok(None);
    }
    let head_hash = transcript::head_hash(source);
    // un historial reemplazado o achicado se relee entero; lo ya visto se reconoce
    let (offset, reread) = match row {
        Some(r) if r.head_hash == head_hash && r.offset <= size => (r.offset, false),
        Some(_) => (0, true),
        None => (0, false),
    };
    let Ok((messages, end)) = transcript::read(source, offset) else {
        return Ok(None);
    };
    Ok(Some(News {
        head_hash,
        offset,
        end,
        size,
        modified,
        messages: fresh(store, path, messages, reread)?,
    }))
}

/// El proyecto de los mensajes; `None` si no hay mensajes, no tienen carpeta o el proyecto está
/// excluido.
fn project_of(store: &mut Store, messages: &[Message]) -> Result<Option<i64>> {
    let Some(first) = messages.first() else {
        return Ok(None);
    };
    let root = crate::stats::project_root(&first.cwd);
    let root = root.to_string_lossy().to_string();
    let (project, excluded) = store.write(|c| {
        Ok((
            store::project_id(c, &root, true)?.expect("proyecto recién creado"),
            store::is_excluded(c, &root)?,
        ))
    })?;
    Ok((!excluded && !first.cwd.as_os_str().is_empty()).then_some(project))
}

/// Los mensajes nuevos con los secretos censurados; si se relee desde 0, sin los ya vistos.
fn fresh(store: &Store, path: &str, messages: Vec<Message>, reread: bool) -> Result<Vec<Message>> {
    let mut out = Vec::with_capacity(messages.len());
    for mut m in messages {
        if reread && store::seen(store.conn(), path, m.hash())? {
            continue;
        }
        m.text = redact(&m.text);
        out.push(m);
    }
    Ok(out)
}

/// `true` si se puede tomar también el último bloque, aunque no esté lleno: la sesión está quieta
/// o lo pendiente es viejo.
fn take_all(store: &mut Store, path: &str, modified: u64, now: u64) -> Result<bool> {
    let since = pending_since(store, path, now)?;
    Ok(now.saturating_sub(modified) >= IDLE || now.saturating_sub(since) >= MAX_PENDING_AGE)
}

/// Desde cuándo espera lo pendiente de un historial (lo anota la primera vez).
fn pending_since(store: &mut Store, path: &str, now: u64) -> Result<u64> {
    let key = pending_key(path);
    store.write(|c| match store::state(c, &key)? {
        Some(v) => Ok(v.parse().unwrap_or(now)),
        None => {
            store::set_state(c, &key, &now.to_string())?;
            Ok(now)
        }
    })
}

/// Los bloques que ya se pueden procesar: todos si `all`; si no, solo los completos (el último
/// puede seguir creciendo).
fn ready_blocks(messages: &[Message], end: u64, all: bool) -> (Vec<(Block, u64)>, bool) {
    let blocks = block::split(messages, BLOCK_WORDS);
    let take = if all {
        blocks.len()
    } else {
        blocks.len().saturating_sub(1)
    };
    let mut out = Vec::with_capacity(take);
    for i in 0..take {
        let next = blocks
            .get(i + 1)
            .and_then(|b| b.messages.first())
            .map_or(end, |m| m.offset);
        out.push((blocks[i].clone(), next));
    }
    (out, take == blocks.len())
}
