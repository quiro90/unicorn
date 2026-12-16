//! Base de la memoria de sesiones (`memory/sessions.db`): proyectos, hasta dónde se leyó cada
//! historial, temas, notas y sus líneas, y los eventos que alimentan el interés.
//!
//! Escribe solo la corrida (`unicorn memory sessions`, con su lock) y el Manager al borrar;
//! `recall` y la guía de inicio leen con una espera corta y, si la base está ocupada, no
//! muestran nada. Las funciones reciben un `&Connection` para agruparse en una transacción.
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::identity::{Index, Intervention, Known, Occurrences, Place, Reading};
use super::transcript::{Role, SessionLink};
use crate::memory::db::{Db, Schema};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS projects(
    id INTEGER PRIMARY KEY,
    root TEXT NOT NULL UNIQUE,
    excluded INTEGER NOT NULL DEFAULT 0,
    clock INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS sources(
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    agent TEXT NOT NULL,
    session TEXT NOT NULL,
    head_hash INTEGER NOT NULL,
    offset INTEGER NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    reread INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS messages(
    id INTEGER PRIMARY KEY,
    project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    agent TEXT NOT NULL,
    origin_session TEXT NOT NULL,
    msg_id TEXT,
    role TEXT NOT NULL,
    hash INTEGER NOT NULL,
    session_occurrence INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS messages_project ON messages(project);
CREATE TABLE IF NOT EXISTS appearances(
    message INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    source INTEGER NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    occurrence INTEGER NOT NULL,
    offset INTEGER NOT NULL,
    at TEXT NOT NULL,
    PRIMARY KEY(message, source, occurrence)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS appearances_source ON appearances(source);
CREATE TABLE IF NOT EXISTS session_links(
    project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    agent TEXT NOT NULL,
    session TEXT NOT NULL,
    linked_agent TEXT NOT NULL,
    linked_session TEXT NOT NULL,
    PRIMARY KEY(project, agent, session, linked_agent, linked_session)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS topics(
    id INTEGER PRIMARY KEY,
    project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    tags TEXT NOT NULL,
    vector BLOB,
    updated TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS topics_project ON topics(project);
CREATE TABLE IF NOT EXISTS notes(
    id INTEGER PRIMARY KEY,
    topic INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
    block INTEGER REFERENCES messages(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    tags TEXT NOT NULL,
    unverified TEXT NOT NULL,
    agent TEXT NOT NULL,
    session TEXT NOT NULL,
    at TEXT NOT NULL,
    offset INTEGER NOT NULL,
    vector BLOB
);
CREATE INDEX IF NOT EXISTS notes_topic ON notes(topic);
CREATE TABLE IF NOT EXISTS lines(
    id INTEGER PRIMARY KEY,
    note INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    topic INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    unverified INTEGER NOT NULL DEFAULT 0,
    vector BLOB
);
CREATE INDEX IF NOT EXISTS lines_topic ON lines(topic);
CREATE INDEX IF NOT EXISTS lines_note ON lines(note);
CREATE TABLE IF NOT EXISTS line_origins(
    id INTEGER PRIMARY KEY,
    line INTEGER NOT NULL REFERENCES lines(id) ON DELETE CASCADE,
    at TEXT NOT NULL,
    agent TEXT NOT NULL,
    session TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS line_origins_line ON line_origins(line);
CREATE TABLE IF NOT EXISTS events(
    topic INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    session TEXT NOT NULL,
    clock INTEGER NOT NULL,
    at INTEGER NOT NULL,
    PRIMARY KEY(topic, kind, session)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS state(
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

/// El esquema de `sessions.db`.
pub struct Sessions;

impl Schema for Sessions {
    const SQL: &'static str = SCHEMA;
    const VERSION: i64 = 3;

    fn on_reset(path: &std::path::Path) {
        if let Some(dir) = path.parent() {
            crate::memory::batch::forget(&dir.join(super::run::EVENTS));
        }
    }
}

/// Conexión abierta a la base de sesiones.
pub type Store = Db<Sessions>;

// ---- vectores ----

/// Un vector como bytes (f32 en little-endian).
pub(super) fn to_blob(v: Option<&[f32]>) -> Option<Vec<u8>> {
    v.map(|v| v.iter().flat_map(|x| x.to_le_bytes()).collect())
}

pub(super) fn from_blob(b: Option<Vec<u8>>) -> Option<Vec<f32>> {
    b.map(|b| {
        b.as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect()
    })
}

// ---- proyectos ----

/// Id del proyecto `root`; lo crea si `create`.
pub fn project_id(c: &Connection, root: &str, create: bool) -> Result<Option<i64>> {
    if create {
        c.execute(
            "INSERT INTO projects(root) VALUES(?1) ON CONFLICT(root) DO NOTHING",
            [root],
        )?;
    }
    Ok(
        c.query_row("SELECT id FROM projects WHERE root = ?1", [root], |r| {
            r.get(0)
        })
        .optional()?,
    )
}

pub fn is_excluded(c: &Connection, root: &str) -> Result<bool> {
    Ok(c.query_row(
        "SELECT excluded FROM projects WHERE root = ?1",
        [root],
        |r| r.get::<_, i64>(0),
    )
    .optional()?
    .is_some_and(|e| e != 0))
}

/// Excluye un proyecto (borra lo guardado y no guarda más) o lo vuelve a incluir.
pub fn set_excluded(c: &Connection, root: &str, excluded: bool) -> Result<()> {
    let id = project_id(c, root, true)?.expect("proyecto recién creado");
    if excluded {
        c.execute("DELETE FROM topics WHERE project = ?1", [id])?;
    }
    c.execute(
        "UPDATE projects SET excluded = ?2 WHERE id = ?1",
        params![id, excluded],
    )?;
    Ok(())
}

/// El reloj del proyecto: cuántos bloques suyos se procesaron. Mide la actividad del
/// proyecto, que es lo que hace olvidar (no el calendario).
pub fn clock(c: &Connection, project: i64) -> Result<i64> {
    Ok(
        c.query_row("SELECT clock FROM projects WHERE id = ?1", [project], |r| {
            r.get(0)
        })?,
    )
}

pub fn tick(c: &Connection, project: i64) -> Result<()> {
    c.execute(
        "UPDATE projects SET clock = clock + 1 WHERE id = ?1",
        [project],
    )?;
    Ok(())
}

// ---- historiales ----

/// Hasta dónde se leyó un historial, cómo era entonces y si sigue en relectura.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SourceRow {
    pub head_hash: u64,
    pub offset: u64,
    pub size: u64,
    pub modified: u64,
    pub reread: bool,
}

pub fn source(c: &Connection, path: &str) -> Result<Option<SourceRow>> {
    Ok(c.query_row(
        "SELECT head_hash, offset, size, modified, reread FROM sources WHERE path = ?1",
        [path],
        |r| {
            Ok(SourceRow {
                head_hash: r.get::<_, i64>(0)? as u64,
                offset: r.get::<_, i64>(1)? as u64,
                size: r.get::<_, i64>(2)? as u64,
                modified: r.get::<_, i64>(3)? as u64,
                reread: r.get::<_, i64>(4)? != 0,
            })
        },
    )
    .optional()?)
}

/// Guarda el avance de un historial y devuelve su id.
pub fn set_source(c: &Connection, reading: &Reading, row: SourceRow) -> Result<i64> {
    Ok(c.query_row(
        "INSERT INTO sources(path, agent, session, head_hash, offset, size, modified, reread)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(path) DO UPDATE SET
            session = ?3, head_hash = ?4, offset = ?5, size = ?6, modified = ?7, reread = ?8
         RETURNING id",
        params![
            reading.path,
            reading.agent,
            reading.session,
            row.head_hash as i64,
            row.offset as i64,
            row.size as i64,
            row.modified as i64,
            row.reread,
        ],
        |r| r.get(0),
    )?)
}

// ---- mensajes conocidos ----

fn role_name(role: Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Assistant => "assistant",
    }
}

fn role_of(name: &str) -> Role {
    match name {
        "assistant" => Role::Assistant,
        _ => Role::User,
    }
}

/// Las apariciones del proyecto en `path` antes de `offset`: al seguir una fuente desde ahí, la
/// cuenta continúa donde quedó.
pub fn occurrences(c: &Connection, project: i64, path: &str, offset: u64) -> Result<Occurrences> {
    let mut counter = Occurrences::default();
    let mut stmt = c.prepare(
        "SELECT m.role, a.at, m.hash FROM appearances a
         JOIN sources s ON a.source = s.id JOIN messages m ON a.message = m.id
         WHERE s.path = ?1 AND a.offset < ?2 AND m.project = ?3",
    )?;
    let mut rows = stmt.query(params![path, offset as i64, project])?;
    while let Some(r) = rows.next()? {
        let role = role_of(&r.get::<_, String>(0)?);
        counter.count(role, &r.get::<_, String>(1)?, r.get::<_, i64>(2)? as u64);
    }
    Ok(counter)
}

/// Lo que se sabe de los mensajes de un proyecto, con los vínculos que trae `reading`.
pub fn index(c: &Connection, project: i64, reading: &Reading) -> Result<Index> {
    let mut index = Index::default();
    let mut stmt = c.prepare(
        "SELECT id, agent, origin_session, msg_id, role, hash, session_occurrence
         FROM messages WHERE project = ?1",
    )?;
    let mut rows = stmt.query([project])?;
    while let Some(r) = rows.next()? {
        let known = Known {
            agent: r.get(1)?,
            origin_session: r.get(2)?,
            msg_id: r.get(3)?,
            role: role_of(&r.get::<_, String>(4)?),
            hash: r.get::<_, i64>(5)? as u64,
            session_occurrence: r.get(6)?,
        };
        index.add_message(r.get(0)?, known);
    }
    let mut stmt = c.prepare(
        "SELECT a.message, s.path, s.agent, s.session, a.at, a.occurrence
         FROM appearances a JOIN sources s ON a.source = s.id JOIN messages m ON a.message = m.id
         WHERE m.project = ?1",
    )?;
    let mut rows = stmt.query([project])?;
    while let Some(r) = rows.next()? {
        let place = Place {
            path: r.get(1)?,
            agent: r.get(2)?,
            session: r.get(3)?,
            at: r.get(4)?,
            occurrence: r.get(5)?,
        };
        index.add_place(r.get(0)?, place);
    }
    let mut stmt = c.prepare(
        "SELECT agent, session, linked_agent, linked_session FROM session_links WHERE project = ?1",
    )?;
    let mut rows = stmt.query([project])?;
    while let Some(r) = rows.next()? {
        let link = SessionLink {
            agent: r.get(2)?,
            session: r.get(3)?,
        };
        index.add_link(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?, &link);
    }
    for link in &reading.links {
        index.add_link(&reading.agent, &reading.session, link);
    }
    Ok(index)
}

/// Registra las intervenciones de un tramo leído: las nuevas como mensajes y todas con su
/// procedencia. Devuelve los ids de las nuevas.
pub fn record_messages(
    c: &Connection,
    project: i64,
    source: i64,
    reading: &Reading,
    items: &[&Intervention],
) -> Result<Vec<i64>> {
    for link in &reading.links {
        c.execute(
            "INSERT INTO session_links VALUES(?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
            params![
                project,
                reading.agent,
                reading.session,
                link.agent,
                link.session
            ],
        )?;
    }
    let mut index = index(c, project, reading)?;
    let mut new = Vec::new();
    for item in items {
        let id = match index.find(reading, item) {
            Some(id) => id,
            None => {
                let id = insert_message(c, project, &reading.agent, item)?;
                new.push(id);
                id
            }
        };
        index.observe(reading, item, id);
        c.execute(
            "INSERT INTO appearances(message, source, occurrence, offset, at)
             VALUES(?1, ?2, ?3, ?4, ?5)
             ON CONFLICT DO UPDATE SET offset = ?4, at = ?5",
            params![id, source, item.occurrence, item.offset as i64, item.at],
        )?;
    }
    Ok(new)
}

fn insert_message(c: &Connection, project: i64, agent: &str, item: &Intervention) -> Result<i64> {
    c.execute(
        "INSERT INTO messages(project, agent, origin_session, msg_id, role, hash, session_occurrence)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            project,
            agent,
            item.origin_session,
            item.msg_id,
            role_name(item.role),
            item.hash as i64,
            item.session_occurrence,
        ],
    )?;
    Ok(c.last_insert_rowid())
}

// ---- estado de la corrida ----

pub fn state(c: &Connection, key: &str) -> Result<Option<String>> {
    Ok(
        c.query_row("SELECT value FROM state WHERE key = ?1", [key], |r| {
            r.get(0)
        })
        .optional()?,
    )
}

pub fn set_state(c: &Connection, key: &str, value: &str) -> Result<()> {
    c.execute(
        "INSERT INTO state(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
        params![key, value],
    )?;
    Ok(())
}

pub fn clear_state(c: &Connection, key: &str) -> Result<()> {
    c.execute("DELETE FROM state WHERE key = ?1", [key])?;
    Ok(())
}

// ---- tamaño ----

/// Bytes en uso: páginas menos las libres (lo borrado se cuenta como libre antes del vacuum).
pub fn size_bytes(c: &Connection) -> Result<u64> {
    let pragma = |name: &str| -> Result<i64> {
        Ok(c.query_row(&format!("PRAGMA {name}"), [], |r| r.get(0))?)
    };
    Ok(((pragma("page_count")? - pragma("freelist_count")?) * pragma("page_size")?) as u64)
}

/// Bytes del registro de lo ya leído: historiales, mensajes, apariciones y vínculos, con sus
/// índices. Crece con las conversaciones y solo se va al vaciar la memoria.
pub fn registry_bytes(c: &Connection) -> Result<u64> {
    let bytes: i64 = c.query_row(
        "SELECT COALESCE(SUM(pgsize), 0) FROM dbstat WHERE aggregate = TRUE AND name IN (
            SELECT name FROM sqlite_master
            WHERE tbl_name IN ('sources', 'messages', 'appearances', 'session_links'))",
        [],
        |r| r.get(0),
    )?;
    Ok(bytes as u64)
}

// ---- listados para el Manager ----

/// Un proyecto con lo guardado.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProjectInfo {
    pub root: String,
    pub topics: i64,
    pub notes: i64,
    pub excluded: bool,
}

pub fn projects(c: &Connection) -> Result<Vec<ProjectInfo>> {
    let mut stmt = c.prepare(
        "SELECT p.root, p.excluded,
            (SELECT COUNT(*) FROM topics t WHERE t.project = p.id),
            (SELECT COUNT(*) FROM notes n JOIN topics t ON n.topic = t.id WHERE t.project = p.id)
         FROM projects p ORDER BY p.root",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(ProjectInfo {
            root: r.get(0)?,
            excluded: r.get::<_, i64>(1)? != 0,
            topics: r.get(2)?,
            notes: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Un tema en el listado.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TopicInfo {
    pub id: i64,
    pub title: String,
    pub tags: Vec<String>,
    pub notes: i64,
    pub updated: String,
}

/// Una página de temas.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Listing {
    pub total: i64,
    pub topics: Vec<TopicInfo>,
}

/// Temas de un proyecto cuyo título o tags contienen `filter`, los más recientes primero.
pub fn list(
    c: &Connection,
    root: &str,
    filter: &str,
    offset: usize,
    limit: usize,
) -> Result<Listing> {
    let like = format!("%{}%", filter.replace(['%', '_'], ""));
    let from = "FROM topics t JOIN projects p ON t.project = p.id
                WHERE p.root = ?1 AND (t.title LIKE ?2 OR t.tags LIKE ?2)";
    let total = c.query_row(
        &format!("SELECT COUNT(*) {from}"),
        params![root, like],
        |r| r.get(0),
    )?;
    let mut stmt = c.prepare(&format!(
        "SELECT t.id, t.title, t.tags, t.updated,
            (SELECT COUNT(*) FROM notes n WHERE n.topic = t.id)
         {from} ORDER BY t.updated DESC, t.id DESC LIMIT ?3 OFFSET ?4"
    ))?;
    let rows = stmt.query_map(params![root, like, limit as i64, offset as i64], |r| {
        Ok(TopicInfo {
            id: r.get(0)?,
            title: r.get(1)?,
            tags: tags_from(&r.get::<_, String>(2)?),
            updated: r.get(3)?,
            notes: r.get(4)?,
        })
    })?;
    Ok(Listing {
        total,
        topics: rows.collect::<rusqlite::Result<_>>()?,
    })
}

pub(super) fn tags_from(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

pub(super) fn tags_to(tags: &[String]) -> String {
    serde_json::to_string(tags).unwrap_or_else(|_| "[]".into())
}

// ---- borrar ----

pub fn forget_note(c: &Connection, note: i64) -> Result<bool> {
    Ok(c.execute("DELETE FROM notes WHERE id = ?1", [note])? > 0)
}

pub fn forget_topic(c: &Connection, topic: i64) -> Result<bool> {
    Ok(c.execute("DELETE FROM topics WHERE id = ?1", [topic])? > 0)
}

/// Borra lo guardado de un proyecto y, si estaba excluido, lo vuelve a incluir. La fila y los
/// offsets quedan: lo ya leído no se vuelve a procesar.
pub fn forget_project(c: &Connection, root: &str) -> Result<bool> {
    let Some(id) = project_id(c, root, false)? else {
        return Ok(false);
    };
    let topics = c.execute("DELETE FROM topics WHERE project = ?1", [id])?;
    let included = c.execute(
        "UPDATE projects SET excluded = 0 WHERE id = ?1 AND excluded <> 0",
        [id],
    )?;
    Ok(topics + included > 0)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::test_util::TempPath;

    #[test]
    fn an_old_schema_is_discarded_and_reads_do_not_create_the_base() {
        let tmp = TempPath::new("sess-store-schema");
        let path = tmp.join("sessions.db");
        assert!(Store::open_existing(&path, Duration::from_millis(20)).is_none());
        {
            let c = Connection::open({
                std::fs::create_dir_all(&*tmp).unwrap();
                &path
            })
            .unwrap();
            c.execute_batch("CREATE TABLE viejo(x); PRAGMA user_version = 99;")
                .unwrap();
        }
        let mut s = Store::open(&path).unwrap();
        s.write(|c| {
            let p = project_id(c, "/r", true)?.unwrap();
            tick(c, p)?;
            assert_eq!(clock(c, p)?, 1);
            set_state(c, "last", "{}")?;
            Ok(())
        })
        .unwrap();
        let read = Store::open_existing(&path, Duration::from_millis(20)).unwrap();
        assert_eq!(state(read.conn(), "last").unwrap().as_deref(), Some("{}"));
        assert!(
            read.conn()
                .query_row("SELECT 1 FROM viejo", [], |_| Ok(()))
                .is_err()
        );
    }

    fn reading(path: &str) -> Reading {
        Reading {
            path: path.into(),
            agent: "claude".into(),
            session: "s1".into(),
            links: vec![],
        }
    }

    fn message(text: &str, offset: u64, occurrence: u32) -> Intervention {
        Intervention {
            origin_session: "s1".into(),
            msg_id: None,
            role: Role::User,
            at: String::new(),
            offset,
            hash: super::super::identity::content_hash(text),
            occurrence,
            session_occurrence: occurrence,
        }
    }

    #[test]
    fn sources_round_trip() {
        let tmp = TempPath::new("sess-store-sources");
        let mut s = Store::open(&tmp.join("sessions.db")).unwrap();
        s.write(|c| {
            assert!(source(c, "/h.jsonl")?.is_none());
            let row = SourceRow {
                head_hash: u64::MAX,
                offset: 10,
                size: 20,
                modified: 30,
                reread: true,
            };
            let id = set_source(c, &reading("/h.jsonl"), row)?;
            assert_eq!(source(c, "/h.jsonl")?, Some(row));
            assert_eq!(set_source(c, &reading("/h.jsonl"), row)?, id);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn recorded_messages_are_known_and_the_count_continues_from_the_offset() {
        let tmp = TempPath::new("sess-store-messages");
        let mut s = Store::open(&tmp.join("sessions.db")).unwrap();
        s.write(|c| {
            let p = project_id(c, "/r", true)?.unwrap();
            let r = reading("/h.jsonl");
            let source = set_source(c, &r, SourceRow::default())?;
            let (first, second) = (message("dale", 0, 1), message("dale", 10, 2));
            assert_eq!(
                record_messages(c, p, source, &r, &[&first, &second])?.len(),
                2
            );
            assert!(record_messages(c, p, source, &r, &[&first, &second])?.is_empty());
            let next = |offset| -> Result<u32> {
                let mut counter = occurrences(c, p, "/h.jsonl", offset)?;
                Ok(counter.count(Role::User, "", first.hash).0)
            };
            assert_eq!((next(0)?, next(10)?, next(20)?), (1, 2, 3));
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn vectors_round_trip_as_blobs() {
        let v = vec![0.5, -1.25, 3.0];
        assert_eq!(from_blob(to_blob(Some(&v))), Some(v));
        assert_eq!(from_blob(to_blob(None)), None);
    }
}
