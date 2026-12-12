//! Zed: `threads/threads.db` en su carpeta de datos, versión 0.3.0 del hilo, guardado como JSON o
//! JSON con Zstandard y reescrito entero en cada guardado. Quedan afuera los subagentes
//! (`parent_id`) y los hilos sin una única carpeta. Zed no guarda la fecha de cada mensaje.
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::transcript::{Conversation, Role, SessionInfo, Transcript};
use super::json::non_empty_str;
use super::{sqlite, unsupported, zstd};
use crate::memory::history::{Agent, DbSession, Env, Source, distinct_dirs};

/// Tope de un hilo, comprimido o no.
const MAX_THREAD: usize = 64 << 20;

const THREADS: &str = "
    SELECT id, length(data), CAST(strftime('%s', updated_at) AS INTEGER), folder_paths
    FROM threads
    WHERE parent_id IS NULL AND coalesce(folder_paths, '') <> ''
      AND instr(folder_paths, char(10)) = 0";

pub fn sources(home: &Path, env: Env) -> Vec<Source> {
    distinct_dirs(data_dirs(home, env))
        .iter()
        .map(|dir| dir.join("threads").join("threads.db"))
        .flat_map(|db| sqlite::sessions(Agent::Zed, &db, THREADS, &|_| true))
        .collect()
}

/// Windows, Linux y macOS: se miran todas y cuentan las que existen.
fn data_dirs(home: &Path, env: Env) -> [PathBuf; 3] {
    let local = env("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData").join("Local"));
    let share = env("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local").join("share"));
    let library = home.join("Library").join("Application Support");
    [local.join("Zed"), share.join("zed"), library.join("Zed")]
}

pub fn read(source: &DbSession) -> Result<Transcript> {
    if source.size > MAX_THREAD as u64 {
        return Err(unsupported("Zed thread size"));
    }
    let (kind, data, folder): (String, Vec<u8>, String) = sqlite::open(&source.db)?
        .query_row(
            "SELECT data_type, data, folder_paths FROM threads WHERE id = ?1",
            [&source.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(Error::other)?;
    let json = match kind.as_str() {
        "json" => data,
        "zstd" => zstd::decode(&data, MAX_THREAD)?,
        _ => return Err(unsupported("Zed thread type")),
    };
    let thread: Value = serde_json::from_slice(&json)?;
    if thread.get("version").and_then(Value::as_str) != Some("0.3.0") {
        return Err(unsupported("Zed thread version"));
    }
    let session = SessionInfo::registered(source.id.clone());
    let mut conversation = Conversation::new(session, PathBuf::from(folder));
    let messages = thread.get("messages").and_then(Value::as_array);
    for (role, said) in messages.into_iter().flatten().filter_map(speaker) {
        let msg_id = non_empty_str(said.get("id"));
        conversation.say(role, text_of(said), String::new(), msg_id);
    }
    Ok(conversation.finish())
}

fn speaker(message: &Value) -> Option<(Role, &Value)> {
    let user = message.get("User").map(|said| (Role::User, said));
    user.or_else(|| message.get("Agent").map(|said| (Role::Assistant, said)))
}

/// Solo las partes `{"Text": …}`: las demás son archivos, razonamiento y herramientas.
fn text_of(said: &Value) -> String {
    let parts = said.get("content").and_then(Value::as_array);
    let texts: Vec<&str> = parts
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("Text")?.as_str())
        .collect();
    texts.join("\n\n")
}
