//! Copilot Chat de VS Code: `User/workspaceStorage/<espacio>/chatSessions/<id>.jsonl`, versión 3. El
//! archivo es un registro de operaciones: la primera línea trae el chat entero y las demás cambian
//! una parte, así que hay que reconstruirlo antes de leerlo. El proyecto sale del chat
//! (`workingDirectory`) o del `workspace.json` del espacio, si tiene una sola carpeta local. El
//! formato anterior, un `.json` plano, no se lee.
use std::io::Result;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::transcript::{Conversation, Role, SessionInfo, Transcript};
use super::json::{non_empty_str, read_json};
use super::{children, file_stem, unsupported};
use crate::calendar::iso_from_millis;
use crate::memory::history::{Agent, Env, Source, collect, distinct_dirs};

pub fn sources(home: &Path, env: Env) -> Vec<Source> {
    let mut out = Vec::new();
    for dir in distinct_dirs(config_dirs(home, env)) {
        for workspace in children(&dir.join("Code").join("User").join("workspaceStorage")) {
            let chats = workspace.join("chatSessions");
            collect(Agent::VsCode, &chats, 0, &|_| true, &mut out);
        }
    }
    out
}

/// Windows, Linux y macOS: se miran todas y cuentan las que existen.
fn config_dirs(home: &Path, env: Env) -> [PathBuf; 3] {
    [
        env("APPDATA").unwrap_or_else(|| home.join("AppData").join("Roaming")),
        env("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")),
        home.join("Library").join("Application Support"),
    ]
}

pub fn read(path: &Path) -> Result<Transcript> {
    let chat = rebuild(&std::fs::read_to_string(path)?)?;
    if chat.get("version").and_then(Value::as_u64) != Some(3) {
        return Err(unsupported("VS Code chat version"));
    }
    let id = non_empty_str(chat.get("sessionId")).unwrap_or_else(|| file_stem(path));
    let cwd = project(&chat, path).unwrap_or_default();
    let mut conversation = Conversation::new(SessionInfo::registered(id), cwd);
    let requests = chat.get("requests").and_then(Value::as_array);
    for request in requests.into_iter().flatten() {
        say(&mut conversation, request);
    }
    Ok(conversation.finish())
}

/// Un pedido con su respuesta. VS Code también manda pedidos propios, que la persona no escribió.
fn say(conversation: &mut Conversation, request: &Value) {
    let flag = |key: &str| request.get(key).and_then(Value::as_bool) == Some(true);
    if flag("hiddenFromTranscript") {
        return;
    }
    let id = non_empty_str(request.get("requestId"));
    let date = |key: &str| {
        request
            .get(key)
            .and_then(Value::as_u64)
            .map(iso_from_millis)
    };
    let asked = date("timestamp").unwrap_or_default();
    if !flag("isSystemInitiated") && !flag("requestHiddenFromTranscript") {
        let text = non_empty_str(request.pointer("/message/text")).unwrap_or_default();
        conversation.say(Role::User, text, asked.clone(), id.clone());
    }
    conversation.say(
        Role::Assistant,
        response_text(request),
        date("responseTimestamp").unwrap_or(asked),
        id.map(|id| format!("{id}/response")),
    );
}

/// El texto visible de una respuesta. Llega en fragmentos que se continúan; uno sin `kind` es
/// Markdown y `inlineReference` es un nombre en medio de una frase. El resto (razonamiento,
/// herramientas, ediciones) separa párrafos.
fn response_text(request: &Value) -> String {
    let mut text = String::new();
    let parts = request.get("response").and_then(Value::as_array);
    for part in parts.into_iter().flatten() {
        match part.get("kind").and_then(Value::as_str) {
            None => text.push_str(part.get("value").and_then(Value::as_str).unwrap_or("")),
            Some("inlineReference") => text.push_str(&reference_name(part)),
            Some(_) if !text.is_empty() && !text.ends_with("\n\n") => text.push_str("\n\n"),
            Some(_) => {}
        }
    }
    text
}

fn reference_name(part: &Value) -> String {
    let path = ["/inlineReference/path", "/inlineReference/uri/path"]
        .iter()
        .find_map(|p| part.pointer(p).and_then(Value::as_str));
    non_empty_str(part.get("name"))
        .or_else(|| non_empty_str(part.pointer("/inlineReference/name")))
        .or_else(|| Some(path?.rsplit('/').next()?.to_owned()))
        .unwrap_or_default()
}

// ---- registro de operaciones ----

/// El chat que resulta de aplicar todas las operaciones. Una línea incompleta o una operación
/// desconocida es un error: un chat a medias no se distingue de uno completo.
fn rebuild(log: &str) -> Result<Value> {
    let mut chat = None;
    for line in log.lines().filter(|line| !line.is_empty()) {
        let mut entry: Value = serde_json::from_str(line)?;
        let kind = entry.get("kind").and_then(Value::as_u64);
        let value = entry.get_mut("v").map(Value::take);
        let applied = match (kind, &mut chat) {
            (Some(0), _) => {
                chat = value;
                chat.is_some()
            }
            (Some(1), Some(chat)) => set(chat, &entry, value),
            (Some(2), Some(chat)) => push(chat, &entry, value),
            (Some(3), Some(chat)) => set(chat, &entry, None),
            _ => false,
        };
        if !applied {
            return Err(unsupported("VS Code chat operation"));
        }
    }
    chat.ok_or_else(|| unsupported("empty VS Code chat"))
}

/// Cambia o borra (`None`) lo que nombra la operación; `false` si no existe ese lugar.
fn set(chat: &mut Value, entry: &Value, value: Option<Value>) -> bool {
    let Some((parent, last)) = target(chat, entry) else {
        return false;
    };
    match (parent, last) {
        (Value::Object(map), Value::String(key)) => {
            match value {
                Some(value) => map.insert(key.clone(), value),
                None => map.remove(key),
            };
            true
        }
        (Value::Array(items), Value::Number(at)) => {
            let at = at.as_u64().and_then(|at| usize::try_from(at).ok());
            let item = at.and_then(|at| items.get_mut(at));
            item.map(|item| *item = value.unwrap_or_default()).is_some()
        }
        _ => false,
    }
}

/// Agrega a una lista, después de recortarla hasta `i` si la operación lo trae.
fn push(chat: &mut Value, entry: &Value, values: Option<Value>) -> bool {
    let Some((parent, last)) = target(chat, entry) else {
        return false;
    };
    let list = match (parent, last) {
        (Value::Object(map), Value::String(key)) => {
            let list = map.entry(key.clone()).or_insert(Value::Null);
            if list.is_null() {
                *list = Value::Array(vec![]);
            }
            list
        }
        _ => return false,
    };
    let Value::Array(list) = list else {
        return false;
    };
    if let Some(from) = entry.get("i") {
        let from = from.as_u64().and_then(|at| usize::try_from(at).ok());
        let Some(from) = from.filter(|from| *from <= list.len()) else {
            return false;
        };
        list.truncate(from);
    }
    if let Some(Value::Array(values)) = values {
        list.extend(values);
    }
    true
}

/// Lo que contiene al lugar que nombra la operación (`k`) y la última parte de su ruta.
fn target<'a, 'b>(chat: &'a mut Value, entry: &'b Value) -> Option<(&'a mut Value, &'b Value)> {
    let (last, parents) = entry.get("k")?.as_array()?.split_last()?;
    let mut at = chat;
    for step in parents {
        at = match step {
            Value::String(key) => at.get_mut(key.as_str())?,
            _ => at.get_mut(usize::try_from(step.as_u64()?).ok()?)?,
        };
    }
    Some((at, last))
}

// ---- proyecto ----

fn project(chat: &Value, path: &Path) -> Option<PathBuf> {
    if let Some(own) = chat.get("workingDirectory").and_then(Value::as_str) {
        return local_path(own);
    }
    // <espacio>/chatSessions/<id>.jsonl; un espacio con varias carpetas trae `workspace`
    let space = read_json(&path.parent()?.parent()?.join("workspace.json")).ok()?;
    local_path(space.get("folder")?.as_str()?)
}

/// La ruta de una URI `file:///`; `None` si es de otro equipo.
fn local_path(uri: &str) -> Option<PathBuf> {
    let path = percent_decoded(uri.strip_prefix("file://")?)?;
    if !path.starts_with('/') {
        return None;
    }
    // `/c:/repo`: VS Code escribe la unidad en minúscula
    let mut chars = path[1..].chars();
    match (chars.next(), chars.next()) {
        (Some(drive), Some(':')) if drive.is_ascii_alphabetic() => {
            let rest = chars.as_str().replace('/', "\\");
            Some(format!("{}:{rest}", drive.to_ascii_uppercase()).into())
        }
        _ => Some(path.into()),
    }
}

fn percent_decoded(text: &str) -> Option<String> {
    let mut bytes = text.bytes();
    let mut out = Vec::with_capacity(text.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let digit = |byte: u8| char::from(byte).to_digit(16);
            let (high, low) = (digit(bytes.next()?)?, digit(bytes.next()?)?);
            out.push((high * 16 + low) as u8);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn log(entries: &[Value]) -> String {
        entries.iter().map(|e| format!("{e}\n")).collect()
    }

    #[test]
    fn the_chat_is_rebuilt_from_its_operations() {
        let chat = rebuild(&log(&[
            json!({"kind":0,"v":{"customTitle":"a","requests":[{"response":[{"value":"uno"}]}]}}),
            json!({"kind":1,"k":["customTitle"],"v":"b"}),
            json!({"kind":2,"k":["requests",0,"response"],"v":[{"value":"dos"}],"i":0}),
            json!({"kind":2,"k":["requests",0,"response"],"v":[{"value":"tres"}]}),
            json!({"kind":2,"k":["pending"],"v":[1]}),
            json!({"kind":1,"k":["requests",0,"vote"],"v":1}),
            json!({"kind":3,"k":["requests",0,"vote"]}),
        ]));
        assert_eq!(
            chat.unwrap(),
            json!({"customTitle":"b","pending":[1],
                "requests":[{"response":[{"value":"dos"},{"value":"tres"}]}]})
        );
    }

    #[test]
    fn an_unknown_operation_or_a_cut_line_is_an_error() {
        let first = json!({"kind":0,"v":{"requests":[]}});
        for bad in [
            json!({"kind":9,"k":["a"]}),
            json!({"kind":1,"k":["requests",4,"vote"],"v":1}),
            json!({"kind":2,"k":["requests"],"v":[],"i":3}),
        ] {
            assert!(rebuild(&log(&[first.clone(), bad])).is_err());
        }
        assert!(rebuild(&format!("{first}\n{{\"kind\":1")).is_err());
        assert!(rebuild(&log(&[json!({"kind":1,"k":["a"],"v":1})])).is_err());
        assert!(rebuild("").is_err());
    }

    #[test]
    fn only_local_folders_are_projects() {
        let path = |uri: &str| local_path(uri).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(
            path("file:///c%3A/mi%20repo/%C3%B1").as_deref(),
            Some("C:\\mi repo\\ñ")
        );
        assert_eq!(path("file:///home/u/r").as_deref(), Some("/home/u/r"));
        assert_eq!(path("file://servidor/r"), None);
        assert_eq!(path("vscode-remote://ssh/r"), None);
    }
}
