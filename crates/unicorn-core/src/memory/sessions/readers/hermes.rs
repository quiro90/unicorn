//! Hermes Agent: `state.db` (SQLite) en `HERMES_HOME`, `~/.hermes` o `%LOCALAPPDATA%\hermes`, y en
//! `profiles/<nombre>/` si tiene `config.yaml`. Solo cuentan los orígenes de desarrollo con una
//! carpeta propia: la mensajería, las automatizaciones y los subagentes quedan afuera. Al
//! compactar, Hermes archiva filas y vuelve a insertar las que conserva, o sigue en otra sesión;
//! en los dos casos `message_uid` no cambia.
use std::collections::HashSet;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde_json::Value;

use super::super::transcript::{Conversation, Role, SessionInfo, Transcript};
use super::json::texts;
use super::{children, sqlite};
use crate::calendar::iso_from_millis;
use crate::memory::history::{Agent, DbSession, Env, Source, distinct_dirs};

/// Marca de Hermes para un contenido con partes, guardado como JSON.
const JSON_CONTENT: &str = "\0json:";

const SESSIONS: &str = "
    SELECT s.id, max(m.id), CAST(max(m.timestamp) AS INTEGER), s.cwd
    FROM sessions s JOIN messages m ON m.session_id = s.id
    WHERE s.source IN ('cli', 'tui', 'desktop', 'acp') AND coalesce(s.cwd, '') <> ''
      AND CASE WHEN json_valid(s.model_config)
          THEN json_extract(s.model_config, '$._delegate_from') END IS NULL
    GROUP BY s.id";

pub fn sources(home: &Path, env: Env) -> Vec<Source> {
    let roots = roots(home, env);
    // la carpeta personal o la de Hermes es la que queda cuando no se eligió ninguna
    let is_own = |cwd: Option<&Path>| {
        cwd.is_some_and(|cwd| cwd != home && !roots.iter().any(|root| cwd.starts_with(root)))
    };
    roots
        .iter()
        .flat_map(|root| sqlite::sessions(Agent::Hermes, &root.join("state.db"), SESSIONS, &is_own))
        .collect()
}

fn roots(home: &Path, env: Env) -> Vec<PathBuf> {
    let main: Vec<PathBuf> = match env("HERMES_HOME") {
        Some(dir) => vec![dir],
        None => std::iter::once(home.join(".hermes"))
            .chain(env("LOCALAPPDATA").map(|dir| dir.join("hermes")))
            .collect(),
    };
    let profiles: Vec<PathBuf> = main
        .iter()
        .flat_map(|dir| children(&dir.join("profiles")))
        .filter(|dir| dir.join("config.yaml").is_file())
        .collect();
    distinct_dirs(main.into_iter().chain(profiles))
}

pub fn read(source: &DbSession) -> Result<Transcript> {
    let conn = sqlite::open(&source.db)?;
    conversation(&conn, &source.id).map_err(Error::other)
}

fn conversation(conn: &Connection, id: &str) -> rusqlite::Result<Transcript> {
    let (cwd, parent) = origin(conn, id)?;
    let session = SessionInfo::registered(id.to_owned()).linked(Agent::Hermes, parent);
    let mut conversation = Conversation::new(session, PathBuf::from(cwd));
    // lo que la persona deshizo queda inactivo sin estar compactado
    let mut stmt = conn.prepare(
        "SELECT message_uid, role, coalesce(content, ''), timestamp FROM messages
         WHERE session_id = ?1 AND role IN ('user', 'assistant')
           AND (active = 1 OR compacted = 1) AND coalesce(observed, 0) = 0
           AND _compressed_summary = 0 AND coalesce(display_kind, '') <> 'hidden'
         ORDER BY id",
    )?;
    let mut rows = stmt.query([id])?;
    let mut seen = HashSet::new();
    while let Some(row) = rows.next()? {
        let uid: Option<String> = row.get(0)?;
        let role = match row.get::<_, String>(1)?.as_str() {
            "user" => Role::User,
            _ => Role::Assistant,
        };
        let content: String = row.get(2)?;
        let seconds: f64 = row.get(3)?;
        // sin ID, la fila que la compactación volvió a insertar conserva contenido y hora
        let row_key = uid
            .clone()
            .unwrap_or_else(|| format!("{role:?} {seconds} {content}"));
        if seen.insert(row_key) {
            let at = iso_from_millis((seconds * 1000.0) as u64);
            conversation.say(role, text_of(&content), at, uid);
        }
    }
    Ok(conversation.finish())
}

/// La carpeta de una sesión y la que continúa o bifurca; un reinicio empieza otra conversación.
fn origin(conn: &Connection, id: &str) -> rusqlite::Result<(String, Option<String>)> {
    conn.query_row(
        "SELECT cwd, CASE WHEN json_valid(model_config)
             AND json_extract(model_config, '$._reset_from') IS NOT NULL
             THEN NULL ELSE parent_session_id END
         FROM sessions WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

fn text_of(content: &str) -> String {
    match content.strip_prefix(JSON_CONTENT) {
        Some(json) => serde_json::from_str::<Value>(json)
            .map(|parts| texts(&parts, "text"))
            .unwrap_or_default(),
        None => content.to_owned(),
    }
}
