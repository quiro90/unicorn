//! Un bloque de principio a fin, sin tocar la base: acortar las respuestas largas de la IA,
//! pedirle la memoria al modelo, leerla, controlar lo exacto y calcular los vectores. Lo usan la
//! corrida (`run`) y el prototipo (`eval`), así miden lo mismo.
use std::time::Duration;

use super::block::{Block, words};
use super::extract::{self, Note};
use super::llm::Chat;
use super::topics::NewNote;
use super::transcript::{Message, Role};
use crate::distill::{self, Doc};
use crate::neural::Embedded;

/// Respuestas de la IA más largas que esto se acortan con `distill`.
const DISTILL_WORDS: usize = 300;
/// Tokens que deja `distill` del medio de una respuesta larga.
const DISTILL_TOKENS: usize = 200;
/// Palabras que se conservan siempre del comienzo y del cierre de una respuesta acortada.
const EDGE_WORDS: usize = 40;
/// Tokens que puede escribir el modelo por bloque: alcanza para una memoria breve y corta una
/// respuesta que se desboca.
pub const MAX_TOKENS: usize = 1536;
/// Lo que puede tardar un bloque (un modelo grande en una PC lenta).
pub const TIMEOUT: Duration = Duration::from_secs(900);

/// Vectores Blink de textos, con su similitud a una consulta (`neural::embed` con el modelo
/// multilingüe; en las pruebas, falso). `None` sin motor.
pub type Embed<'a> = &'a dyn Fn(&str, &[String]) -> Option<Embedded>;

/// Lo que salió de un bloque.
#[derive(Debug, Default)]
pub struct Extracted {
    /// Notas listas para guardar (vacío si el bloque no deja nada).
    pub notes: Vec<NewNote>,
    /// Lo que leyó el modelo y lo que respondió.
    pub input: String,
    pub reply: String,
    pub words_sent: usize,
    pub error: Option<String>,
    pub retries: usize,
    pub elapsed: Duration,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub prompt_per_second: Option<f64>,
    pub predicted_per_second: Option<f64>,
}

/// De dónde viene el bloque.
pub struct Origin<'a> {
    pub agent: &'a str,
    pub session: &'a str,
}

/// Procesa `block`: un reintento si el pedido falla.
pub fn extract_block(
    block: &Block,
    origin: &Origin,
    chat: &Chat,
    embed: Embed,
    distill: bool,
) -> Extracted {
    let messages = if distill {
        reduce(&block.messages, embed)
    } else {
        block.messages.clone()
    };
    let mut out = Extracted {
        words_sent: messages.iter().map(|m| words(&m.text)).sum(),
        input: conversation(&messages),
        ..Extracted::default()
    };
    for attempt in 0..2 {
        out.retries = attempt;
        match chat.ask(extract::PROMPT, &out.input) {
            Ok(reply) => {
                out.elapsed += reply.elapsed;
                out.prompt_tokens += reply.prompt_tokens;
                out.completion_tokens += reply.completion_tokens;
                out.prompt_per_second = reply.prompt_per_second;
                out.predicted_per_second = reply.predicted_per_second;
                out.reply = reply.content;
                out.error = None;
                break;
            }
            Err(e) => out.error = Some(format!("{e:#}")),
        }
    }
    if out.error.is_some() {
        return out;
    }
    let mut notes = extract::parse(&out.reply);
    extract::verify(&mut notes, &out.input);
    let first = block.messages.first();
    out.notes = notes
        .into_iter()
        .map(|note| with_vectors(note, embed))
        .map(|(note, vector, line_vectors)| NewNote {
            note,
            agent: origin.agent.to_owned(),
            session: origin.session.to_owned(),
            at: first.map(|m| m.at.clone()).unwrap_or_default(),
            offset: first.map_or(0, |m| m.offset),
            vector,
            line_vectors,
        })
        .collect();
    out
}

type Vectors = (Note, Option<Vec<f32>>, Vec<Option<Vec<f32>>>);

/// Vector de la nota entera y de cada línea, en una sola llamada al motor.
fn with_vectors(note: Note, embed: Embed) -> Vectors {
    let mut texts = vec![extract::render(&note, None)];
    texts.extend(note.lines.iter().cloned());
    let Some(embedded) = embed("", &texts) else {
        let lines = vec![None; note.lines.len()];
        return (note, None, lines);
    };
    let mut vectors = embedded.vectors.into_iter();
    let whole = vectors.next().flatten();
    let lines = vectors.collect();
    (note, whole, lines)
}

/// La conversación como la lee el modelo: cada mensaje con quién lo dijo. Sin ids ni fechas:
/// el modelo solo tiene que entender de qué se habló; la fecha la pone Unicorn.
pub fn conversation(messages: &[Message]) -> String {
    let mut out = String::new();
    for m in messages {
        let who = match m.role {
            Role::User => "user",
            Role::Assistant => "ai",
            Role::Summary => "summary",
        };
        out.push_str(&format!("{who}: {}\n\n", m.text));
    }
    out
}

/// Las respuestas largas de la IA, acortadas con `distill` (el mismo motor que reduce páginas
/// web): texto original, no un resumen. El texto del usuario nunca se toca: ahí están las
/// decisiones, y así pesa más en lo que lee el modelo.
fn reduce(messages: &[Message], embed: Embed) -> Vec<Message> {
    let mut out: Vec<Message> = Vec::with_capacity(messages.len());
    let mut question = String::new();
    for m in messages {
        let mut m = m.clone();
        match m.role {
            Role::User => question = m.text.clone(),
            Role::Assistant if words(&m.text) > DISTILL_WORDS => {
                m.text = shorten(&m.text, &question, embed);
            }
            _ => {}
        }
        out.push(m);
    }
    out
}

/// El comienzo y el cierre siempre (ahí la IA suele decir qué propone o qué hizo) y, del medio,
/// lo que `distill` elige como relevante al mensaje del usuario.
fn shorten(text: &str, question: &str, embed: Embed) -> String {
    let sentences = distill::sentences(text);
    let lead = edge(sentences.iter());
    let mut close = edge(sentences.iter().rev());
    close.reverse();
    if lead.len() + close.len() >= sentences.len() {
        return text.to_owned();
    }
    let doc = Doc::from_markdown(text, &[]);
    let terms = distill::question_terms(question);
    let picked = distill::pick_with(&doc, &terms, DISTILL_TOKENS, |texts| embed(question, texts));
    let edges = format!("{} {}", lead.join(" "), close.join(" "));
    let middle: Vec<&str> = picked
        .text
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty() && !edges.contains(p))
        .collect();
    let mut parts = vec![lead.join(" ")];
    parts.extend(middle.iter().map(|p| p.to_string()));
    parts.push(close.join(" "));
    parts.join("\n…\n")
}

/// Oraciones desde un extremo hasta juntar [`EDGE_WORDS`].
fn edge<'a>(sentences: impl Iterator<Item = &'a &'a str>) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut count = 0;
    for s in sentences {
        if count >= EDGE_WORDS {
            break;
        }
        count += words(s);
        out.push(*s);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::sessions::llm::tests::{completion, fake_server};
    use std::path::PathBuf;

    fn msg(role: Role, text: &str) -> Message {
        Message {
            role,
            text: text.to_owned(),
            at: "2026-12-05T10:00:00Z".into(),
            cwd: PathBuf::new(),
            offset: 7,
        }
    }

    #[test]
    fn distill_only_trims_long_ai_answers_and_keeps_both_edges() {
        let long = format!(
            "Propongo usar SQLite. {}Queda pendiente medir el tope.",
            "Una oración larga sobre el modo WAL y sus detalles. ".repeat(80)
        );
        let user_text = "palabra ".repeat(400);
        let reduced = reduce(
            &[msg(Role::User, &user_text), msg(Role::Assistant, &long)],
            &|_, _| None,
        );
        assert_eq!(reduced[0].text, user_text);
        let short = &reduced[1].text;
        assert!(words(short) < words(&long) / 2);
        assert!(short.starts_with("Propongo usar SQLite."));
        assert!(short.ends_with("Queda pendiente medir el tope."));
    }

    #[test]
    fn a_block_becomes_notes_with_their_origin() {
        let reply = "# Base\n- Se eligió `SQLite`.\n- Se descartó `Redis-X`.\nTags: sqlite";
        let (base, seen) = fake_server(vec![completion(reply)]);
        let chat = Chat::new(&base, "local", 512, Duration::from_secs(10));
        let block = Block {
            messages: vec![
                msg(Role::User, "¿SQLite o Redis?"),
                msg(Role::Assistant, "SQLite."),
            ],
        };
        let origin = Origin {
            agent: "claude",
            session: "s1",
        };
        let out = extract_block(&block, &origin, &chat, &|_, _| None, true);
        assert!(out.error.is_none());
        assert_eq!(out.notes.len(), 1);
        let n = &out.notes[0];
        assert_eq!((n.session.as_str(), n.offset), ("s1", 7));
        assert_eq!(n.note.unverified, vec!["Redis-X"]);
        assert_eq!(n.line_vectors.len(), 2);
        let sent: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
        let user = sent["messages"][1]["content"].as_str().unwrap();
        assert!(user.starts_with("user: ¿SQLite o Redis?\n\nai: SQLite."));
    }
}
