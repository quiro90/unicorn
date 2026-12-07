//! OpenCode guarda todo en una base SQLite, `opencode.db` (esquema v2 de OpenCode 2.x, visto en
//! Windows el 2026-12-07): `session_v2` (con `directory`, la carpeta del proyecto),
//! `session_message` (un registro por mensaje, numerado con `seq`; el texto del usuario va en
//! `data.text`) y `session_part` (las partes del asistente: solo cuentan las `text`). Se abre en
//! solo lectura. Cada sesión raíz es un historial con ruta virtual `<opencode.db>#<id>` y su
//! avance es el próximo `seq`, no bytes. Sin las tablas v2 (OpenCode 1.x) no hay nada que leer.
use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};
use serde_json::Value;

use super::super::history::{Agent, Source};
use super::agents::{iso_from_millis, read_only};
use super::transcript::{self, Message, Role};

/// Separa la base del id de sesión en la ruta virtual.
const SEP: char = '#';

/// Las sesiones raíz sin archivar (las hijas son subagentes).
pub(crate) fn sources(db: &Path) -> Vec<Source> {
    let Some(conn) = read_only(db) else {
        return vec![];
    };
    let sql = "SELECT id FROM session_v2 WHERE parent_id IS NULL AND time_archived IS NULL";
    let Ok(mut stmt) = conn.prepare(sql) else {
        return vec![];
    };
    let ids: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default();
    ids.into_iter()
        .map(|id| Source {
            agent: Agent::OpenCode,
            path: PathBuf::from(format!("{}{SEP}{id}", db.display())),
        })
        .collect()
}

/// Tamaño (el próximo `seq`) y fecha (segundos) de la sesión.
pub(super) fn stamp(source: &Source) -> Option<(u64, u64)> {
    let (db, id) = split(source)?;
    let (updated, end): (i64, i64) = read_only(&db)?
        .query_row(
            "SELECT s.time_updated,
                    (SELECT coalesce(max(seq), -1) + 1 FROM session_message WHERE session_id = s.id)
             FROM session_v2 s WHERE s.id = ?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()?;
    Some((end.max(0) as u64, updated.max(0) as u64 / 1000))
}

/// El id no cambia: una sesión nunca se «reemplaza».
pub(super) fn head_hash(source: &Source) -> u64 {
    let id = split(source).map(|(_, id)| id).unwrap_or_default();
    xxhash_rust::xxh3::xxh3_64(id.as_bytes())
}

/// Los mensajes desde el `seq` `offset` y el próximo `seq`.
pub(super) fn read(source: &Source, offset: u64) -> std::io::Result<(Vec<Message>, u64)> {
    let (db, id) = split(source).ok_or_else(|| std::io::Error::other("not an OpenCode session"))?;
    let conn = read_only(&db).ok_or_else(|| std::io::Error::other("opencode.db unreadable"))?;
    messages(&conn, &id, offset).map_err(std::io::Error::other)
}

fn messages(conn: &Connection, id: &str, offset: u64) -> rusqlite::Result<(Vec<Message>, u64)> {
    let cwd: String = conn.query_row(
        "SELECT directory FROM session_v2 WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;
    let cwd = PathBuf::from(cwd);
    let mut stmt = conn.prepare(
        "SELECT id, seq, type, data FROM session_message
         WHERE session_id = ?1 AND seq >= ?2 ORDER BY seq",
    )?;
    let rows = stmt.query_map(params![id, offset as i64], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    let mut end = offset;
    for row in rows {
        let (message, seq, kind, data) = row?;
        let seq = seq.max(0) as u64;
        end = end.max(seq + 1);
        let data: Value = serde_json::from_str(&data).unwrap_or(Value::Null);
        let (role, text) = match kind.as_str() {
            "user" => (
                Role::User,
                data.get("text")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned(),
            ),
            "assistant" => (Role::Assistant, part_texts(conn, &message)?),
            // `idle`, `system`, `synthetic`, cambios de modelo: no son de la conversación
            _ => continue,
        };
        let at = data
            .pointer("/time/created")
            .and_then(Value::as_u64)
            .map(iso_from_millis)
            .unwrap_or_default();
        transcript::push(&mut out, role, &text, at, &cwd, seq);
    }
    Ok((out, end))
}

fn part_texts(conn: &Connection, message: &str) -> rusqlite::Result<String> {
    let mut stmt = conn.prepare_cached(
        "SELECT data FROM session_part WHERE message_id = ?1 AND type = 'text' ORDER BY ordinal",
    )?;
    let texts: Vec<String> = stmt
        .query_map([message], |r| r.get::<_, String>(0))?
        .filter_map(Result::ok)
        .filter_map(|d| {
            let v: Value = serde_json::from_str(&d).ok()?;
            v.get("text")?.as_str().map(str::to_owned)
        })
        .collect();
    Ok(texts.join("\n\n"))
}

fn split(source: &Source) -> Option<(PathBuf, String)> {
    let path = source.path.to_string_lossy();
    let (db, id) = path.rsplit_once(SEP)?;
    Some((PathBuf::from(db), id.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    /// Base v2 mínima: una sesión raíz con usuario, asistente (texto, razonamiento y
    /// herramienta) e `idle`, y una sesión hija.
    fn base(tmp: &Path) -> PathBuf {
        std::fs::create_dir_all(tmp).unwrap();
        let db = tmp.join("opencode.db");
        let c = Connection::open(&db).unwrap();
        c.execute_batch(
            "CREATE TABLE session_v2(id TEXT, directory TEXT, parent_id TEXT, time_archived INTEGER,
                time_updated INTEGER);
             CREATE TABLE session_message(id TEXT, session_id TEXT, type TEXT, seq INTEGER, data TEXT);
             CREATE TABLE session_part(message_id TEXT, session_id TEXT, ordinal INTEGER, type TEXT,
                data TEXT);
             INSERT INTO session_v2 VALUES('ses_a', '/repo', NULL, NULL, 1796079736480);
             INSERT INTO session_v2 VALUES('ses_hija', '/repo', 'ses_a', NULL, 1796079736480);
             INSERT INTO session_message VALUES('m1', 'ses_a', 'user', 5,
                '{\"text\":\"usemos SQLite\",\"time\":{\"created\":1796079736480}}');
             INSERT INTO session_message VALUES('m2', 'ses_a', 'assistant', 6, '{\"content\":[]}');
             INSERT INTO session_part VALUES('m2', 'ses_a', 0, 'reasoning', '{\"text\":\"pienso\"}');
             INSERT INTO session_part VALUES('m2', 'ses_a', 1, 'tool', '{\"name\":\"read\"}');
             INSERT INTO session_part VALUES('m2', 'ses_a', 2, 'text', '{\"text\":\"Dale.\"}');
             INSERT INTO session_message VALUES('m3', 'ses_a', 'idle', 7, '{\"outcome\":\"ok\"}');",
        )
        .unwrap();
        db
    }

    #[test]
    fn root_sessions_are_read_from_the_last_seq() {
        let tmp = TempPath::new("opencode-read");
        let db = base(&tmp);
        let found = sources(&db);
        assert_eq!(found.len(), 1);
        let source = &found[0];
        assert_eq!(stamp(source), Some((8, 1_796_079_736)));
        let (got, end) = read(source, 0).unwrap();
        let pairs: Vec<(Role, &str)> = got.iter().map(|m| (m.role, m.text.as_str())).collect();
        assert_eq!(
            pairs,
            vec![(Role::User, "usemos SQLite"), (Role::Assistant, "Dale.")]
        );
        assert_eq!((got[0].offset, got[1].offset, end), (5, 6, 8));
        assert_eq!(got[0].cwd, PathBuf::from("/repo"));
        assert_eq!(got[0].at, "2026-11-30T23:02:16.480Z");
        // desde el próximo seq no hay nada nuevo; uno más aparece solo
        assert!(read(source, end).unwrap().0.is_empty());
        let c = Connection::open(&db).unwrap();
        c.execute(
            "INSERT INTO session_message VALUES('m4', 'ses_a', 'user', 8, '{\"text\":\"y el login\"}')",
            [],
        )
        .unwrap();
        let (more, _) = read(source, end).unwrap();
        assert_eq!(more[0].text, "y el login");
    }

    #[test]
    fn a_missing_or_old_base_has_nothing() {
        let tmp = TempPath::new("opencode-none");
        assert!(sources(&tmp.join("opencode.db")).is_empty());
        std::fs::create_dir_all(&*tmp).unwrap();
        let db = tmp.join("v1.db");
        Connection::open(&db)
            .unwrap()
            .execute_batch("CREATE TABLE session(id TEXT)")
            .unwrap();
        assert!(sources(&db).is_empty());
    }
}
