//! Una conversación para la memoria de sesiones: lo que escribió el usuario y lo que le respondió
//! la IA, ya limpio. Nunca resultados de herramientas, razonamiento, llamadas, subagentes ni lo que
//! inyectaron el agente o Unicorn (avisos, guías, sugerencias): por privacidad y para que no se
//! cuelen instrucciones ni bucles (lo que Unicorn sugirió no vuelve como si lo hubiera dicho
//! alguien).
//!
//! No sabe dónde ni cómo guarda cada cliente: de eso se ocupa `readers/`, que arma estos tipos.
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::super::history::Agent;

/// Quién habla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

/// Una intervención tal como la guardó el cliente, antes de unir respuestas seguidas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub text: String,
    pub at: String,
    /// Byte (o `seq`) del historial donde empieza.
    pub offset: u64,
    /// Sesión donde se escribió por primera vez (otra, si el cliente la copió al bifurcar).
    pub origin_session: String,
    pub msg_id: Option<String>,
}

/// Un mensaje con texto: una intervención del usuario, o las respuestas seguidas de la IA en la
/// misma carpeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub role: Role,
    pub text: String,
    /// Primera fecha ISO conocida de sus intervenciones (vacía si ninguna tiene).
    pub at: String,
    pub cwd: PathBuf,
    /// Dónde empieza su primera intervención.
    pub offset: u64,
    /// Rama de la conversación: dos alternativas del mismo punto no son una secuencia. Siempre 0
    /// si el cliente no guarda ramas.
    pub branch: u32,
    pub parts: Vec<Part>,
}

impl Message {
    /// Mensaje de una sola intervención.
    fn new(role: Role, cwd: PathBuf, part: Part) -> Self {
        Self {
            role,
            text: part.text.clone(),
            at: part.at.clone(),
            cwd,
            offset: part.offset,
            branch: 0,
            parts: vec![part],
        }
    }

    fn on_branch(self, branch: u32) -> Self {
        Self { branch, ..self }
    }

    fn add(&mut self, part: Part) {
        self.text.push_str("\n\n");
        self.text.push_str(&part.text);
        if self.at.is_empty() {
            self.at.clone_from(&part.at);
        }
        self.parts.push(part);
    }

    /// El mensaje solo con las intervenciones que cumplen `keep`; `None` si no queda ninguna.
    pub fn only(&self, keep: impl Fn(&Part) -> bool) -> Option<Message> {
        let mut parts = self.parts.iter().filter(|p| keep(p)).cloned();
        let first = Message::new(self.role, self.cwd.clone(), parts.next()?);
        let mut out = first.on_branch(self.branch);
        parts.for_each(|part| out.add(part));
        Some(out)
    }

    /// El mismo mensaje con `change` aplicado al texto de cada intervención.
    pub fn map_text(&self, change: impl Fn(&str) -> String) -> Message {
        let mut parts = self.parts.iter().map(|part| Part {
            text: change(&part.text),
            ..part.clone()
        });
        let first = parts.next().expect("un mensaje tiene al menos una parte");
        let mut out = Message::new(self.role, self.cwd.clone(), first).on_branch(self.branch);
        parts.for_each(|part| out.add(part));
        out
    }

    #[cfg(test)]
    pub fn single(role: Role, text: &str, at: &str, cwd: PathBuf, offset: u64) -> Self {
        let part = Part {
            text: text.to_owned(),
            at: at.to_owned(),
            offset,
            origin_session: String::new(),
            msg_id: None,
        };
        Message::new(role, cwd, part)
    }
}

/// Lo nuevo de un historial y de qué sesión es.
#[derive(Debug, Clone)]
pub struct Transcript {
    pub session: SessionInfo,
    pub messages: Vec<Message>,
    /// Desde dónde se leyó: los historiales que el cliente reescribe se leen siempre desde 0 y la
    /// identidad aparta lo conocido.
    pub start: u64,
    /// Hasta dónde se leyó.
    pub end: u64,
}

/// Otra sesión que el cliente registró como origen o continuación de esta.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionLink {
    pub agent: String,
    pub session: String,
}

impl SessionLink {
    pub fn to(agent: Agent, session: String) -> Self {
        Self {
            agent: agent.name().into(),
            session,
        }
    }
}

/// La sesión de un historial, según el cliente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: String,
    /// Sesión original de los mensajes que no dicen otra. Si el cliente no registró un ID, la
    /// ruta: así un ID de mensaje corto no se confunde con el de otra fuente.
    pub origin: String,
    pub links: Vec<SessionLink>,
}

impl SessionInfo {
    /// Suma un vínculo que el cliente registró con otra sesión.
    pub fn linked(mut self, agent: Agent, session: Option<String>) -> Self {
        self.links
            .extend(session.map(|session| SessionLink::to(agent, session)));
        self
    }

    pub fn registered(id: String) -> Self {
        Self {
            origin: id.clone(),
            id,
            links: vec![],
        }
    }

    /// `name` sale de la ruta: sirve para mostrar y contar, no para comparar mensajes.
    pub fn unregistered(name: String, path: &Path) -> Self {
        Self {
            id: name,
            origin: format!("file:{}", path.to_string_lossy()),
            links: vec![],
        }
    }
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

/// Suma una intervención limpia; las respuestas seguidas de la IA en la misma carpeta se unen.
pub(super) fn push(out: &mut Vec<Message>, role: Role, cwd: &Path, part: Part) {
    push_on(out, 0, role, cwd, part);
}

fn push_on(out: &mut Vec<Message>, branch: u32, role: Role, cwd: &Path, mut part: Part) {
    part.text = clean(&part.text);
    if part.text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(last)
            if role == Role::Assistant
                && last.role == Role::Assistant
                && last.cwd == cwd
                && last.branch == branch =>
        {
            last.add(part);
        }
        _ => out.push(Message::new(role, cwd.to_path_buf(), part).on_branch(branch)),
    }
}

/// Arma la lectura de un historial que se relee entero. La posición de cada intervención es su
/// número de orden, no un byte: el cliente puede reescribir el archivo o guardar un árbol.
pub(super) struct Conversation {
    session: SessionInfo,
    cwd: PathBuf,
    branch: u32,
    next: u64,
    messages: Vec<Message>,
}

impl Conversation {
    pub fn new(session: SessionInfo, cwd: PathBuf) -> Self {
        Self {
            session,
            cwd,
            branch: 0,
            next: 0,
            messages: vec![],
        }
    }

    /// Suma una intervención; `at` vacío si el cliente no guarda su fecha.
    pub fn say(&mut self, role: Role, text: String, at: String, msg_id: Option<String>) {
        let part = Part {
            text,
            at,
            offset: self.next,
            origin_session: self.session.origin.clone(),
            msg_id,
        };
        self.next += 1;
        push_on(&mut self.messages, self.branch, role, &self.cwd, part);
    }

    /// Lo que sigue es otra rama: no continúa a lo anterior.
    pub fn new_branch(&mut self) {
        self.branch += 1;
    }

    pub fn finish(self) -> Transcript {
        Transcript {
            session: self.session,
            messages: self.messages,
            start: 0,
            end: self.next,
        }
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

/// Sin avisos del sistema (`<system-reminder>`), sin líneas de Unicorn y sin mensajes que
/// escribió el agente; vacío si no queda nada de la persona o de la IA.
fn clean(text: &str) -> String {
    let text = strip_tagged(without_launch_directive(text), "system-reminder");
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

/// DAEX antepone sus instrucciones a lo que escribió la persona al pasárselo al cliente que usa por
/// debajo: en el historial de ese cliente parecen parte del mensaje.
fn without_launch_directive(text: &str) -> &str {
    const DIRECTIVE: &str = "[DAEX launch directive]";
    const REQUEST: &str = "\n\nUser request:\n";
    if !text.trim_start().starts_with(DIRECTIVE) {
        return text;
    }
    text.split_once(REQUEST)
        .map_or(text, |(_, request)| request)
}
