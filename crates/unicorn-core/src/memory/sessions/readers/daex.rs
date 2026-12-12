//! DAEX: `<proyecto>/.daex` (o `.ade`, su nombre anterior), con una transcripción por chat en
//! `transcripts/chat/<id>.jsonl` y sus metadatos en `cache/chat-sessions/<id>.json`. Los proyectos
//! salen de `projects.json` en la carpeta de DAEX del equipo. Cada línea es un evento y el texto de
//! la IA llega en fragmentos, que se unen por mensaje.
//!
//! DAEX usa otros clientes por debajo, que guardan el mismo chat en su propio historial: los
//! metadatos dicen con qué ID y se entrega como vínculo. Un chat que trabaja en un worktree es de
//! ese worktree, como en el historial del otro cliente.
use std::collections::{HashMap, HashSet};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

use rusqlite::OptionalExtension;
use serde_json::Value;

use super::super::transcript::{Conversation, Role, SessionInfo, Transcript};
use super::json::{non_empty_str, read_json};
use super::{file_stem, sqlite};
use crate::memory::history::{Agent, Env, Source, collect, distinct_dirs, read_lines};

/// Carpetas de DAEX en el equipo y en cada proyecto, con el nombre actual y el anterior.
const MACHINE_DIRS: [&str; 4] = [".daex", ".ade", ".daex-alpha", ".ade-alpha"];
const PROJECT_DIRS: [&str; 2] = [".daex", ".ade"];

/// Dónde anota DAEX el ID que le puso al chat cada cliente.
const PROVIDER_SESSIONS: [(Agent, &str); 5] = [
    (Agent::Codex, "threadId"),
    (Agent::Claude, "sdkSessionId"),
    (Agent::OpenCode, "providerSessionId"),
    (Agent::Pi, "piSessionId"),
    (Agent::Copilot, "copilotSdkSessionId"),
];

pub fn sources(home: &Path, env: Env) -> Vec<Source> {
    let machine = MACHINE_DIRS.map(|name| home.join(name));
    let projects = distinct_dirs(env("ADE_HOME").into_iter().chain(machine))
        .into_iter()
        .flat_map(|dir| registered_projects(&dir))
        .flat_map(|root| PROJECT_DIRS.map(|name| root.join(name)));
    let mut out = Vec::new();
    for dir in distinct_dirs(projects) {
        let chats = dir.join("transcripts").join("chat");
        collect(Agent::Daex, &chats, 0, &|_| true, &mut out);
    }
    out
}

fn registered_projects(machine: &Path) -> Vec<PathBuf> {
    let registry = read_json(&machine.join("projects.json")).unwrap_or_default();
    let projects = registry.get("projects").and_then(Value::as_array);
    projects
        .into_iter()
        .flatten()
        .filter_map(|project| non_empty_str(project.get("rootPath")))
        .map(PathBuf::from)
        .collect()
}

pub fn read(path: &Path) -> Result<Transcript> {
    let id = file_stem(path);
    let chunk = read_lines(path, 0)?;
    let events: Vec<Value> = chunk
        .lines
        .iter()
        .filter_map(|(_, line)| serde_json::from_str(line).ok())
        .filter(|event: &Value| event.get("sessionId").and_then(Value::as_str) == Some(&id))
        .filter(|event| !is_delegated(event))
        .collect();
    let mut conversation = open(path, id)?;
    for said in messages(&events) {
        conversation.say(said.role, said.text, said.at, said.msg_id);
    }
    Ok(conversation.finish())
}

/// La conversación vacía con lo que dicen los metadatos; sin ellos es del proyecto, sin vínculos.
/// Si están pero no se pueden leer es un error: adivinar la pondría en otro proyecto o repetida.
fn open(path: &Path, id: String) -> Result<Conversation> {
    // <proyecto>/.daex/transcripts/chat/<id>.jsonl
    let daex = path.ancestors().nth(3).unwrap_or(path);
    let metadata = daex.join("cache").join("chat-sessions");
    let metadata = match read_json(&metadata.join(format!("{id}.json"))) {
        Err(error) if error.kind() == ErrorKind::NotFound => Value::Null,
        metadata => metadata?,
    };
    let field = |key: &str| non_empty_str(metadata.get(key));
    let session = PROVIDER_SESSIONS
        .iter()
        .fold(SessionInfo::registered(id), |session, (agent, key)| {
            session.linked(*agent, field(key))
        });
    let worktree = match field("laneId") {
        Some(lane) => worktree(&daex.join("ade.db"), &lane)?,
        None => None,
    };
    let project = daex.parent().map(Path::to_path_buf);
    let cwd = worktree.or(project).unwrap_or_default();
    Ok(Conversation::new(session, cwd))
}

/// El worktree de un carril; `None` si DAEX no anotó ninguno.
fn worktree(db: &Path, lane: &str) -> Result<Option<PathBuf>> {
    if !db.is_file() {
        return Ok(None);
    }
    let sql = "SELECT worktree_path FROM lanes WHERE id = ?1";
    let path: Option<Option<String>> = sqlite::open(db)?
        .query_row(sql, [lane], |r| r.get(0))
        .optional()
        .map_err(Error::other)?;
    Ok(path.flatten().filter(|p| !p.is_empty()).map(PathBuf::from))
}

/// Lo que dijo o recibió un subagente, aunque se muestre en el chat.
fn is_delegated(event: &Value) -> bool {
    let role = event.pointer("/provenance/role").and_then(Value::as_str);
    matches!(role, Some("orchestrator" | "worker" | "agent"))
}

struct Said {
    role: Role,
    text: String,
    at: String,
    msg_id: Option<String>,
}

/// Une los eventos en mensajes, en el orden en que empezaron.
fn messages(events: &[Value]) -> Vec<Said> {
    let retracted = retracted(events);
    let steers = last_steers(events);
    let mut out: Vec<Said> = Vec::new();
    let mut open = OpenTexts::default();
    for (at, line) in events.iter().enumerate() {
        let Some(event) = line.get("event") else {
            continue;
        };
        match event.get("type").and_then(Value::as_str) {
            Some("user_message") => {
                let steer = non_empty_str(event.get("steerId"));
                if !is_typed(event) || steer.is_some_and(|id| steers.get(&id) != Some(&at)) {
                    continue;
                }
                open = OpenTexts::default();
                out.push(said(Role::User, line, event));
            }
            Some("text") => {
                let msg_id = non_empty_str(event.get("messageId"));
                if msg_id.is_none_or(|id| !retracted.contains(&id)) {
                    open.add(&mut out, line, event);
                }
            }
            Some(kind) if breaks_paragraph(kind) => open.contiguous = false,
            _ => {}
        }
    }
    out
}

fn said(role: Role, line: &Value, event: &Value) -> Said {
    let text = event.get("text").and_then(Value::as_str);
    Said {
        role,
        text: text.unwrap_or_default().to_owned(),
        at: non_empty_str(line.get("timestamp")).unwrap_or_default(),
        msg_id: non_empty_str(event.get("messageId")),
    }
}

/// Los textos de la IA que todavía pueden crecer desde el último mensaje de la persona.
#[derive(Default)]
struct OpenTexts {
    /// Por mensaje (o turno, si el cliente no lo identifica), su lugar en la salida.
    by_key: HashMap<String, usize>,
    /// Nada visible separó al último fragmento del que sigue.
    contiguous: bool,
}

impl OpenTexts {
    fn add(&mut self, out: &mut Vec<Said>, line: &Value, event: &Value) {
        let field = |key: &str| non_empty_str(event.get(key));
        let own = field("messageId").or_else(|| field("itemId"));
        // con ID, los fragmentos se continúan aunque haya algo en medio
        let continues = own.is_some() || self.contiguous;
        let key = own.or_else(|| field("turnId")).unwrap_or_default();
        let fragment = said(Role::Assistant, line, event);
        self.contiguous = true;
        match self.by_key.get(&key) {
            Some(&at) => {
                if !continues {
                    out[at].text.push_str("\n\n");
                }
                out[at].text.push_str(&fragment.text);
            }
            None => {
                self.by_key.insert(key, out.len());
                out.push(fragment);
            }
        }
    }
}

/// Eventos que se ven entre dos textos. Uno desconocido no corta: separaría una palabra.
fn breaks_paragraph(kind: &str) -> bool {
    matches!(
        kind,
        "tool_call"
            | "tool_result"
            | "command"
            | "file_change"
            | "reasoning"
            | "web_search"
            | "plan"
            | "error"
            | "done"
    )
}

/// Lo que escribió la persona y ya se envió: DAEX también anota mensajes de automatizaciones y de
/// otros agentes, y los que esperan en la cola.
fn is_typed(event: &Value) -> bool {
    let automatic = ["agentRelay", "automationRun", "scheduledWake"]
        .iter()
        .any(|key| {
            event
                .pointer(&format!("/metadata/{key}"))
                .is_some_and(|v| !v.is_null())
        });
    let queued = event.get("deliveryState").and_then(Value::as_str) == Some("queued");
    !automatic && !queued
}

/// Un mensaje enviado durante un turno se anota una vez por estado: vale la última enviada.
fn last_steers(events: &[Value]) -> HashMap<String, usize> {
    let steer = |(at, line): (usize, &Value)| {
        let event = line.get("event").filter(|event| is_typed(event))?;
        Some((non_empty_str(event.get("steerId"))?, at))
    };
    events.iter().enumerate().filter_map(steer).collect()
}

/// Los mensajes que el proveedor retiró y reemplazó.
fn retracted(events: &[Value]) -> HashSet<String> {
    events
        .iter()
        .filter_map(|line| line.get("event"))
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("transcript_retraction"))
        .filter_map(|event| event.get("messageIds")?.as_array())
        .flatten()
        .filter_map(|id| non_empty_str(Some(id)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn texts(events: &[Value]) -> Vec<String> {
        let lines: Vec<Value> = events.iter().map(|e| json!({"event": e})).collect();
        messages(&lines).into_iter().map(|said| said.text).collect()
    }

    #[test]
    fn fragments_are_joined_by_message_without_inventing_characters() {
        let text = |id: &str, text: &str| json!({"type":"text","messageId":id,"text":text});
        assert_eq!(
            texts(&[
                json!({"type":"user_message","text":"hola"}),
                text("m1", "Uso SQ"),
                json!({"type":"tool_call","tool":"read"}),
                text("m1", "Lite."),
                text("m2", "Retirado."),
                text("m3", "Listo."),
                json!({"type":"transcript_retraction","messageIds":["m2"]}),
            ]),
            vec!["hola", "Uso SQLite.", "Listo."]
        );
    }

    #[test]
    fn without_a_message_id_what_is_shown_in_between_separates() {
        let text = |text: &str| json!({"type":"text","turnId":"t","text":text});
        assert_eq!(
            texts(&[
                text("Uso SQ"),
                json!({"type":"evento_nuevo"}),
                text("Lite."),
                json!({"type":"tool_call","tool":"read"}),
                text("Listo."),
            ]),
            vec!["Uso SQLite.\n\nListo."]
        );
    }

    #[test]
    fn a_steer_counts_once_and_automatic_or_queued_messages_do_not() {
        let steer = |state: &str| json!({"type":"user_message","text":"y con WAL","steerId":"s","deliveryState":state});
        assert_eq!(
            texts(&[
                steer("queued"),
                steer("accepted"),
                steer("inline"),
                json!({"type":"user_message","text":"en cola","steerId":"z","deliveryState":"queued"}),
                json!({"type":"user_message","text":"auto","metadata":{"automationRun":{"id":"1"}}}),
            ]),
            vec!["y con WAL"]
        );
    }
}
