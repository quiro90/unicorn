//! Grafo perezoso de relaciones entre los candidatos de una consulta (sin
//! índice): un nodo por candidato, aristas ponderadas de cuatro tipos.
//!
//! - contención: clase -> miembro (el símbolo del miembro cuelga del de la clase);
//! - referencia: un identificador del cuerpo es el nombre de otro símbolo;
//! - ruta: una entrada de tabla de rutas apunta a su servicio, y las entradas
//!   con la misma ruta literal (cliente y servidor) se enlazan entre sí;
//! - familia: mismo directorio, mismo contenedor y misma raíz de nombre.
use std::collections::{BTreeMap, HashMap};

use crate::family::split_name;
use crate::model::{Candidate, Ranked};
use crate::routes;
use crate::symbol::{container, identifiers, short_name};
use crate::tokenize::split_identifier;

/// Contención: el miembro es parte de la clase, la relación más fuerte.
const CONTAINS_WEIGHT: f32 = 1.0;
/// Familia: las acciones de un mismo flujo se necesitan entre sí.
const FAMILY_WEIGHT: f32 = 1.0;
/// Ruta: la tabla de rutas nombra explícitamente al servicio (o a su cliente).
const ROUTE_WEIGHT: f32 = 0.8;
/// Referencia: señal más débil y más ruidosa (un nombre puede citarse sin relación real).
const REFERENCE_WEIGHT: f32 = 0.5;
/// Un nombre de una sola palabra (`Start`, `Get`) se cita en cualquier parte: no enlaza.
const MIN_REFERENCE_WORDS: usize = 2;
/// Un nombre compartido por más símbolos que esto es ambiguo y no enlaza.
const MAX_NAME_FANOUT: usize = 8;
/// Tipos de símbolo que pueden formar familia (los miembros genéricos de una clase no).
const FAMILY_KINDS: &[&str] = &[
    "class",
    "struct",
    "interface",
    "record",
    "trait",
    "enum",
    "fn",
    "function",
    "method",
];

/// Miembro de una familia: su etiqueta (`Start`) y su nodo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMember {
    pub label: String,
    pub node: usize,
}

/// Símbolos con la misma raíz de nombre (`LocationShare` -> Start/Update/Get/Stop).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyGroup {
    pub root: String,
    pub members: Vec<GroupMember>,
}

#[derive(Debug, Clone, Default)]
pub struct Graph {
    neighbors: Vec<Vec<(usize, f32)>>,
    pub families: Vec<FamilyGroup>,
}

impl Graph {
    pub fn node_count(&self) -> usize {
        self.neighbors.len()
    }

    /// Vecinos del nodo con el peso de cada arista.
    pub fn neighbors(&self, node: usize) -> &[(usize, f32)] {
        &self.neighbors[node]
    }
}

/// Aristas no dirigidas; si dos relaciones unen el mismo par vale la más fuerte.
#[derive(Default)]
struct Edges(BTreeMap<(usize, usize), f32>);

impl Edges {
    fn link(&mut self, a: usize, b: usize, weight: f32) {
        if a != b {
            let w = self.0.entry((a.min(b), a.max(b))).or_insert(0.0);
            *w = w.max(weight);
        }
    }

    fn link_all(&mut self, nodes: &[usize], weight: f32) {
        for (i, &a) in nodes.iter().enumerate() {
            for &b in &nodes[i + 1..] {
                self.link(a, b, weight);
            }
        }
    }

    fn into_neighbors(self, n: usize) -> Vec<Vec<(usize, f32)>> {
        let mut neighbors = vec![Vec::new(); n];
        for ((a, b), w) in self.0 {
            neighbors[a].push((b, w));
            neighbors[b].push((a, w));
        }
        neighbors
    }
}

/// Construye el grafo de los candidatos (el nodo `i` es `ranked[i]`).
pub fn build(ranked: &[Ranked]) -> Graph {
    let cands: Vec<&Candidate> = ranked.iter().map(|r| &r.candidate).collect();
    let by_name = index_by_name(&cands);
    let mut edges = Edges::default();
    link_containment(&cands, &mut edges);
    link_references(&cands, &by_name, &mut edges);
    link_routes(&cands, &by_name, &mut edges);
    let families = find_families(&cands);
    for family in &families {
        let nodes: Vec<usize> = family.members.iter().map(|m| m.node).collect();
        edges.link_all(&nodes, FAMILY_WEIGHT);
    }
    Graph {
        neighbors: edges.into_neighbors(cands.len()),
        families,
    }
}

/// ¿Es un símbolo de código (no una sección de Markdown)?
fn is_code_symbol(c: &Candidate) -> bool {
    c.symbol.is_some() && c.kind.as_deref() != Some("section")
}

/// Nodos por nombre corto de símbolo, sin los nombres ambiguos.
fn index_by_name<'a>(cands: &[&'a Candidate]) -> HashMap<&'a str, Vec<usize>> {
    let mut index: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, c) in cands.iter().enumerate().filter(|(_, c)| is_code_symbol(c)) {
        if let Some(sym) = c.symbol.as_deref() {
            index.entry(short_name(sym)).or_default().push(i);
        }
    }
    index.retain(|_, nodes| nodes.len() <= MAX_NAME_FANOUT);
    index
}

/// `child` cuelga de `parent`: su símbolo es `parent` seguido de un separador.
fn is_member_of(parent: &str, child: &str) -> bool {
    child
        .strip_prefix(parent)
        .is_some_and(|rest| rest.starts_with("::") || rest.starts_with('.'))
}

fn link_containment(cands: &[&Candidate], edges: &mut Edges) {
    let mut by_path: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, c) in cands.iter().enumerate().filter(|(_, c)| is_code_symbol(c)) {
        by_path.entry(c.origin.path()).or_default().push(i);
    }
    for nodes in by_path.values() {
        for &parent in nodes {
            for &child in nodes {
                let (p, c) = (
                    cands[parent].symbol.as_deref(),
                    cands[child].symbol.as_deref(),
                );
                if let (Some(p), Some(c)) = (p, c)
                    && is_member_of(p, c)
                {
                    edges.link(parent, child, CONTAINS_WEIGHT);
                }
            }
        }
    }
}

/// ¿El nombre tiene varias palabras (`CheckRateLimit`) y por tanto es específico?
fn is_specific_name(name: &str) -> bool {
    split_identifier(name).len() >= MIN_REFERENCE_WORDS
}

fn link_references(cands: &[&Candidate], by_name: &HashMap<&str, Vec<usize>>, edges: &mut Edges) {
    for (i, c) in cands.iter().enumerate() {
        for ident in identifiers(&c.content)
            .into_iter()
            .filter(|id| is_specific_name(id))
        {
            for &j in by_name.get(ident).into_iter().flatten() {
                edges.link(i, j, REFERENCE_WEIGHT);
            }
        }
    }
}

fn link_routes(cands: &[&Candidate], by_name: &HashMap<&str, Vec<usize>>, edges: &mut Edges) {
    let mut by_literal: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, c) in cands.iter().enumerate() {
        for entry in routes::entries(c.origin.path(), &c.content) {
            by_literal.entry(entry.path).or_default().push(i);
            let target = entry.target.as_deref();
            for &j in target.and_then(|t| by_name.get(t)).into_iter().flatten() {
                edges.link(i, j, ROUTE_WEIGHT);
            }
        }
    }
    for nodes in by_literal.values() {
        edges.link_all(nodes, ROUTE_WEIGHT);
    }
}

/// Directorio de una ruta (`a/b/c.rs` -> `a/b`).
fn directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// Verbos distintos que debe tener una familia: sin ellos (`Request`/`Response` de un mismo
/// DTO) los nombres comparten raíz pero no forman un flujo.
const MIN_FAMILY_VERBS: usize = 2;

/// Familias: símbolos del mismo directorio y contenedor con la misma raíz y al
/// menos dos verbos distintos. Cada nombre cuenta una vez (el primero, el de mejor score).
fn find_families(cands: &[&Candidate]) -> Vec<FamilyGroup> {
    type Key<'a> = (&'a str, &'a str, String);
    let mut groups: BTreeMap<Key, FamilyGroup> = BTreeMap::new();
    for (node, c) in cands.iter().enumerate() {
        let Some(symbol) = c.symbol.as_deref() else {
            continue;
        };
        let name = short_name(symbol);
        let kind_ok = c.kind.as_deref().is_some_and(|k| FAMILY_KINDS.contains(&k));
        let Some(parts) = split_name(name).filter(|_| kind_ok) else {
            continue;
        };
        let Some(label) = parts.verb else {
            continue;
        };
        let key = (
            directory(c.origin.path()),
            container(symbol),
            parts.root_key,
        );
        let group = groups.entry(key).or_insert_with(|| FamilyGroup {
            root: parts.root_display,
            members: Vec::new(),
        });
        if !group.members.iter().any(|m| m.label == label) {
            group.members.push(GroupMember { label, node });
        }
    }
    groups
        .into_values()
        .filter(|group| group.members.len() >= MIN_FAMILY_VERBS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Origin, Relevance};

    fn node(path: &str, symbol: Option<&str>, kind: &str, content: &str) -> Ranked {
        Ranked {
            candidate: Candidate {
                origin: Origin::local(path, 1, 1),
                content: content.into(),
                symbol: symbol.map(String::from),
                kind: Some(kind.into()),
                matches: vec![],
                signature: None,
                name_match: false,
                decl_line: 1,
                members: vec![],
            },
            score: 0.5,
            relevance: Relevance::Medium,
            present: vec![],
            via_family: false,
            boost: 0.0,
        }
    }

    fn class(path: &str, name: &str, content: &str) -> Ranked {
        node(path, Some(name), "class", content)
    }

    fn weight(g: &Graph, a: usize, b: usize) -> Option<f32> {
        g.neighbors(a)
            .iter()
            .find(|(n, _)| *n == b)
            .map(|(_, w)| *w)
    }

    #[test]
    fn class_contains_its_methods() {
        let g = build(&[
            class("a/Svc.cs", "Svc", ""),
            node("a/Svc.cs", Some("Svc.Run"), "method", ""),
            node("b/Other.cs", Some("Svc.Run"), "method", ""),
        ]);
        assert_eq!(weight(&g, 0, 1), Some(CONTAINS_WEIGHT));
        assert_eq!(weight(&g, 0, 2), None, "otro archivo no es miembro");
    }

    #[test]
    fn specific_identifiers_in_the_body_are_references() {
        let g = build(&[
            node(
                "a.cs",
                Some("Caller.Run"),
                "method",
                "CheckRateLimit(x); Get(y);",
            ),
            node("b.cs", Some("RateLimitHelper.CheckRateLimit"), "method", ""),
            node("c.cs", Some("Get"), "fn", ""),
        ]);
        assert_eq!(weight(&g, 0, 1), Some(REFERENCE_WEIGHT));
        assert_eq!(weight(&g, 0, 2), None, "un nombre de una palabra no enlaza");
    }

    #[test]
    fn route_entry_points_to_its_service_and_matching_client() {
        let table = r#"group.MapCommand<A, B, StartShareService>("/locations/start")"#;
        let client = "await _http.chatPost(\n '/locations/start', body);";
        let g = build(&[
            node("Routes.cs", None, "method", table),
            class("Services/StartShareService.cs", "StartShareService", ""),
            node("client.dart", Some("Client.start"), "method", client),
        ]);
        assert_eq!(weight(&g, 0, 1), Some(ROUTE_WEIGHT));
        assert_eq!(weight(&g, 0, 2), Some(ROUTE_WEIGHT));
    }

    #[test]
    fn family_groups_same_root_in_the_same_directory() {
        let dir = "backend/Services";
        let g = build(&[
            class(
                &format!("{dir}/StartLocationShareService.cs"),
                "StartLocationShareService",
                "",
            ),
            class(
                &format!("{dir}/StopLocationShareService.cs"),
                "StopLocationShareService",
                "",
            ),
            class(
                "other/GetLocationShareService.cs",
                "GetLocationShareService",
                "",
            ),
            class(
                &format!("{dir}/RegisterDeviceService.cs"),
                "RegisterDeviceService",
                "",
            ),
            class(
                &format!("{dir}/LocationShareHelper.cs"),
                "LocationShareHelper",
                "",
            ),
        ]);
        assert_eq!(g.families.len(), 1);
        let family = &g.families[0];
        assert_eq!(family.root, "LocationShare");
        let labels: Vec<&str> = family.members.iter().map(|m| m.label.as_str()).collect();
        assert_eq!(labels, ["Start", "Stop"]);
        assert_eq!(weight(&g, 0, 1), Some(FAMILY_WEIGHT));
        assert_eq!(weight(&g, 0, 2), None, "otro directorio no es familia");
    }

    #[test]
    fn duplicate_chunks_of_one_name_do_not_make_a_family() {
        let g = build(&[
            class("a/StartDeviceService.cs", "StartDeviceService", ""),
            class(
                "a/StartDeviceService.cs",
                "StartDeviceService",
                "second chunk",
            ),
        ]);
        assert!(g.families.is_empty());
    }

    #[test]
    fn names_without_verbs_share_a_root_but_not_a_flow() {
        let g = build(&[
            class(
                "a/LocationShareStartRequest.cs",
                "LocationShareStartRequest",
                "",
            ),
            class(
                "a/LocationShareStartResponse.cs",
                "LocationShareStartResponse",
                "",
            ),
        ]);
        assert!(g.families.is_empty());
    }

    #[test]
    fn markdown_sections_are_not_symbols() {
        let g = build(&[
            node("a.md", Some("Doc > CheckRateLimit"), "section", ""),
            node("b.cs", Some("X.Run"), "method", "CheckRateLimit()"),
        ]);
        assert_eq!(weight(&g, 0, 1), None);
    }
}
