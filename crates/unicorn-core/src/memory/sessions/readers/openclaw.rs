//! OpenClaw: `agents/<agente>/agent/openclaw-agent.sqlite` en `OPENCLAW_STATE_DIR` o `~/.openclaw`,
//! y en cada `~/.openclaw-<nombre>` con su `openclaw.json`. `transcript_events` guarda un árbol
//! como el de Pi, con cada evento en texto o en Zstandard. Compartir el agente no prueba que una
//! sesión sea de un proyecto: solo cuentan las que creó la persona, sin canal de mensajería, y que
//! OpenClaw registró en un proyecto (los `workspace:` son la carpeta común del agente).
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::Value;

use super::super::transcript::{Conversation, SessionInfo, Transcript};
use super::json::non_empty_str;
use super::{children, sqlite, tree, unsupported, zstd};
use crate::memory::history::{Agent, DbSession, Env, Source, dirs_starting, distinct_dirs};

/// Lo más que OpenClaw guarda en un evento comprimido.
const MAX_EVENT: usize = 4 << 20;

const SESSIONS: &str = "
    SELECT w.session_id, max(e.seq) + 1, max(e.created_at) / 1000, NULL
    FROM session_windows w
    JOIN session_nodes n ON n.session_key = w.session_key
    JOIN transcript_events e ON e.session_id = w.session_id
    WHERE n.created_via = 'operator' AND n.spawned_by IS NULL
      AND n.project_id IS NOT NULL AND n.project_id NOT LIKE 'workspace:%'
      AND w.hook_external_content_source IS NULL
      AND coalesce(w.chat_type, 'direct') = 'direct'
      AND coalesce(w.channel, 'webchat') = 'webchat'
    GROUP BY w.session_id";

pub fn sources(home: &Path, env: Env) -> Vec<Source> {
    roots(home, env)
        .iter()
        .flat_map(|root| children(&root.join("agents")))
        .map(|agent| agent.join("agent").join("openclaw-agent.sqlite"))
        .flat_map(|db| sqlite::sessions(Agent::OpenClaw, &db, SESSIONS, &|_| true))
        .collect()
}

fn roots(home: &Path, env: Env) -> Vec<PathBuf> {
    let main = env("OPENCLAW_STATE_DIR").unwrap_or_else(|| home.join(".openclaw"));
    let profiles = dirs_starting(home, ".openclaw-")
        .into_iter()
        .filter(|dir| dir.join("openclaw.json").is_file());
    distinct_dirs(std::iter::once(main).chain(profiles))
}

pub fn read(source: &DbSession) -> Result<Transcript> {
    let conn = sqlite::open(&source.db)?;
    let record = record(&conn, &source.id).map_err(Error::other)?;
    let mut entries = events(&conn, &source.id)?.into_iter();
    let header = entries
        .next()
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("session"))
        .ok_or_else(|| unsupported("OpenClaw transcript"))?;
    // al mover una sesión a un proyecto, la cabecera conserva la carpeta anterior
    let cwd = record
        .checkout
        .or_else(|| non_empty_str(header.get("cwd")))
        .map(PathBuf::from)
        .filter(|cwd| !is_agent_workspace(cwd, &source.db));
    let session = SessionInfo::registered(source.id.clone())
        .linked(Agent::OpenClaw, record.forked_from)
        .linked(Agent::OpenClaw, record.continues);
    let conversation = Conversation::new(session, cwd.unwrap_or_default());
    Ok(tree::conversation(conversation, entries))
}

/// Lo que OpenClaw registra de una sesión aparte de su conversación.
struct Record {
    checkout: Option<String>,
    forked_from: Option<String>,
    continues: Option<String>,
}

fn record(conn: &Connection, id: &str) -> rusqlite::Result<Record> {
    conn.query_row(
        "SELECT json_extract(n.entry_json, '$.spawnedCwd'), n.fork_source_session_id,
                w.previous_session_id
         FROM session_windows w JOIN session_nodes n ON n.session_key = w.session_key
         WHERE w.session_id = ?1",
        [id],
        |r| {
            Ok(Record {
                checkout: r.get(0)?,
                forked_from: r.get(1)?,
                continues: r.get(2)?,
            })
        },
    )
}

fn events(conn: &Connection, id: &str) -> Result<Vec<Value>> {
    let sql =
        "SELECT event_json, event_zstd FROM transcript_events WHERE session_id = ?1 ORDER BY seq";
    let mut stmt = conn.prepare(sql).map_err(Error::other)?;
    let mut rows = stmt.query([id]).map_err(Error::other)?;
    let mut events = Vec::new();
    while let Some(row) = rows.next().map_err(Error::other)? {
        let text: Option<String> = row.get(0).map_err(Error::other)?;
        let packed: Option<Vec<u8>> = row.get(1).map_err(Error::other)?;
        match (text, packed) {
            (Some(text), _) => events.push(serde_json::from_str(&text)?),
            (None, Some(packed)) => {
                events.push(serde_json::from_slice(&zstd::decode(&packed, MAX_EVENT)?)?);
            }
            // OpenClaw archivó el contenido y solo dejó su resumen de navegación
            (None, None) => {}
        }
    }
    Ok(events)
}

/// `<raíz>/workspace*`: la carpeta común del agente, no un proyecto.
fn is_agent_workspace(cwd: &Path, db: &Path) -> bool {
    // <raíz>/agents/<agente>/agent/openclaw-agent.sqlite
    let root = db.ancestors().nth(4);
    let inside = root.and_then(|root| cwd.strip_prefix(root).ok());
    let first = inside.and_then(|rest| rest.iter().next());
    first.is_some_and(|name| name.to_string_lossy().starts_with("workspace"))
}
