//! Base de la memoria de sesiones (`memory/sessions.db`): proyectos, hasta dónde se leyó cada
//! historial, temas, notas y sus líneas, y los eventos que alimentan el interés.
//!
//! Escribe solo la corrida (`unicorn memory sessions`, con su lock) y el Manager al borrar;
//! `recall` y la guía de inicio leen con una espera corta y, si la base está ocupada, no
//! muestran nada. Las funciones reciben un `&Connection` para agruparse en una transacción.
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

/// Versión del esquema (`PRAGMA user_version`). Un archivo de otra versión se descarta entero:
/// sin migraciones.
const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS projects(
    id INTEGER PRIMARY KEY,
    root TEXT NOT NULL UNIQUE,
    excluded INTEGER NOT NULL DEFAULT 0,
    clock INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS sources(
    path TEXT PRIMARY KEY,
    head_hash INTEGER NOT NULL,
    offset INTEGER NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS seen(
    path TEXT NOT NULL,
    hash INTEGER NOT NULL,
    PRIMARY KEY(path, hash)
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
    vector BLOB,
    replaced_by INTEGER
);
CREATE INDEX IF NOT EXISTS lines_topic ON lines(topic);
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

/// Conexión abierta a la base de sesiones.
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Abre o crea la base. Un esquema de otra versión se descarta y se empieza de cero.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        if version_of(path)?.is_some_and(|v| v != SCHEMA_VERSION) {
            let _ = crate::index::remove_db(path);
        }
        let mut conn = Connection::open(path)
            .with_context(|| format!("no se pudo abrir {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        // antes de crear tablas: en una base nueva fija el modo; en una existente no cambia nada
        conn.pragma_update(None, "auto_vacuum", "INCREMENTAL")?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        tx.commit()?;
        Ok(Self { conn })
    }

    /// Abre una base que ya existe, solo para leer en caliente, esperando como mucho `busy`
    /// (solo lectura: abrir con escritura crea y borra el WAL, y en Windows eso cuesta).
    /// `None` si no existe o es de otra versión.
    pub fn open_existing(path: &Path, busy: Duration) -> Option<Self> {
        if !path.is_file() {
            return None;
        }
        let conn = Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .ok()?;
        conn.busy_timeout(busy).ok()?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .ok()?;
        (version == SCHEMA_VERSION).then_some(Self { conn })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Corre `f` en una transacción corta: o se guarda todo o nada.
    pub fn write<T>(&mut self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }
}

/// Versión de una base existente; `None` si no existe o está vacía.
fn version_of(path: &Path) -> Result<Option<i64>> {
    if !path.is_file() {
        return Ok(None);
    }
    let conn = Connection::open(path)?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    Ok(Some(version).filter(|&v| v != 0))
}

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

/// Hasta dónde se leyó un historial y cómo era entonces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SourceRow {
    pub head_hash: u64,
    pub offset: u64,
    pub size: u64,
    pub modified: u64,
}

pub fn source(c: &Connection, path: &str) -> Result<Option<SourceRow>> {
    Ok(c.query_row(
        "SELECT head_hash, offset, size, modified FROM sources WHERE path = ?1",
        [path],
        |r| {
            Ok(SourceRow {
                head_hash: r.get::<_, i64>(0)? as u64,
                offset: r.get::<_, i64>(1)? as u64,
                size: r.get::<_, i64>(2)? as u64,
                modified: r.get::<_, i64>(3)? as u64,
            })
        },
    )
    .optional()?)
}

pub fn set_source(c: &Connection, path: &str, row: SourceRow) -> Result<()> {
    c.execute(
        "INSERT INTO sources(path, head_hash, offset, size, modified) VALUES(?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(path) DO UPDATE SET head_hash = ?2, offset = ?3, size = ?4, modified = ?5",
        params![
            path,
            row.head_hash as i64,
            row.offset as i64,
            row.size as i64,
            row.modified as i64
        ],
    )?;
    Ok(())
}

/// `true` si el mensaje ya se procesó (un historial reescrito se relee desde 0).
pub fn seen(c: &Connection, path: &str, hash: u64) -> Result<bool> {
    Ok(c.query_row(
        "SELECT 1 FROM seen WHERE path = ?1 AND hash = ?2",
        params![path, hash as i64],
        |_| Ok(()),
    )
    .optional()?
    .is_some())
}

pub fn mark_seen(c: &Connection, path: &str, hash: u64) -> Result<()> {
    c.execute(
        "INSERT INTO seen(path, hash) VALUES(?1, ?2) ON CONFLICT DO NOTHING",
        params![path, hash as i64],
    )?;
    Ok(())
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

// ---- tamaño ----

/// Bytes en uso: páginas menos las libres (lo borrado se cuenta como libre antes del vacuum).
pub fn size_bytes(c: &Connection) -> Result<u64> {
    let pragma = |name: &str| -> Result<i64> {
        Ok(c.query_row(&format!("PRAGMA {name}"), [], |r| r.get(0))?)
    };
    Ok(((pragma("page_count")? - pragma("freelist_count")?) * pragma("page_size")?) as u64)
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

/// Borra lo guardado de un proyecto. Los offsets quedan: lo ya leído no se vuelve a procesar.
pub fn forget_project(c: &Connection, root: &str) -> Result<bool> {
    let Some(id) = project_id(c, root, false)? else {
        return Ok(false);
    };
    Ok(c.execute("DELETE FROM topics WHERE project = ?1", [id])? > 0)
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn sources_and_seen_messages_round_trip() {
        let tmp = TempPath::new("sess-store-sources");
        let mut s = Store::open(&tmp.join("sessions.db")).unwrap();
        s.write(|c| {
            assert!(source(c, "/h.jsonl")?.is_none());
            let row = SourceRow {
                head_hash: u64::MAX,
                offset: 10,
                size: 20,
                modified: 30,
            };
            set_source(c, "/h.jsonl", row)?;
            assert_eq!(source(c, "/h.jsonl")?, Some(row));
            assert!(!seen(c, "/h.jsonl", 7)?);
            mark_seen(c, "/h.jsonl", 7)?;
            assert!(seen(c, "/h.jsonl", 7)?);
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
