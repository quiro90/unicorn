//! Relaciones entre los candidatos léxicos: grafo -> PageRank personalizado ->
//! fusión RRF con el orden léxico, y selección de las familias a entregar.
use crate::fuse::{Signal, personalized_pagerank, ranking_by_mass, rrf};
use crate::graph::{self, FamilyGroup};
use crate::model::{Family, FamilyMember, MAX_FAMILIES, Ranked};

/// Mejores resultados léxicos que siembran la caminata (el resto no define la intención).
const SEED_COUNT: usize = 10;
/// Peso de la señal léxica en la fusión: es la señal primaria.
const LEXICAL_WEIGHT: f32 = 1.0;
/// Peso de la señal de grafo: ~un tercio de la léxica. Calibrado con `unicorn eval` en
/// puchiapp (0.0-0.5): con 0.4 o más un acierto documental sale del top 10 (R@10 0.75 -> 0.65).
const GRAPH_WEIGHT: f32 = 0.3;
/// Miembros de una familia que se entregan como máximo (los de más masa).
const MAX_FAMILY_MEMBERS: usize = 6;
/// Masa mínima de una familia (1/200 de la caminata): por debajo solo la alcanza el ruido
/// de aristas de referencia lejanas, no la intención de la consulta.
const MIN_FAMILY_MASS: f32 = 0.005;

/// Candidatos reordenados por la fusión y las familias que se entregan.
pub struct Related {
    pub ranked: Vec<Ranked>,
    pub families: Vec<Family>,
}

/// Fusiona el orden léxico (`ranked`, por score descendente) con el grafo.
/// `min_score` decide qué miembros de una familia entran solo por ella (su score
/// léxico no lo alcanza). Se conservan `max_candidates`.
pub fn relate(ranked: Vec<Ranked>, min_score: f32, max_candidates: usize) -> Related {
    relate_seeded(ranked, min_score, max_candidates, &[])
}

/// Como [`relate`], con semillas extra del PageRank (`--near`): pesan como el mejor resultado.
pub fn relate_seeded(
    ranked: Vec<Ranked>,
    min_score: f32,
    max_candidates: usize,
    extra_seeds: &[usize],
) -> Related {
    let graph = graph::build(&ranked);
    let n = ranked.len();
    let top = ranked.first().map_or(1.0, |r| r.score);
    let mut seeds: Vec<(usize, f32)> = ranked
        .iter()
        .enumerate()
        .take(SEED_COUNT)
        .map(|(i, r)| (i, r.score))
        .collect();
    for &i in extra_seeds {
        if i < n && !seeds.iter().any(|(s, _)| *s == i) {
            seeds.push((i, top));
        }
    }
    let mass = personalized_pagerank(&graph, &seeds);
    let fused = rrf(
        n,
        &[
            Signal {
                ranking: (0..n).collect(),
                weight: LEXICAL_WEIGHT,
            },
            Signal {
                ranking: ranking_by_mass(&mass),
                weight: GRAPH_WEIGHT,
            },
        ],
    );
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| fused[b].total_cmp(&fused[a]).then(a.cmp(&b)));

    let chosen = choose_families(graph.families, &mass);
    let order = group_families(order, &chosen, &fused);
    let mut ranked = permute(ranked, &order);
    ranked.truncate(max_candidates);
    for (i, r) in ranked.iter_mut().enumerate() {
        r.via_family = chosen
            .iter()
            .any(|g| g.members.iter().any(|m| m.node == order[i]))
            && r.score < min_score;
    }
    let families = deliverable_families(&chosen, &ranked, &order);
    Related { ranked, families }
}

/// Las `MAX_FAMILIES` familias de más masa que llegan a `MIN_FAMILY_MASS`, cada
/// una con sus `MAX_FAMILY_MEMBERS` miembros de más masa.
fn choose_families(groups: Vec<FamilyGroup>, mass: &[f32]) -> Vec<FamilyGroup> {
    let family_mass = |g: &FamilyGroup| g.members.iter().map(|m| mass[m.node]).sum::<f32>();
    let mut groups: Vec<FamilyGroup> = groups
        .into_iter()
        .filter(|g| family_mass(g) >= MIN_FAMILY_MASS)
        .collect();
    groups.sort_by(|a, b| family_mass(b).total_cmp(&family_mass(a)));
    groups.truncate(MAX_FAMILIES);
    for g in &mut groups {
        g.members.sort_by(|a, b| {
            mass[b.node]
                .total_cmp(&mass[a.node])
                .then(a.node.cmp(&b.node))
        });
        g.members.truncate(MAX_FAMILY_MEMBERS);
    }
    groups
}

/// Junta cada familia elegida tras su primer miembro en el orden fusionado.
fn group_families(order: Vec<usize>, chosen: &[FamilyGroup], fused: &[f32]) -> Vec<usize> {
    let family_of = |node: usize| {
        chosen
            .iter()
            .find(|g| g.members.iter().any(|m| m.node == node))
    };
    let mut placed = vec![false; order.len()];
    let mut grouped = Vec::with_capacity(order.len());
    for &node in &order {
        if std::mem::replace(&mut placed[node], true) {
            continue;
        }
        grouped.push(node);
        let Some(family) = family_of(node) else {
            continue;
        };
        let mut siblings: Vec<usize> = family.members.iter().map(|m| m.node).collect();
        siblings.sort_by(|&a, &b| fused[b].total_cmp(&fused[a]).then(a.cmp(&b)));
        for sibling in siblings {
            if !std::mem::replace(&mut placed[sibling], true) {
                grouped.push(sibling);
            }
        }
    }
    grouped
}

/// Reordena `items` según `order` (cada índice aparece una vez).
fn permute(items: Vec<Ranked>, order: &[usize]) -> Vec<Ranked> {
    let mut slots: Vec<Option<Ranked>> = items.into_iter().map(Some).collect();
    order
        .iter()
        .map(|&i| slots[i].take().expect("el orden es una permutación"))
        .collect()
}

/// Familias con al menos dos miembros dentro de los candidatos conservados.
fn deliverable_families(chosen: &[FamilyGroup], ranked: &[Ranked], order: &[usize]) -> Vec<Family> {
    chosen
        .iter()
        .filter_map(|g| {
            let members: Vec<FamilyMember> = ranked
                .iter()
                .zip(order)
                .filter_map(|(r, node)| {
                    let m = g.members.iter().find(|m| m.node == *node)?;
                    Some(FamilyMember {
                        label: m.label.clone(),
                        path: r.candidate.origin.path().to_owned(),
                        line: r.candidate.start_line(),
                    })
                })
                .collect();
            (members.len() >= 2).then(|| Family {
                root: g.root.clone(),
                members,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Candidate, Origin, Relevance};

    fn class(name: &str, score: f32, content: &str) -> Ranked {
        Ranked {
            candidate: Candidate {
                origin: Origin::local(format!("svc/{name}.cs"), 1, 3),
                content: content.into(),
                symbol: Some(name.into()),
                kind: Some("class".into()),
                matches: vec![],
                signature: None,
                name_match: false,
                decl_line: 1,
                members: vec![],
            },
            score,
            relevance: Relevance::from_score(score),
            present: vec![],
            via_family: false,
            boost: 0.0,
        }
    }

    fn symbols(r: &Related) -> Vec<&str> {
        r.ranked
            .iter()
            .map(|x| x.candidate.symbol.as_deref().unwrap())
            .collect()
    }

    /// Un candidato fuerte de la familia `LocationShare`, tres débiles y ruido entre medias.
    fn flow() -> Vec<Ranked> {
        vec![
            class("UpdateLocationShareService", 0.8, ""),
            class("Noise1", 0.7, ""),
            class("Noise2", 0.6, ""),
            class("StartLocationShareService", 0.2, ""),
            class("GetLocationShareService", 0.15, ""),
            class("StopLocationShareService", 0.1, ""),
        ]
    }

    #[test]
    fn family_members_follow_their_strongest_member() {
        let r = relate(flow(), 0.5, 100);
        let names = symbols(&r);
        assert_eq!(names[0], "UpdateLocationShareService");
        let family: Vec<&str> = names[1..4].to_vec();
        assert!(
            family.iter().all(|n| n.ends_with("LocationShareService")),
            "{names:?}"
        );
    }

    #[test]
    fn weak_members_enter_only_through_their_family() {
        let r = relate(flow(), 0.5, 100);
        let via: Vec<(&str, bool)> = r
            .ranked
            .iter()
            .map(|x| (x.candidate.symbol.as_deref().unwrap(), x.via_family))
            .collect();
        assert!(via.contains(&("StartLocationShareService", true)));
        assert!(via.contains(&("UpdateLocationShareService", false)));
        assert!(via.contains(&("Noise2", false)));
        assert_eq!(r.families.len(), 1);
        let labels: Vec<&str> = r.families[0]
            .members
            .iter()
            .map(|m| m.label.as_str())
            .collect();
        assert_eq!(labels.len(), 4);
        assert!(labels.contains(&"Stop") && labels.contains(&"Update"));
        assert_eq!(r.families[0].root, "LocationShare");
    }

    #[test]
    fn a_family_unrelated_to_the_seeds_is_ignored() {
        // los miembros no son semillas ni enlazan con ellas: sin masa, sin familia
        let mut v: Vec<Ranked> = (0..SEED_COUNT)
            .map(|i| class(&format!("Noise{i}"), 0.9 - i as f32 * 0.01, ""))
            .collect();
        v.extend(flow().into_iter().skip(3));
        let r = relate(v, 0.5, 100);
        assert!(r.families.is_empty());
        assert!(r.ranked.iter().all(|x| !x.via_family));
    }

    #[test]
    fn graph_signal_lifts_what_the_seeds_reference() {
        // el mejor resultado cita a `RareCollaborator`: sube sobre un candidato
        // sin relación y con un score algo mayor
        let mut v: Vec<Ranked> = (0..SEED_COUNT)
            .map(|i| class(&format!("Noise{i}"), 0.9 - i as f32 * 0.01, ""))
            .collect();
        v[0].candidate.content = "RareCollaborator".into();
        v.push(class("Unrelated", 0.31, ""));
        v.push(class("RareCollaborator", 0.3, ""));
        let r = relate(v, 0.5, 100);
        let names = symbols(&r);
        let at = |n: &str| names.iter().position(|x| *x == n).unwrap();
        assert!(at("RareCollaborator") < at("Unrelated"), "{names:?}");
    }

    #[test]
    fn truncation_drops_families_that_lose_members() {
        let r = relate(flow(), 0.5, 1);
        assert_eq!(r.ranked.len(), 1);
        assert!(r.families.is_empty());
    }
}
