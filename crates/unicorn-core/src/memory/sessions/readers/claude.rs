//! Claude Code (`~/.claude*/projects/<proyecto>/<sesión>.jsonl`) y Qoder, que guarda igual. Visto en
//! Windows (2026-12-04): `type` `user` con `message.content` en texto o con partes `text` (las
//! `tool_result` son herramientas), `origin.kind` distinto de `human` para avisos del sistema,
//! `isSidechain` en subagentes e `isCompactSummary` en el resumen de compactación, que se descarta:
//! repite en inglés lo que sigue en el historial. `assistant`, con partes `text`, `thinking` y
//! `tool_use`.
use std::io::Result;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::transcript::{Role, SessionInfo, SessionLink, Transcript};
use super::file_stem;
use super::json::{non_empty_str, texts};
use super::jsonl::{self, Parsed};
use crate::memory::history::Agent;

/// El nombre del archivo es el ID de la sesión.
pub fn read(agent: Agent, path: &Path, offset: u64) -> Result<Transcript> {
    let session = SessionInfo::registered(file_stem(path));
    jsonl::read(path, offset, session, None, |v| line(agent, v))
}

/// Lo último que escribió el usuario en un historial con el formato de Claude Code. Lee solo el
/// final: un historial pesa megas y el hook post-ejecución corre después de cada comando.
pub(crate) fn last_user_text(path: &Path) -> Option<String> {
    const TAIL: u64 = 256 * 1024;
    let len = std::fs::metadata(path).ok()?.len();
    // desde la mitad de una línea: esa primera línea no es JSON y se saltea
    let transcript = read(Agent::Claude, path, len.saturating_sub(TAIL)).ok()?;
    transcript
        .messages
        .into_iter()
        .rev()
        .find(|m| m.role == Role::User)
        .map(|m| m.text)
}

/// Una sesión bifurcada copia las líneas con su propio `sessionId` y, según la versión, otro
/// `uuid`; `forkedFrom` dice de qué mensaje son.
fn line(agent: Agent, v: &Value) -> Parsed {
    let copied_from = |key: &str| non_empty_str(v.get("forkedFrom").and_then(|f| f.get(key)));
    let parent = copied_from("sessionId");
    let mut parsed = Parsed {
        cwd: v.get("cwd").and_then(Value::as_str).map(PathBuf::from),
        msg_id: copied_from("messageUuid").or_else(|| non_empty_str(v.get("uuid"))),
        link: parent
            .clone()
            .map(|session| SessionLink::to(agent, session)),
        origin_session: parent.or_else(|| non_empty_str(v.get("sessionId"))),
        ..Parsed::default()
    };
    let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    if flag("isSidechain") || flag("isMeta") || flag("isCompactSummary") {
        return Parsed {
            cwd: parsed.cwd,
            ..Parsed::default()
        };
    }
    let content = v.pointer("/message/content");
    parsed.message = match v.get("type").and_then(Value::as_str) {
        Some("user") => {
            let human = v
                .pointer("/origin/kind")
                .and_then(Value::as_str)
                .is_none_or(|k| k == "human");
            // un resultado de herramienta también llega como `user`: solo cuentan las partes de texto
            let text = content.map(|c| texts(c, "text")).unwrap_or_default();
            human.then_some((Role::User, text))
        }
        Some("assistant") => content.map(|c| (Role::Assistant, texts(c, "text"))),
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
    fn claude_keeps_user_and_ai_text_only() {
        let tmp = TempPath::new("sess-transcript-claude");
        std::fs::create_dir_all(&*tmp).unwrap();
        let path = tmp.join("s.jsonl");
        write(
            &path,
            &[
                json!({"type":"user","cwd":"/r","timestamp":"2026-12-04T10:00:00Z","origin":{"kind":"human"},
                    "message":{"content":"usemos SQLite <system-reminder>secreto</system-reminder>"}}),
                json!({"type":"assistant","message":{"content":[{"type":"thinking","thinking":"pienso"},
                    {"type":"text","text":"Dale, SQLite con WAL."},{"type":"tool_use","name":"Read","input":{}}]}}),
                json!({"type":"user","message":{"content":[{"type":"tool_result","content":"archivo"}]}}),
                json!({"type":"assistant","message":{"content":[{"type":"text","text":"Listo.\n-- often used with: a.rs"}]}}),
                json!({"type":"user","origin":{"kind":"task-notification"},"message":{"content":"<task-notification>x"}}),
                json!({"type":"user","message":{"content":"<command-name>/clear</command-name>"}}),
                json!({"type":"user","isSidechain":true,"message":{"content":"subagente"}}),
                json!({"type":"user","isCompactSummary":true,"message":{"content":"Resumen previo"}}),
            ],
        );
        let Transcript { messages, end, .. } = read(Agent::Claude, &path, 0).unwrap();
        let got: Vec<(Role, &str)> = messages.iter().map(|m| (m.role, m.text.as_str())).collect();
        assert_eq!(
            got,
            vec![
                (Role::User, "usemos SQLite"),
                (Role::Assistant, "Dale, SQLite con WAL.\n\nListo."),
            ]
        );
        assert_eq!(messages[0].at, "2026-12-04T10:00:00Z");
        assert_eq!(messages[0].cwd, PathBuf::from("/r"));
        assert_eq!(end, std::fs::metadata(&path).unwrap().len());
        // desde el final no hay nada nuevo
        assert!(read(Agent::Claude, &path, end).unwrap().messages.is_empty());
    }

    #[test]
    fn a_line_being_written_waits() {
        let tmp = TempPath::new("sess-transcript-partial");
        std::fs::create_dir_all(&*tmp).unwrap();
        let path = tmp.join("s.jsonl");
        let full = json!({"type":"user","message":{"content":"hola"}}).to_string();
        std::fs::write(&path, format!("{full}\n{{\"type\":\"us")).unwrap();
        let Transcript { messages, end, .. } = read(Agent::Claude, &path, 0).unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(end, full.len() as u64 + 1);
    }

    #[test]
    fn last_user_text_reads_only_the_tail() {
        let tmp = TempPath::new("sess-transcript-last-user");
        std::fs::create_dir_all(&*tmp).unwrap();
        let path = tmp.join("s.jsonl");
        let user = |text: &str| json!({"type":"user","message":{"content":text}}).to_string();
        let ai = json!({"type":"assistant","message":{"content":[{"type":"text","text":"listo"}]}});
        // relleno de más de 256 KB antes: el comienzo no se lee
        let filler = user(&"x".repeat(300 * 1024));
        let lines = [
            user("viejo"),
            filler,
            user("dónde está opencode"),
            ai.to_string(),
        ];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        assert_eq!(
            last_user_text(&path).as_deref(),
            Some("dónde está opencode")
        );
        assert!(last_user_text(&tmp.join("no.jsonl")).is_none());
    }
}
