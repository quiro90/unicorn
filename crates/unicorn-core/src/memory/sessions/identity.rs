//! Regla de identidad de mensajes: decide, antes de extraer con el LLM, si una intervención ya se
//! procesó. Pura y determinista: solo mira de dónde viene y su contenido exacto, sin SQLite,
//! vectores ni umbrales. Ante la duda, una intervención es nueva y se conserva.
use std::collections::{HashMap, HashSet};

use super::transcript::{Role, SessionLink};

/// Un proveedor y el ID de una de sus sesiones.
type SessionKey = (String, String);

/// El historial del que se lee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub path: String,
    pub agent: String,
    pub session: String,
    pub links: Vec<SessionLink>,
}

/// Una intervención tal como la guardó el cliente, ya limpia y censurada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intervention {
    /// Sesión donde se escribió por primera vez; un ID de mensaje corto solo vale dentro de ella.
    pub origin_session: String,
    pub msg_id: Option<String>,
    pub role: Role,
    pub at: String,
    /// Dónde empieza en el historial; no se repite dentro de una fuente.
    pub offset: u64,
    pub hash: u64,
    /// Cuántas veces apareció ya en la fuente el mismo rol, fecha y contenido, contando esta.
    pub occurrence: u32,
    /// Lo mismo sin mirar la fecha: una copia puede cambiarla.
    pub session_occurrence: u32,
}

/// Huella del texto ya censurado.
pub fn content_hash(text: &str) -> u64 {
    xxhash_rust::xxh3::xxh3_64(text.as_bytes())
}

/// Numera las apariciones dentro de una fuente: distingue dos mensajes idénticos, también cuando
/// no tienen fecha o los iguala la censura.
#[derive(Debug, Default)]
pub struct Occurrences {
    dated: HashMap<(Role, String, u64), u32>,
    any_date: HashMap<(Role, u64), u32>,
}

impl Occurrences {
    /// Cuenta una aparición y devuelve su número, con y sin la fecha.
    pub fn count(&mut self, role: Role, at: &str, hash: u64) -> (u32, u32) {
        let dated = self.dated.entry((role, at.to_owned(), hash)).or_default();
        let any_date = self.any_date.entry((role, hash)).or_default();
        *dated += 1;
        *any_date += 1;
        (*dated, *any_date)
    }
}

/// Un mensaje ya procesado.
#[derive(Debug, Clone)]
pub struct Known {
    pub agent: String,
    pub origin_session: String,
    pub msg_id: Option<String>,
    pub role: Role,
    pub hash: u64,
    pub session_occurrence: u32,
}

/// Dónde se vio un mensaje.
#[derive(Debug, Clone)]
pub struct Place {
    pub path: String,
    pub agent: String,
    pub session: String,
    pub at: String,
    pub occurrence: u32,
}

/// Lo que se sabe de los mensajes de un proyecto.
#[derive(Debug, Default)]
pub struct Index {
    messages: HashMap<i64, Known>,
    /// Con ID: proveedor, sesión original, ID y contenido. Un contenido nuevo es otro mensaje.
    by_id: HashMap<(String, String, String, u64), i64>,
    /// Por lugar: fuente, rol, fecha, contenido y aparición.
    by_place: HashMap<(String, Role, String, u64, u32), i64>,
    by_content: HashMap<(Role, u64, u32), Vec<i64>>,
    sessions: HashMap<i64, HashSet<SessionKey>>,
    links: HashMap<SessionKey, HashSet<SessionKey>>,
}

impl Index {
    pub fn add_message(&mut self, id: i64, known: Known) {
        if let Some(msg_id) = &known.msg_id {
            let key = (
                known.agent.clone(),
                known.origin_session.clone(),
                msg_id.clone(),
                known.hash,
            );
            self.by_id.insert(key, id);
        }
        self.by_content
            .entry((known.role, known.hash, known.session_occurrence))
            .or_default()
            .push(id);
        self.sessions
            .entry(id)
            .or_default()
            .insert((known.agent.clone(), known.origin_session.clone()));
        self.messages.insert(id, known);
    }

    /// Anota dónde se vio un mensaje que ya está en el índice.
    pub fn add_place(&mut self, id: i64, place: Place) {
        let Some(known) = self.messages.get(&id) else {
            return;
        };
        self.by_place.insert(
            (
                place.path,
                known.role,
                place.at,
                known.hash,
                place.occurrence,
            ),
            id,
        );
        self.sessions
            .entry(id)
            .or_default()
            .insert((place.agent, place.session));
    }

    /// Un vínculo vale en los dos sentidos: la copia puede procesarse antes que el original.
    pub fn add_link(&mut self, agent: &str, session: &str, link: &SessionLink) {
        let a = (agent.to_owned(), session.to_owned());
        let b = (link.agent.clone(), link.session.clone());
        self.links.entry(a.clone()).or_default().insert(b.clone());
        self.links.entry(b).or_default().insert(a);
    }

    /// El mensaje ya procesado que es `item`, o `None` si es nuevo.
    pub fn find(&self, reading: &Reading, item: &Intervention) -> Option<i64> {
        let same_message = match &item.msg_id {
            Some(msg_id) => self.find_id(&reading.agent, &item.origin_session, msg_id, item.hash),
            None => self.by_place.get(&(
                reading.path.clone(),
                item.role,
                item.at.clone(),
                item.hash,
                item.occurrence,
            )),
        };
        same_message
            .copied()
            .or_else(|| self.find_linked(reading, item))
    }

    /// Suma al índice una intervención recién resuelta como el mensaje `id`.
    pub fn observe(&mut self, reading: &Reading, item: &Intervention, id: i64) {
        if !self.messages.contains_key(&id) {
            self.add_message(
                id,
                Known {
                    agent: reading.agent.clone(),
                    origin_session: item.origin_session.clone(),
                    msg_id: item.msg_id.clone(),
                    role: item.role,
                    hash: item.hash,
                    session_occurrence: item.session_occurrence,
                },
            );
        }
        self.add_place(
            id,
            Place {
                path: reading.path.clone(),
                agent: reading.agent.clone(),
                session: reading.session.clone(),
                at: item.at.clone(),
                occurrence: item.occurrence,
            },
        );
    }

    /// Los offsets de las intervenciones nuevas de `items`. Cada una se suma al índice, así una
    /// repetición dentro de la misma lectura también se reconoce.
    pub fn unseen<'a>(
        &mut self,
        reading: &Reading,
        items: impl IntoIterator<Item = &'a Intervention>,
    ) -> HashSet<u64> {
        let mut fresh = HashSet::new();
        for item in items {
            let id = self.find(reading, item).unwrap_or_else(|| {
                fresh.insert(item.offset);
                // todavía no está en la base: un ID que no choca con los de SQLite
                -(self.messages.len() as i64) - 1
            });
            self.observe(reading, item, id);
        }
        fresh
    }

    fn find_id(&self, agent: &str, session: &str, msg_id: &str, hash: u64) -> Option<&i64> {
        self.by_id.get(&(
            agent.to_owned(),
            session.to_owned(),
            msg_id.to_owned(),
            hash,
        ))
    }

    /// Una copia en una sesión vinculada: el mismo ID o, si alguna de las dos no tiene un ID
    /// comparable, igual rol, contenido y número de aparición.
    fn find_linked(&self, reading: &Reading, item: &Intervention) -> Option<i64> {
        let linked = self.linked_sessions(reading, item);
        if linked.is_empty() {
            return None;
        }
        if let Some(msg_id) = &item.msg_id
            && let Some(id) = linked
                .iter()
                .filter(|(agent, _)| *agent == reading.agent)
                .find_map(|(agent, session)| self.find_id(agent, session, msg_id, item.hash))
        {
            return Some(*id);
        }
        self.by_content
            .get(&(item.role, item.hash, item.session_occurrence))?
            .iter()
            .copied()
            .find(|id| {
                let known = &self.messages[id];
                let ids_differ =
                    known.agent == reading.agent && known.msg_id.is_some() && item.msg_id.is_some();
                !ids_differ && !self.sessions[id].is_disjoint(&linked)
            })
    }

    /// Las sesiones vinculadas, directamente o a través de otra.
    fn linked_sessions(&self, reading: &Reading, item: &Intervention) -> HashSet<SessionKey> {
        let own = [&reading.session, &item.origin_session]
            .map(|session| (reading.agent.clone(), session.clone()));
        let mut found: HashSet<SessionKey> = own.iter().cloned().collect();
        let mut queue: Vec<SessionKey> = own.to_vec();
        while let Some(session) = queue.pop() {
            for next in self.links.get(&session).into_iter().flatten() {
                if found.insert(next.clone()) {
                    queue.push(next.clone());
                }
            }
        }
        for session in &own {
            found.remove(session);
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(agent: &str, path: &str, session: &str) -> Reading {
        Reading {
            path: path.into(),
            agent: agent.into(),
            session: session.into(),
            links: vec![],
        }
    }

    fn item(session: &str, msg_id: Option<&str>, text: &str, occurrence: u32) -> Intervention {
        Intervention {
            origin_session: session.into(),
            msg_id: msg_id.map(str::to_owned),
            role: Role::User,
            at: String::new(),
            offset: u64::from(occurrence),
            hash: content_hash(text),
            occurrence,
            session_occurrence: occurrence,
        }
    }

    fn link(agent: &str, session: &str) -> SessionLink {
        SessionLink {
            agent: agent.into(),
            session: session.into(),
        }
    }

    #[test]
    fn the_same_id_is_a_copy_only_with_the_same_content() {
        let mut index = Index::default();
        let (a, b) = (reading("claude", "/a", "s1"), reading("claude", "/b", "s2"));
        let first = item("s1", Some("u1"), "hola", 1);
        index.observe(&a, &first, 1);
        assert_eq!(index.find(&a, &first), Some(1));
        assert_eq!(index.find(&b, &first), Some(1), "copia en otra fuente");
        let edited = item("s1", Some("u1"), "hola editado", 1);
        assert_eq!(index.find(&a, &edited), None);
        index.observe(&a, &edited, 2);
        // las dos versiones siguen siendo conocidas: releer una no reprocesa la otra
        assert_eq!(index.find(&b, &first), Some(1));
        assert_eq!(index.find(&b, &edited), Some(2));
    }

    #[test]
    fn a_short_id_only_counts_inside_its_session_and_provider() {
        let mut index = Index::default();
        index.observe(
            &reading("minimax", "/1", "s1"),
            &item("s1", Some("1"), "hola", 1),
            1,
        );
        let find = |agent: &str, session: &str, id: &str| {
            index.find(
                &reading(agent, "/2", session),
                &item(session, Some(id), "hola", 1),
            )
        };
        assert_eq!(find("minimax", "s1", "1"), Some(1));
        assert_eq!(find("minimax", "s2", "1"), None);
        assert_eq!(find("minimax", "s1", "2"), None);
        assert_eq!(find("gemini", "s1", "1"), None);
    }

    #[test]
    fn without_id_the_source_and_the_occurrence_decide() {
        let mut index = Index::default();
        let a = reading("qwen", "/a", "s1");
        let repeated = [item("s1", None, "dale", 1), item("s1", None, "dale", 2)];
        assert_eq!(index.unseen(&a, &repeated).len(), 2);
        assert!(index.unseen(&a, &repeated).is_empty());
        assert_eq!(index.find(&a, &item("s1", None, "dale", 3)), None);
        // otro perfil u otro cliente con el mismo texto
        for other in [reading("qwen", "/b", "s1"), reading("cursor", "/c", "s1")] {
            assert_eq!(index.find(&other, &repeated[0]), None);
        }
    }

    #[test]
    fn linked_sessions_share_messages_in_both_arrival_orders() {
        let (parent, fork) = (
            reading("codex", "/parent", "t1"),
            reading("codex", "/fork", "t2"),
        );
        for (first, second) in [(&parent, &fork), (&fork, &parent)] {
            let mut index = Index::default();
            index.add_link("codex", "t2", &link("codex", "t1"));
            index.observe(first, &item(&first.session, None, "usemos SQLite", 1), 1);
            let again = |text: &str, occurrence| {
                index.find(second, &item(&second.session, None, text, occurrence))
            };
            assert_eq!(again("usemos SQLite", 1), Some(1));
            assert_eq!(again("usemos SQLite", 2), None);
            assert_eq!(again("usemos Postgres", 1), None);
        }
    }

    #[test]
    fn a_link_crosses_providers_and_chains_but_never_merges_different_ids() {
        let mut index = Index::default();
        index.add_link("codex", "t3", &link("codex", "t2"));
        index.add_link("codex", "t2", &link("claude", "s1"));
        index.observe(
            &reading("claude", "/claude", "s1"),
            &item("s1", Some("u1"), "hola", 1),
            1,
        );
        let far = reading("codex", "/codex", "t3");
        assert_eq!(
            index.find(&far, &item("t3", Some("m9"), "hola", 1)),
            Some(1)
        );
        index.add_link("claude", "s2", &link("claude", "s1"));
        let fork = reading("claude", "/fork", "s2");
        let in_fork = |id: &str| index.find(&fork, &item("s2", Some(id), "hola", 1));
        assert_eq!(in_fork("u1"), Some(1));
        assert_eq!(in_fork("u2"), None);
    }
}
