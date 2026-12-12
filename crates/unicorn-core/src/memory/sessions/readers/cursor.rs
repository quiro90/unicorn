//! El otro almacén de Cursor, `~/.cursor/chats/<espacio>/<id>/store.db` (el de transcripciones se
//! lee en `agents.rs`). `blobs` guarda por huella: `meta['0']` (JSON en hexadecimal) nombra la raíz
//! con `latestRootBlobId`, que en protobuf lista en su campo 1 las huellas de los mensajes, cada
//! uno un JSON `{role, content}`. Tras un resumen la raíz empieza de nuevo y su campo 13 nombra el
//! resumen, que lista los mensajes reemplazados (campo 1) y su propio mensaje (campo 4).
//!
//! La carpeta del proyecto está en `meta.json`, al lado. La transcripción del mismo `<id>` es la
//! misma conversación: se entrega como vínculo, porque cada almacén puede tener algo que al otro le
//! falta. La huella no sirve de ID de mensaje: dos mensajes iguales comparten una.
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use rusqlite::types::ValueRef;
use serde_json::Value;

use super::super::transcript::{Conversation, Role, SessionInfo, Transcript, strip_tagged};
use super::json::{non_empty_str, read_json, texts};
use super::{children, sqlite, unsupported};
use crate::memory::explore::modified;
use crate::memory::history::{Agent, DbSession, Env, Source};

/// Cursor usa este ID para corridas que no tienen relación entre sí.
const SHARED_ID: &str = "00000000-0000-4000-8000-000000000000";

/// Cómo se nombra este almacén frente a la transcripción, que se queda con el ID.
const STORE: &str = "/store";

pub fn sources(home: &Path, _: Env) -> Vec<Source> {
    children(&home.join(".cursor").join("chats"))
        .iter()
        .flat_map(|workspace| children(workspace))
        .filter_map(|dir| store(&dir))
        .map(|session| Source::session(Agent::Cursor, session))
        .collect()
}

/// La base de una conversación de la persona con proyecto conocido (`agent-…` son del SDK).
fn store(dir: &Path) -> Option<DbSession> {
    let id = dir.file_name()?.to_str()?.to_owned();
    let db = dir.join("store.db");
    if id == SHARED_ID || id.starts_with("agent-") || !db.is_file() {
        return None;
    }
    project(dir)?;
    // mientras Cursor está abierto, lo último está en el WAL
    let files = [db.clone(), dir.join("store.db-wal")];
    let size = |file: &PathBuf| std::fs::metadata(file).map_or(0, |meta| meta.len());
    Some(DbSession {
        size: files.iter().map(size).sum(),
        modified: files.iter().map(|file| modified(file)).max()?,
        db,
        id,
    })
}

fn project(dir: &Path) -> Option<PathBuf> {
    let meta = read_json(&dir.join("meta.json")).ok()?;
    non_empty_str(meta.get("cwd")).map(PathBuf::from)
}

pub fn read(source: &DbSession) -> Result<Transcript> {
    let dir = source.db.parent().and_then(project);
    let cwd = dir.ok_or_else(|| unsupported("Cursor chat without a project"))?;
    let conn = sqlite::open(&source.db)?;
    let session = SessionInfo::registered(format!("{}{STORE}", source.id))
        .linked(Agent::Cursor, Some(source.id.clone()));
    let mut conversation = Conversation::new(session, cwd);
    for id in message_ids(&conn)? {
        let message: Value = serde_json::from_slice(&blob(&conn, &id)?)?;
        let text = texts(message.get("content").unwrap_or(&Value::Null), "text");
        match message.get("role").and_then(Value::as_str) {
            Some("user") => {
                conversation.say(Role::User, typed_in_cursor(&text), String::new(), None);
            }
            Some("assistant") => conversation.say(Role::Assistant, text, String::new(), None),
            _ => {}
        }
    }
    Ok(conversation.finish())
}

/// Lo que escribió la persona: Cursor lo envuelve en `<user_query>`, con la hora al lado, y manda
/// aparte un mensaje con los datos del equipo.
pub fn typed_in_cursor(text: &str) -> String {
    if text.trim_start().starts_with("<user_info>") {
        return String::new();
    }
    let query = text
        .split_once("<user_query>")
        .and_then(|(_, rest)| rest.rsplit_once("</user_query>"));
    match query {
        Some((query, _)) => query.trim().to_owned(),
        None => strip_tagged(text, "timestamp"),
    }
}

/// Las huellas de los mensajes, del más viejo al más nuevo.
fn message_ids(conn: &Connection) -> Result<Vec<String>> {
    let meta = column(conn, "SELECT value FROM meta WHERE key = ?1", "0")?;
    let meta: Value = serde_json::from_slice(&from_hex(&meta).unwrap_or(meta))?;
    let root = non_empty_str(meta.get("latestRootBlobId"));
    let root = blob(conn, &root.ok_or_else(|| unsupported("Cursor store"))?)?;
    let root = fields(&root)?;
    let current = refs(&root, 1);
    if current.is_empty() {
        return Err(unsupported("Cursor store"));
    }
    let Some(summary) = refs(&root, 13).into_iter().next() else {
        return Ok(current);
    };
    let summary = blob(conn, &summary)?;
    let summary = fields(&summary)?;
    let resumed = refs(&summary, 4)
        .first()
        .and_then(|message| current.iter().position(|id| id == message));
    let Some(resumed) = resumed else {
        return Ok(current);
    };
    let mut ids = refs(&summary, 1);
    ids.extend_from_slice(&current[resumed + 1..]);
    Ok(ids)
}

fn blob(conn: &Connection, id: &str) -> Result<Vec<u8>> {
    column(conn, "SELECT data FROM blobs WHERE id = ?1", id)
}

/// Una columna de texto o binaria como bytes: Cursor usó los dos tipos.
fn column(conn: &Connection, sql: &str, key: &str) -> Result<Vec<u8>> {
    conn.query_row(sql, [key], |r| match r.get_ref(0)? {
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => Ok(bytes.to_vec()),
        _ => Ok(vec![]),
    })
    .map_err(Error::other)
}

fn from_hex(text: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(text).ok()?.trim();
    if text.is_empty() || !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

/// Los campos con bytes de un mensaje protobuf; los numéricos no hacen falta.
fn fields(mut bytes: &[u8]) -> Result<Vec<(u64, &[u8])>> {
    let mut found = Vec::new();
    while !bytes.is_empty() {
        let tag = varint(&mut bytes)?;
        match tag & 7 {
            0 => {
                varint(&mut bytes)?;
            }
            1 => {
                take(&mut bytes, 8)?;
            }
            2 => {
                let length = varint(&mut bytes)?;
                found.push((tag >> 3, take(&mut bytes, length)?));
            }
            5 => {
                take(&mut bytes, 4)?;
            }
            _ => return Err(unsupported("Cursor store")),
        }
    }
    Ok(found)
}

fn take<'a>(bytes: &mut &'a [u8], length: u64) -> Result<&'a [u8]> {
    let length = usize::try_from(length).map_err(Error::other)?;
    let split = bytes.split_at_checked(length);
    let (head, rest) = split.ok_or_else(|| unsupported("Cursor store"))?;
    *bytes = rest;
    Ok(head)
}

fn varint(bytes: &mut &[u8]) -> Result<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let byte = take(bytes, 1)?[0];
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    Err(unsupported("Cursor store"))
}

/// Las huellas (32 bytes) del campo `number`, en hexadecimal como en `blobs.id`.
fn refs(fields: &[(u64, &[u8])], number: u64) -> Vec<String> {
    let hex = |bytes: &[u8]| bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    fields
        .iter()
        .filter(|(field, bytes)| *field == number && bytes.len() == 32)
        .map(|(_, bytes)| hex(bytes))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_the_person_typed_is_kept() {
        let wrapped = "<timestamp>hoy</timestamp>\n<user_query>\nusemos SQLite\n</user_query>";
        assert_eq!(typed_in_cursor(wrapped), "usemos SQLite");
        assert_eq!(typed_in_cursor("<user_info>\nWindows\n</user_info>"), "");
        assert_eq!(typed_in_cursor("sin marcas"), "sin marcas");
    }

    #[test]
    fn a_damaged_protobuf_is_an_error_not_a_panic() {
        assert!(fields(&[0x0a, 0x20, 1, 2]).is_err());
        assert!(fields(&[0xff; 12]).is_err());
        assert!(fields(&[0x0a, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f]).is_err());
        assert!(from_hex("ñandu".as_bytes()).is_none());
    }
}
