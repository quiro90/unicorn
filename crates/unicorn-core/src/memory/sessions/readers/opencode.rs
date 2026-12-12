//! OpenCode guarda todo en una base SQLite, `opencode.db` (esquema v2 de OpenCode 2.x, visto en
//! Windows el 2026-12-07): `session_v2` (con `directory`, la carpeta del proyecto),
//! `session_message` (un registro por mensaje, numerado con `seq`; el texto del usuario va en
//! `data.text`) y `session_part` (las partes del asistente: solo cuentan las `text`). Se abre en
//! solo lectura. Cada sesión raíz es un historial y su avance es el próximo `seq`, no bytes. Sin las tablas v2 (OpenCode 1.x) no hay nada que leer.
use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};
use serde_json::Value;

use super::super::transcript::{self, Message, Part, Role, SessionInfo, Transcript};
use super::sqlite;
use crate::calendar::iso_from_millis;
use crate::memory::history::{Agent, DbSession, Env, Source};

pub fn sources(home: &Path, env: Env) -> Vec<Source> {
    sessions(&database(home, env))
}

/// La base de OpenCode: `$XDG_DATA_HOME/opencode` o `~/.local/share/opencode` (también en
/// Windows); si no está, `%LOCALAPPDATA%\opencode`.
fn database(home: &Path, env: Env) -> PathBuf {
    let data = env("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local").join("share"));
    let db = data.join("opencode").join("opencode.db");
    match env("LOCALAPPDATA") {
        Some(local) if !db.is_file() => local.join("opencode").join("opencode.db"),
        _ => db,
    }
}

/// Las sesiones raíz sin archivar (las hijas son subagentes). El tamaño es el próximo `seq`.
fn sessions(db: &Path) -> Vec<Source> {
    let sql = "SELECT s.id, coalesce(max(m.seq), -1) + 1, s.time_updated / 1000, s.directory
               FROM session_v2 s LEFT JOIN session_message m ON m.session_id = s.id
               WHERE s.parent_id IS NULL AND s.time_archived IS NULL
               GROUP BY s.id";
    sqlite::sessions(Agent::OpenCode, db, sql, &|_| true)
}

/// Los mensajes desde el `seq` `offset`, el próximo `seq` y la sesión.
pub fn read(source: &DbSession, offset: u64) -> std::io::Result<Transcript> {
    let conn = sqlite::open(&source.db)?;
    let id = &source.id;
    let parent = forked_from(&conn, id);
    let (messages, end) =
        messages(&conn, id, offset, parent.is_some()).map_err(std::io::Error::other)?;
    Ok(Transcript {
        session: SessionInfo::registered(id.clone()).linked(Agent::OpenCode, parent),
        messages,
        start: offset,
        end,
    })
}

/// La sesión de la que se bifurcó; `None` si no es una bifurcación o la base no tiene la columna.
fn forked_from(conn: &Connection, id: &str) -> Option<String> {
    let sql = "SELECT fork_session_id FROM session_v2 WHERE id = ?1";
    conn.query_row(sql, [id], |r| r.get::<_, Option<String>>(0))
        .ok()?
        .filter(|parent| !parent.is_empty())
}

fn messages(
    conn: &Connection,
    id: &str,
    offset: u64,
    forked: bool,
) -> rusqlite::Result<(Vec<Message>, u64)> {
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
        let part = Part {
            text,
            at,
            offset: seq,
            origin_session: id.to_owned(),
            // al bifurcar, los mensajes copiados reciben otro ID que no dice de cuál salieron:
            // sin ID, la identidad los compara con los de la sesión vinculada
            msg_id: (!forked).then_some(message),
        };
        transcript::push(&mut out, role, &cwd, part);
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

#[cfg(test)]
mod tests {
    use super::super::{read as read_source, stamp};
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
        let found = sessions(&db);
        assert_eq!(found.len(), 1);
        let source = &found[0];
        assert_eq!(stamp(source), Some((8, 1_796_079_736)));
        let Transcript {
            messages: got, end, ..
        } = read_source(source, 0).unwrap();
        let pairs: Vec<(Role, &str)> = got.iter().map(|m| (m.role, m.text.as_str())).collect();
        assert_eq!(
            pairs,
            vec![(Role::User, "usemos SQLite"), (Role::Assistant, "Dale.")]
        );
        assert_eq!((got[0].offset, got[1].offset, end), (5, 6, 8));
        assert_eq!(got[0].cwd, PathBuf::from("/repo"));
        assert_eq!(got[0].at, "2026-11-30T23:02:16.480Z");
        // desde el próximo seq no hay nada nuevo; uno más aparece solo
        assert!(read_source(source, end).unwrap().messages.is_empty());
        let c = Connection::open(&db).unwrap();
        c.execute(
            "INSERT INTO session_message VALUES('m4', 'ses_a', 'user', 8, '{\"text\":\"y el login\"}')",
            [],
        )
        .unwrap();
        let more = read_source(source, end).unwrap().messages;
        assert_eq!(more[0].text, "y el login");
    }

    #[test]
    fn a_missing_or_old_base_has_nothing() {
        let tmp = TempPath::new("opencode-none");
        assert!(sessions(&tmp.join("opencode.db")).is_empty());
        std::fs::create_dir_all(&*tmp).unwrap();
        let db = tmp.join("v1.db");
        Connection::open(&db)
            .unwrap()
            .execute_batch("CREATE TABLE session(id TEXT)")
            .unwrap();
        assert!(sessions(&db).is_empty());
    }
}
