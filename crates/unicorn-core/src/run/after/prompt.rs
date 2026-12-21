//! El último pedido del usuario en un historial con el formato de Claude Code (`<sesión>.jsonl`),
//! que la reducción usa como tema. Solo lee el final: un historial pesa megas y el hook
//! post-ejecución corre después de cada comando.
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde_json::Value;

/// Bytes del final que se leen.
const TAIL: u64 = 256 * 1024;

/// El texto del último mensaje que escribió la persona; `None` si no hay o no se puede leer.
pub(crate) fn last_user_text(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(TAIL);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    // desde la mitad de una línea: esa primera línea no es JSON y se saltea
    let lines = text.lines().skip(usize::from(start > 0));
    lines
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|v| user_text(&v))
        .last()
}

/// El texto de una línea escrita por la persona. Un resultado de herramienta también llega como
/// `user`, pero sin partes de texto; los avisos del sistema traen `origin.kind` distinto de
/// `human`, y los subagentes, el resumen de compactación y los mensajes meta se marcan aparte.
fn user_text(v: &Value) -> Option<String> {
    let flag = |key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(false);
    let human = v
        .pointer("/origin/kind")
        .and_then(Value::as_str)
        .is_none_or(|kind| kind == "human");
    if v.get("type").and_then(Value::as_str) != Some("user")
        || !human
        || flag("isSidechain")
        || flag("isMeta")
        || flag("isCompactSummary")
    {
        return None;
    }
    let text = without_reminders(&texts(v.pointer("/message/content")?));
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// La cadena entera, o sus partes `text` unidas.
fn texts(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.to_owned();
    }
    let parts: Vec<&str> = content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect();
    parts.join("\n\n")
}

/// Sin `<system-reminder>…</system-reminder>` (o hasta el final si no se cierra): no lo escribió
/// la persona.
fn without_reminders(text: &str) -> String {
    const OPEN: &str = "<system-reminder>";
    const CLOSE: &str = "</system-reminder>";
    let mut text = text.to_owned();
    while let Some(start) = text.find(OPEN) {
        let end = text[start..]
            .find(CLOSE)
            .map_or(text.len(), |end| start + end + CLOSE.len());
        text.replace_range(start..end, "");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;
    use serde_json::json;

    #[test]
    fn reads_only_the_tail_and_skips_tools_and_reminders() {
        let tmp = TempPath::new("after-last-user");
        std::fs::create_dir_all(&*tmp).unwrap();
        let path = tmp.join("s.jsonl");
        let user = |text: &str| json!({"type":"user","message":{"content":text}}).to_string();
        let lines = [
            user("viejo"),
            // relleno de más de 256 KB: el comienzo no se lee
            user(&"x".repeat(300 * 1024)),
            user("dónde está opencode <system-reminder>aviso</system-reminder>"),
            json!({"type":"user","message":{"content":[{"type":"tool_result","content":"salida"}]}})
                .to_string(),
            json!({"type":"user","isMeta":true,"message":{"content":"meta"}}).to_string(),
            json!({"type":"assistant","message":{"content":[{"type":"text","text":"listo"}]}})
                .to_string(),
        ];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        assert_eq!(
            last_user_text(&path).as_deref(),
            Some("dónde está opencode")
        );
        assert!(last_user_text(&tmp.join("no.jsonl")).is_none());
    }
}
