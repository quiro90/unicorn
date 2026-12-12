//! Una conversación guardada como árbol, el formato de Pi que también usa OpenClaw: cada entrada
//! dice cuál es su padre, y dos hijas del mismo padre son alternativas, no una secuencia.
use std::collections::HashMap;

use serde_json::Value;

use super::super::transcript::{Conversation, Role, Transcript};
use super::json::{non_empty_str, texts, timestamp};

/// Una intervención guardada en una entrada `message`.
struct Said {
    role: Role,
    text: String,
    at: String,
    msg_id: String,
}

/// Suma a `conversation` las ramas de `entries`. Solo `message` es de la conversación: lo demás
/// (compactación, resúmenes de rama, extensiones) une entradas.
pub fn conversation(
    mut conversation: Conversation,
    entries: impl Iterator<Item = Value>,
) -> Transcript {
    let mut first_ids = HashMap::new();
    let nodes = entries
        .filter_map(|entry| {
            let id = non_empty_str(entry.get("id"))?;
            let msg_id = first_id(&mut first_ids, &id, &entry);
            Some(Node {
                parent: non_empty_str(entry.get("parentId")),
                item: said(&entry, msg_id),
                id,
            })
        })
        .collect();
    for (i, branch) in branches(nodes).into_iter().enumerate() {
        if i > 0 {
            conversation.new_branch();
        }
        for said in branch {
            conversation.say(said.role, said.text, said.at, Some(said.msg_id));
        }
    }
    conversation.finish()
}

/// Una entrada reescrita sigue siendo la misma intervención: vale el ID de la primera.
fn first_id(first_ids: &mut HashMap<String, String>, id: &str, entry: &Value) -> String {
    let first = match non_empty_str(entry.get("supersedesEntryId")) {
        Some(replaced) => first_ids.get(&replaced).cloned().unwrap_or(replaced),
        None => id.to_owned(),
    };
    first_ids.insert(id.to_owned(), first.clone());
    first
}

fn said(entry: &Value, msg_id: String) -> Option<Said> {
    if entry.get("type").and_then(Value::as_str) != Some("message") {
        return None;
    }
    let message = entry.get("message")?;
    let role = match message.get("role").and_then(Value::as_str)? {
        "user" => Role::User,
        "assistant" => Role::Assistant,
        _ => return None,
    };
    Some(Said {
        role,
        text: texts(message.get("content")?, "text"),
        at: timestamp(entry),
        msg_id,
    })
}

/// Una entrada del árbol; sin `item` solo une a las demás.
struct Node<T> {
    id: String,
    parent: Option<String>,
    item: Option<T>,
}

/// Las ramas con contenido, cada una solo con lo propio: el tramo común queda en la primera y las
/// otras empiezan donde se separan. Una entrada cuyo padre falta empieza una rama.
fn branches<T>(mut nodes: Vec<Node<T>>) -> Vec<Vec<T>> {
    let children = Children::of(&nodes);
    let mut starts: Vec<usize> = children.roots.iter().rev().copied().collect();
    let mut out = Vec::new();
    while let Some(start) = starts.pop() {
        let mut branch = Vec::new();
        let mut current = Some(start);
        while let Some(at) = current {
            branch.extend(nodes[at].item.take());
            let next = children.with_content(at);
            current = next.first().copied();
            // al revés: la pila devuelve primero la alternativa más vieja
            starts.extend(next.iter().skip(1).rev());
        }
        if !branch.is_empty() {
            out.push(branch);
        }
    }
    out
}

struct Children {
    roots: Vec<usize>,
    of: Vec<Vec<usize>>,
    /// Si la entrada o alguna descendiente tiene contenido.
    content: Vec<bool>,
}

impl Children {
    fn of<T>(nodes: &[Node<T>]) -> Self {
        let position: HashMap<&str, usize> = nodes
            .iter()
            .enumerate()
            .map(|(at, node)| (node.id.as_str(), at))
            .collect();
        let mut children = Children {
            roots: vec![],
            of: vec![vec![]; nodes.len()],
            content: nodes.iter().map(|node| node.item.is_some()).collect(),
        };
        for (at, node) in nodes.iter().enumerate() {
            match node.parent.as_deref().and_then(|id| position.get(id)) {
                Some(&parent) => children.of[parent].push(at),
                None => children.roots.push(at),
            }
        }
        children.spread_content();
        children
    }

    /// Sin recursión: una sesión larga es un árbol de miles de niveles.
    fn spread_content(&mut self) {
        let mut order = self.roots.clone();
        let mut next = 0;
        while next < order.len() {
            order.extend(&self.of[order[next]]);
            next += 1;
        }
        for at in order.into_iter().rev() {
            let below = self.of[at].iter().any(|child| self.content[*child]);
            self.content[at] |= below;
        }
    }

    fn with_content(&self, at: usize) -> Vec<usize> {
        let children = self.of[at].iter().copied();
        children.filter(|child| self.content[*child]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, parent: &str, has_item: bool) -> Node<String> {
        Node {
            id: id.into(),
            parent: (!parent.is_empty()).then(|| parent.into()),
            item: has_item.then(|| id.to_owned()),
        }
    }

    #[test]
    fn the_shared_part_appears_once_and_each_branch_has_only_its_own() {
        let nodes = vec![
            node("a", "", true),
            // una marca sin contenido no parte la conversación
            node("marca", "a", false),
            node("b", "a", true),
            node("c", "b", true),
            node("x", "a", true),
            node("y", "x", true),
            node("z", "c", true),
            node("w", "b", true),
        ];
        assert_eq!(
            branches(nodes),
            vec![vec!["a", "b", "c", "z"], vec!["w"], vec!["x", "y"]]
        );
    }

    #[test]
    fn a_missing_parent_starts_a_branch_and_a_cycle_is_ignored() {
        let nodes = vec![
            node("a", "falta", true),
            node("c1", "c2", true),
            node("c2", "c1", true),
        ];
        assert_eq!(branches(nodes), vec![vec!["a"]]);
    }

    #[test]
    fn a_very_long_conversation_does_not_overflow_the_stack() {
        let nodes = (0..200_000)
            .map(|i| Node {
                id: i.to_string(),
                parent: (i > 0).then(|| (i - 1).to_string()),
                item: Some(i),
            })
            .collect();
        assert_eq!(branches(nodes)[0].len(), 200_000);
    }
}
