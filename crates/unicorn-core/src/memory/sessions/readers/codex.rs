//! Codex: `~/.codex*/sessions/AAAA/MM/DD/*.jsonl`. Visto en Windows (2026-12-04): `response_item`
//! `message` con `role` y partes `input_text`/`output_text`; el contexto del entorno y las
//! instrucciones llegan como mensajes `user` con etiquetas.
use std::io::Result;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::transcript::{Role, SessionInfo, Transcript};
use super::file_stem;
use super::json::{first_line, non_empty_str, texts};
use super::jsonl::{self, Parsed};
use crate::memory::history::{Agent, codex_start_cwd};

pub fn read(path: &Path, offset: u64) -> Result<Transcript> {
    jsonl::read(
        path,
        offset,
        session(path),
        codex_start_cwd(path, offset),
        line,
    )
}

/// Codex anota la sesión en la primera línea. Al bifurcar copia la historia del padre, con otras
/// fechas y hasta su `session_meta`: por eso solo vale la primera. Las bifurcaciones paginadas
/// (`history_base`) no copian nada, y ahí un texto igual no es una copia.
fn session(path: &Path) -> SessionInfo {
    let meta =
        first_line(path).filter(|v| v.get("type").and_then(Value::as_str) == Some("session_meta"));
    let payload = meta.as_ref().and_then(|v| v.get("payload"));
    let field = |key: &str| non_empty_str(payload.and_then(|p| p.get(key)));
    let Some(id) = field("id") else {
        return SessionInfo::unregistered(file_stem(path), path);
    };
    let copies_history = payload.is_some_and(|p| p.get("history_base").is_none_or(Value::is_null));
    let parent = field("forked_from_id").filter(|_| copies_history);
    SessionInfo::registered(id).linked(Agent::Codex, parent)
}

fn line(v: &Value) -> Parsed {
    let payload = v.get("payload").unwrap_or(&Value::Null);
    let mut parsed = Parsed {
        cwd: payload
            .get("cwd")
            .and_then(Value::as_str)
            .map(PathBuf::from),
        ..Parsed::default()
    };
    let is_message = v.get("type").and_then(Value::as_str) == Some("response_item")
        && payload.get("type").and_then(Value::as_str) == Some("message");
    if !is_message {
        return parsed;
    }
    let content = payload.get("content").unwrap_or(&Value::Null);
    parsed.message = match payload.get("role").and_then(Value::as_str) {
        Some("user") => Some((Role::User, texts(content, "input_text"))),
        Some("assistant") => Some((Role::Assistant, texts(content, "output_text"))),
        _ => None,
    };
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;
    use serde_json::json;

    fn write(path: &std::path::Path, lines: &[Value]) {
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn codex_skips_environment_and_developer_messages() {
        let tmp = TempPath::new("sess-transcript-codex");
        std::fs::create_dir_all(&*tmp).unwrap();
        let path = tmp.join("rollout.jsonl");
        let msg = |role: &str, kind: &str, text: &str| {
            json!({"type":"response_item","payload":{"type":"message","role":role,
                "content":[{"type":kind,"text":text}]}})
        };
        write(
            &path,
            &[
                json!({"type":"session_meta","payload":{"cwd":"/repo"}}),
                msg("developer", "input_text", "reglas"),
                msg(
                    "user",
                    "input_text",
                    "<environment_context><cwd>/repo</cwd>",
                ),
                msg("user", "input_text", "agregá el login"),
                msg("assistant", "output_text", "Hecho con OAuth."),
            ],
        );
        let messages = read(&path, 0).unwrap().messages;
        let got: Vec<&str> = messages.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(got, vec!["agregá el login", "Hecho con OAuth."]);
        assert_eq!(messages[0].cwd, PathBuf::from("/repo"));
    }
}
