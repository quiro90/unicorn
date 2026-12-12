//! Qué hay listo para procesar: compara cada historial con lo guardado, lee lo nuevo con los
//! secretos censurados, aparta los mensajes ya procesados (`identity`) y corta el resto en
//! bloques. Lo que no tiene nada listo queda anotado para la próxima vez.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::super::history::Source;
use super::block::{self, Block};
use super::identity::{Intervention, Reading, content_hash};
use super::pipeline::Origin;
use super::readers;
use super::redact::redact;
use super::store::{self, SourceRow, Store};
use super::transcript::{Message, Transcript};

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
    pub reading: Reading,
    /// Fecha del archivo (para procesar lo reciente primero).
    pub modified: u64,
    pub head_hash: u64,
    pub size: u64,
    /// Se está releyendo desde el comienzo: si la corrida se corta, la próxima vuelve a hacerlo.
    pub reread: bool,
    pub blocks: Vec<ReadyBlock>,
    /// `true` si después del último bloque no queda nada sin leer.
    pub complete: bool,
}

/// Un bloque listo, de un solo proyecto.
pub(super) struct ReadyBlock {
    pub project: i64,
    pub block: Block,
    /// Todo lo leído desde el bloque anterior, también lo que ya se conocía.
    pub items: Vec<Placed>,
    /// Dónde sigue el historial.
    pub next: u64,
}

/// Una intervención y su proyecto.
#[derive(Clone)]
pub(super) struct Placed {
    pub project: i64,
    pub item: Intervention,
}

impl Ready {
    pub fn origin(&self) -> Origin<'_> {
        Origin {
            agent: &self.reading.agent,
            session: &self.reading.session,
        }
    }
}

/// Lo nuevo de un historial desde lo guardado.
struct News {
    reading: Reading,
    head_hash: u64,
    /// Desde dónde se leyó y hasta dónde.
    offset: u64,
    end: u64,
    size: u64,
    modified: u64,
    reread: bool,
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
            reread: false,
        }
    }

    /// Nada listo todavía: el offset no avanza y tamaño y fecha en 0 lo vuelven a mirar.
    fn waiting_row(&self) -> SourceRow {
        SourceRow {
            head_hash: self.head_hash,
            offset: self.offset,
            size: 0,
            modified: 0,
            reread: self.reread,
        }
    }
}

/// Los historiales con bloques listos a la hora `now` (`home` y `env`, como `readers::discover`).
pub(super) fn explore(
    store: &mut Store,
    home: &Path,
    env: &dyn Fn(&str) -> Option<PathBuf>,
    now: u64,
) -> Result<Vec<Ready>> {
    let mut out = Vec::new();
    for source in readers::discover(home, env) {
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

/// Un historial: sus bloques listos, o `None` si no hay nada (queda anotado).
fn examine(store: &mut Store, source: Source, now: u64) -> Result<Option<Ready>> {
    let Some(news) = news(store, &source)? else {
        return Ok(None);
    };
    let (stretches, items) = classify(store, &news)?;
    if stretches.is_empty() {
        store.write(|c| {
            let source = store::set_source(c, &news.reading, news.read_row())?;
            record(c, source, &news.reading, &items)?;
            store::clear_state(c, &pending_key(&news.reading.path))
        })?;
        return Ok(None);
    }
    let all = take_all(store, &news.reading.path, news.modified, now)?;
    let (blocks, complete) = ready_blocks(&stretches, items, news.end, all);
    if blocks.is_empty() {
        store.write(|c| store::set_source(c, &news.reading, news.waiting_row()))?;
        return Ok(None);
    }
    Ok(Some(Ready {
        reading: news.reading,
        modified: news.modified,
        head_hash: news.head_hash,
        size: news.size,
        reread: news.reread,
        blocks,
        complete,
    }))
}

/// Lo nuevo del historial; `None` si no cambió desde lo guardado o no se puede leer.
fn news(store: &Store, source: &Source) -> Result<Option<News>> {
    let Some((size, modified)) = readers::stamp(source) else {
        return Ok(None);
    };
    let path = source.key();
    let row = store::source(store.conn(), &path)?;
    if row.is_some_and(|r| r.size == size && r.modified == modified) {
        return Ok(None);
    }
    let head_hash = readers::head_hash(source);
    // un historial reemplazado o achicado se relee entero, y otra vez si no se llegó a terminar
    let reread = row.is_some_and(|r| r.reread || r.head_hash != head_hash || r.offset > size);
    let offset = match row {
        Some(r) if !reread => r.offset,
        _ => 0,
    };
    let Transcript {
        session,
        messages,
        start,
        end,
    } = match readers::read(source, offset) {
        Ok(read) => read,
        Err(error) => {
            // sin esto, un cliente que cambió de formato parece no tener nada nuevo
            crate::dev_log!(
                sessions,
                unreadable {
                    agent: source.agent.name(),
                    path,
                    error: error.to_string(),
                }
            );
            return Ok(None);
        }
    };
    Ok(Some(News {
        reading: Reading {
            path,
            agent: source.agent.name().to_owned(),
            session: session.id,
            links: session.links,
        },
        head_hash,
        offset: start,
        end,
        size,
        modified,
        reread,
        messages,
    }))
}

/// Un tramo seguido de la conversación que es de un mismo proyecto.
struct Stretch {
    project: i64,
    messages: Vec<Message>,
}

/// Separa la conversación por proyecto y aparta lo ya procesado: los tramos con algo nuevo y
/// todas las intervenciones leídas. El proyecto se decide por intercambio; los que no tienen uno,
/// o es uno excluido, no aportan nada.
fn classify(store: &mut Store, news: &News) -> Result<(Vec<Stretch>, Vec<Placed>)> {
    let mut stretches: Vec<Stretch> = Vec::new();
    for (project, messages) in by_project(store, &news.messages)? {
        match stretches.last_mut() {
            Some(last) if last.project == project => last.messages.extend(messages),
            _ => stretches.push(Stretch { project, messages }),
        }
    }
    let c = store.conn();
    let mut counters = HashMap::new();
    let mut indexes = HashMap::new();
    let mut items = Vec::new();
    for Stretch { project, messages } in &mut stretches {
        if !indexes.contains_key(project) {
            let seen = store::occurrences(c, *project, &news.reading.path, news.offset)?;
            counters.insert(*project, seen);
            indexes.insert(*project, store::index(c, *project, &news.reading)?);
        }
        let (Some(counter), Some(index)) = (counters.get_mut(project), indexes.get_mut(project))
        else {
            continue;
        };
        let found: Vec<Intervention> = messages
            .iter()
            .flat_map(|m| m.parts.iter().map(move |part| (m.role, part)))
            .map(|(role, part)| {
                let hash = content_hash(&part.text);
                let (occurrence, session_occurrence) = counter.count(role, &part.at, hash);
                Intervention {
                    origin_session: part.origin_session.clone(),
                    msg_id: part.msg_id.clone(),
                    role,
                    at: part.at.clone(),
                    offset: part.offset,
                    hash,
                    occurrence,
                    session_occurrence,
                }
            })
            .collect();
        let fresh = index.unseen(&news.reading, &found);
        *messages = messages
            .iter()
            .filter_map(|m| m.only(|part| fresh.contains(&part.offset)))
            .collect();
        items.extend(found.into_iter().map(|item| Placed {
            project: *project,
            item,
        }));
    }
    stretches.retain(|s| !s.messages.is_empty());
    Ok((stretches, items))
}

/// Cada intercambio con su proyecto y los secretos ya censurados.
fn by_project(store: &mut Store, messages: &[Message]) -> Result<Vec<(i64, Vec<Message>)>> {
    // resolver la raíz recorre el disco, y casi todos los mensajes comparten carpeta
    let mut projects: HashMap<&Path, Option<i64>> = HashMap::new();
    let mut out = Vec::new();
    for exchange in block::exchanges(messages) {
        let cwd = exchange
            .iter()
            .map(|m| m.cwd.as_path())
            .find(|cwd| !cwd.as_os_str().is_empty());
        let Some(cwd) = cwd else {
            continue;
        };
        let project = match projects.get(cwd) {
            Some(project) => *project,
            None => {
                let project = included_project(store, cwd)?;
                projects.insert(cwd, project);
                project
            }
        };
        if let Some(project) = project {
            out.push((project, exchange.iter().map(censored).collect()));
        }
    }
    Ok(out)
}

/// El proyecto de una carpeta; `None` si está excluido.
fn included_project(store: &mut Store, cwd: &Path) -> Result<Option<i64>> {
    let root = crate::stats::project_root(cwd);
    let root = root.to_string_lossy();
    store.write(|c| {
        let project = store::project_id(c, &root, true)?;
        let excluded = store::is_excluded(c, &root)?;
        Ok(project.filter(|_| !excluded))
    })
}

/// El mensaje sin secretos. Por intervención, para que su huella no dependa de con cuáles se unió.
fn censored(message: &Message) -> Message {
    message.map_text(redact)
}

/// Registra de una vez las intervenciones leídas de una fuente; devuelve los mensajes nuevos.
pub(super) fn record(
    c: &rusqlite::Connection,
    source: i64,
    reading: &Reading,
    items: &[Placed],
) -> Result<Vec<i64>> {
    let mut by_project: HashMap<i64, Vec<&Intervention>> = HashMap::new();
    for placed in items {
        by_project
            .entry(placed.project)
            .or_default()
            .push(&placed.item);
    }
    let mut new = Vec::new();
    for (project, items) in by_project {
        new.extend(store::record_messages(c, project, source, reading, &items)?);
    }
    Ok(new)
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
/// puede seguir creciendo). Cada uno se lleva lo leído hasta donde empieza el siguiente.
fn ready_blocks(
    stretches: &[Stretch],
    items: Vec<Placed>,
    end: u64,
    all: bool,
) -> (Vec<ReadyBlock>, bool) {
    let blocks: Vec<(i64, Block)> = stretches
        .iter()
        .flat_map(|s| {
            let blocks = block::split(&s.messages, BLOCK_WORDS);
            blocks.into_iter().map(|block| (s.project, block))
        })
        .collect();
    let starts: Vec<u64> = blocks
        .iter()
        .filter_map(|(_, b)| b.messages.first())
        .map(|m| m.offset)
        .collect();
    let take = if all {
        blocks.len()
    } else {
        blocks.len().saturating_sub(1)
    };
    let complete = take == blocks.len();
    let mut items = items.into_iter().peekable();
    let ready = blocks
        .into_iter()
        .take(take)
        .enumerate()
        .map(|(i, (project, block))| {
            let next = starts.get(i + 1).copied().unwrap_or(end);
            let mut read = Vec::new();
            while let Some(placed) = items.next_if(|p| p.item.offset < next) {
                read.push(placed);
            }
            ReadyBlock {
                project,
                block,
                items: read,
                next,
            }
        })
        .collect();
    (ready, complete)
}
