//! Cline: `<CLINE_SESSION_DATA_DIR o ~/.cline/data/sessions>/<id>/`, con `<id>.json` (metadatos y
//! `cwd`) y `<id>.messages.json`, versión 1 de su contrato, que se reescribe entero en cada turno.
//! Solo los mensajes del asistente traen siempre fecha (`ts`).
use std::io::Result;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::transcript::{Conversation, Role, SessionInfo, Transcript};
use super::json::{non_empty_str, read_json, texts};
use super::{children, file_stem, unsupported};
use crate::calendar::iso_from_millis;
use crate::memory::history::{Agent, Env, Source};

pub fn sources(home: &Path, env: Env) -> Vec<Source> {
    let root = env("CLINE_SESSION_DATA_DIR")
        .unwrap_or_else(|| home.join(".cline").join("data").join("sessions"));
    children(&root)
        .into_iter()
        .filter_map(|dir| Some(dir.join(format!("{}.messages.json", dir.file_name()?.to_str()?))))
        .filter(|messages| messages.is_file())
        .map(|messages| Source::file(Agent::Cline, messages))
        .collect()
}

pub fn read(path: &Path) -> Result<Transcript> {
    let file = read_json(path)?;
    if file.get("version").and_then(Value::as_u64) != Some(1) {
        return Err(unsupported("Cline messages version"));
    }
    // sin los metadatos todavía no se sabe de qué proyecto es
    let metadata = read_json(&path.with_extension("").with_extension("json"))?;
    let cwd = non_empty_str(metadata.get("cwd")).map(PathBuf::from);
    let session = SessionInfo::registered(file_stem(&path.with_extension("")));
    let mut conversation = Conversation::new(session, cwd.unwrap_or_default());
    let is_lead = file.get("agent").and_then(Value::as_str) == Some("lead");
    let messages = file.get("messages").and_then(Value::as_array);
    for message in messages.into_iter().flatten().filter(|_| is_lead) {
        let role = match message.get("role").and_then(Value::as_str) {
            Some("user") => Role::User,
            Some("assistant") => Role::Assistant,
            _ => continue,
        };
        let at = message.get("ts").and_then(Value::as_u64);
        conversation.say(
            role,
            texts(message.get("content").unwrap_or(&Value::Null), "text"),
            at.map(iso_from_millis).unwrap_or_default(),
            non_empty_str(message.get("id")),
        );
    }
    Ok(conversation.finish())
}
