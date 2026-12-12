//! Bloques: tramos de una sesión que el modelo procesa de una vez. Se corta siempre antes de un
//! mensaje del usuario: un intercambio no se parte, así el modelo ve la propuesta y la respuesta
//! juntas.
use std::collections::HashSet;

use super::transcript::{Message, Role};

/// Un tramo de sesión.
#[derive(Debug, Clone)]
pub struct Block {
    pub messages: Vec<Message>,
}

impl Block {
    pub fn words(&self) -> usize {
        self.messages.iter().map(|m| words(&m.text)).sum()
    }

    /// El bloque solo con las intervenciones que empiezan en `offsets`.
    pub fn only(&self, offsets: &HashSet<u64>, max_words: usize) -> Block {
        let messages = self.messages.iter();
        Block {
            messages: messages
                .filter_map(|m| m.only(|part| offsets.contains(&part.offset)))
                .map(|m| trimmed(m, max_words))
                .collect(),
        }
    }

    /// Primera fecha conocida entre los mensajes del bloque, o vacío si ninguno tiene.
    pub fn first_at(&self) -> &str {
        self.messages
            .iter()
            .map(|m| m.at.as_str())
            .find(|at| !at.is_empty())
            .unwrap_or("")
    }
}

/// Palabras de un texto (separadas por espacios; alcanza para topes y proporciones).
pub fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Parte `messages` en bloques de una sola rama y hasta `max_words` palabras (un intercambio más largo queda
/// solo, recortado).
pub fn split(messages: &[Message], max_words: usize) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut current: Vec<Message> = Vec::new();
    let mut count = 0;
    for exchange in exchanges(messages) {
        let size: usize = exchange.iter().map(|m| words(&m.text)).sum();
        // otra rama no continúa a esta: juntas parecerían una sola conversación
        let other_branch = current
            .first()
            .is_some_and(|m| m.branch != exchange[0].branch);
        if other_branch || (!current.is_empty() && count + size > max_words) {
            blocks.push(Block {
                messages: std::mem::take(&mut current),
            });
            count = 0;
        }
        for m in exchange {
            let m = trimmed(m.clone(), max_words);
            count += words(&m.text);
            current.push(m);
        }
    }
    if !current.is_empty() {
        blocks.push(Block { messages: current });
    }
    blocks
}

/// Un solo mensaje enorme (un log pegado) no puede llenar la ventana del modelo.
fn trimmed(mut message: Message, max_words: usize) -> Message {
    message.text = truncate_words(&message.text, max_words);
    message
}

/// Grupos que empiezan en cada mensaje del usuario, o al cambiar de rama, con las respuestas que
/// siguen.
pub(super) fn exchanges(messages: &[Message]) -> Vec<&[Message]> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, m) in messages.iter().enumerate() {
        let starts = m.role != Role::Assistant || m.branch != messages[start].branch;
        if i > start && starts {
            out.push(&messages[start..i]);
            start = i;
        }
    }
    if start < messages.len() {
        out.push(&messages[start..]);
    }
    out
}

/// Las primeras `max` palabras de `text`, con `…` si se cortó.
pub fn truncate_words(text: &str, max: usize) -> String {
    if words(text) <= max {
        return text.to_owned();
    }
    let mut out: Vec<&str> = text.split_whitespace().take(max).collect();
    out.push("…");
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn msg(role: Role, text: &str) -> Message {
        Message::single(role, text, "", PathBuf::new(), 0)
    }

    #[test]
    fn blocks_cut_before_a_user_message() {
        let messages = vec![
            msg(Role::User, "uno dos tres"),
            msg(Role::Assistant, "cuatro cinco"),
            msg(Role::User, "seis siete"),
            msg(Role::Assistant, "ocho nueve diez"),
            msg(Role::User, "once"),
        ];
        let blocks = split(&messages, 6);
        let texts: Vec<Vec<&str>> = blocks
            .iter()
            .map(|b| b.messages.iter().map(|m| m.text.as_str()).collect())
            .collect();
        assert_eq!(
            texts,
            vec![
                vec!["uno dos tres", "cuatro cinco"],
                vec!["seis siete", "ocho nueve diez", "once"],
            ]
        );
        assert_eq!(blocks[1].words(), 6);
    }

    #[test]
    fn a_huge_message_is_cut_to_the_limit() {
        let long = "palabra ".repeat(50);
        let blocks = split(&[msg(Role::User, &long)], 10);
        assert_eq!(blocks.len(), 1);
        assert_eq!(words(&blocks[0].messages[0].text), 11);
        assert!(blocks[0].messages[0].text.ends_with('…'));
    }
}
