//! Texto de las conversaciones: lo que escribió el usuario y lo que le respondió la IA. Nunca
//! resultados de herramientas, razonamiento, llamadas, subagentes ni lo que inyectaron el
//! agente o Unicorn (avisos, guías, sugerencias): por privacidad y para que no se cuelen
//! instrucciones ni bucles (lo que Unicorn sugirió no vuelve como si lo hubiera dicho alguien).
//!
//! Formatos vistos en Windows (2026-12-04). Claude Code: `type` `user` con `message.content`
//! en texto o con partes `text` (las partes `tool_result` son herramientas), `origin.kind`
//! distinto de `human` para avisos del sistema, `isCompactSummary` en el resumen de
//! compactación (se descarta: repite en inglés lo que sigue en el historial y se procesa igual,
//! y llenaba la memoria de notas duplicadas en otro idioma), `isSidechain` en subagentes; `assistant` con partes `text`, `thinking` y
//! `tool_use`. Codex: `response_item` `message` con `role` y partes `input_text`/`output_text`;
//! el contexto del entorno y las instrucciones llegan como mensajes `user` con etiquetas.
//!
//! Los demás agentes (Qoder usa el formato de Claude Code) se leen en `agents.rs` y OpenCode,
//! que guarda en SQLite, en `opencode.rs`.
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use super::super::history::{Agent, Source, read_lines};
use super::agents;

/// Quién habla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

/// Un mensaje con texto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub role: Role,
    pub text: String,
    /// Fecha ISO tal como la guarda el agente (vacía si no hay).
    pub at: String,
    pub cwd: PathBuf,
    /// Byte del historial donde empieza la línea del mensaje.
    pub offset: u64,
}

/// Comienzos de mensajes de usuario que en realidad escribió el agente (comandos, avisos,
/// contexto del entorno).
const INJECTED_PREFIXES: [&str; 9] = [
    "<command-",
    "<local-command-",
    "<task-notification",
    "<bash-",
    "<user-prompt-submit-hook",
    "<environment_context",
    "<user_instructions",
    "<permissions",
    "# AGENTS.md",
];

/// Líneas que agregó Unicorn a una salida (nunca son de la conversación).
const UNICORN_LINES: [&str; 4] = [
    "-- often used with:",
    "-- related:",
    "-- session memory:",
    "hint (",
];

/// Lee `source` desde `offset` (solo líneas completas) y devuelve sus mensajes con texto y el
/// offset nuevo. Las respuestas seguidas de la IA en un mismo turno se unen en un mensaje.
pub fn read(source: &Source, offset: u64) -> std::io::Result<(Vec<Message>, u64)> {
    if source.agent == Agent::OpenCode {
        return super::opencode::read(source, offset);
    }
    let chunk = read_lines(source, offset)?;
    // los agentes que no anotan la carpeta en cada línea la guardan aparte
    let mut cwd = chunk
        .cwd
        .or_else(|| agents::start_cwd(source))
        .unwrap_or_default();
    let mut out: Vec<Message> = Vec::new();
    for (line_offset, raw) in &chunk.lines {
        let Ok(v) = serde_json::from_str::<Value>(raw) else {
            continue;
        };
        let parsed = match source.agent {
            Agent::Claude | Agent::Qoder => claude_line(&v),
            Agent::Codex => codex_line(&v),
            other => agents::line(other, &v),
        };
        if let Some(dir) = parsed.cwd {
            cwd = dir;
        }
        let Some((role, text)) = parsed.message else {
            continue;
        };
        let at = parsed.at.unwrap_or_else(|| agents::timestamp(&v));
        push(&mut out, role, &text, at, &cwd, *line_offset);
    }
    Ok((out, chunk.end))
}

/// Lo último que escribió el usuario en un historial con el formato de Claude Code. Lee solo el
/// final: un historial pesa megas y el hook post-ejecución corre después de cada comando.
pub(crate) fn last_user_text(path: &Path) -> Option<String> {
    const TAIL: u64 = 256 * 1024;
    let len = std::fs::metadata(path).ok()?.len();
    let source = Source {
        agent: Agent::Claude,
        path: path.to_path_buf(),
    };
    // desde la mitad de una línea: esa primera línea no es JSON y se saltea
    let (messages, _) = read(&source, len.saturating_sub(TAIL)).ok()?;
    messages
        .into_iter()
        .rev()
        .find(|m| m.role == Role::User)
        .map(|m| m.text)
}

/// Suma un mensaje limpio; las respuestas seguidas de la IA se unen en uno.
pub(super) fn push(
    out: &mut Vec<Message>,
    role: Role,
    text: &str,
    at: String,
    cwd: &Path,
    offset: u64,
) {
    let text = clean(text);
    if text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(last) if role == Role::Assistant && last.role == Role::Assistant => {
            last.text.push_str("\n\n");
            last.text.push_str(&text);
        }
        _ => out.push(Message {
            role,
            text,
            at,
            cwd: cwd.to_path_buf(),
            offset,
        }),
    }
}

/// Tamaño y fecha de un historial, para saber si cambió; `None` si ya no está.
pub fn stamp(source: &Source) -> Option<(u64, u64)> {
    if source.agent == Agent::OpenCode {
        return super::opencode::stamp(source);
    }
    let meta = std::fs::metadata(&source.path).ok()?;
    Some((meta.len(), super::super::explore::modified(&source.path)))
}

/// Huella del comienzo del historial: si cambia, se reemplazó y se relee entero.
pub fn head_hash(source: &Source) -> u64 {
    if source.agent == Agent::OpenCode {
        return super::opencode::head_hash(source);
    }
    super::super::history::head_hash(&source.path)
}

impl Message {
    /// Huella del mensaje: si un historial se reescribe y se relee desde 0, lo ya procesado se
    /// reconoce y no se repite.
    pub fn hash(&self) -> u64 {
        let key = format!("{:?}\u{1}{}\u{1}{}", self.role, self.at, self.text);
        xxhash_rust::xxh3::xxh3_64(key.as_bytes())
    }
}

/// Quita cada `<tag>…</tag>` (o hasta el final si no se cierra).
pub(super) fn strip_tagged(text: &str, tag: &str) -> String {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut text = text.to_owned();
    while let Some(start) = text.find(&open) {
        let end = text[start..]
            .find(&close)
            .map_or(text.len(), |e| start + e + close.len());
        text.replace_range(start..end, "");
    }
    text
}

/// Lo que aporta una línea del historial.
#[derive(Default)]
pub(super) struct Parsed {
    pub cwd: Option<PathBuf>,
    pub message: Option<(Role, String)>,
    /// Fecha ISO si el formato no la guarda en `timestamp` como texto.
    pub at: Option<String>,
}

fn claude_line(v: &Value) -> Parsed {
    let mut parsed = Parsed {
        cwd: v.get("cwd").and_then(Value::as_str).map(PathBuf::from),
        ..Parsed::default()
    };
    let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    if flag("isSidechain") || flag("isMeta") || flag("isCompactSummary") {
        return parsed;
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

fn codex_line(v: &Value) -> Parsed {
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

/// Texto de un contenido: la cadena entera, o sus partes del tipo `kind` unidas.
pub(super) fn texts(content: &Value, kind: &str) -> String {
    if let Some(s) = content.as_str() {
        return s.to_owned();
    }
    let parts: Vec<&str> = content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p.get("type").and_then(Value::as_str) == Some(kind))
        .filter_map(|p| p.get("text").and_then(Value::as_str))
        .collect();
    parts.join("\n\n")
}

/// Sin avisos del sistema (`<system-reminder>`), sin líneas de Unicorn y sin mensajes que
/// escribió el agente; vacío si no queda nada de la persona o de la IA.
fn clean(text: &str) -> String {
    let text = strip_tagged(text, "system-reminder");
    let trimmed = text.trim_start();
    if INJECTED_PREFIXES.iter().any(|p| trimmed.starts_with(p)) {
        return String::new();
    }
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| !UNICORN_LINES.iter().any(|p| l.trim_start().starts_with(p)))
        .collect();
    lines.join("\n").trim().to_owned()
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
        let source = Source {
            agent: Agent::Claude,
            path: path.clone(),
        };
        let (messages, end) = read(&source, 0).unwrap();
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
        assert!(read(&source, end).unwrap().0.is_empty());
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
        let source = Source {
            agent: Agent::Codex,
            path,
        };
        let (messages, _) = read(&source, 0).unwrap();
        let got: Vec<&str> = messages.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(got, vec!["agregá el login", "Hecho con OAuth."]);
        assert_eq!(messages[0].cwd, PathBuf::from("/repo"));
    }

    #[test]
    fn a_line_being_written_waits() {
        let tmp = TempPath::new("sess-transcript-partial");
        std::fs::create_dir_all(&*tmp).unwrap();
        let path = tmp.join("s.jsonl");
        let full = json!({"type":"user","message":{"content":"hola"}}).to_string();
        std::fs::write(&path, format!("{full}\n{{\"type\":\"us")).unwrap();
        let source = Source {
            agent: Agent::Claude,
            path,
        };
        let (messages, end) = read(&source, 0).unwrap();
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
