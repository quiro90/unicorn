//! Fusión de señales: PageRank personalizado sobre el grafo de relaciones y
//! Reciprocal Rank Fusion (RRF) de las listas ordenadas por cada señal.
use crate::graph::Graph;

/// Probabilidad de volver a las semillas en cada paso (el α clásico de PageRank personalizado).
const RESTART: f32 = 0.15;
/// Iteraciones de la caminata: 20 bastan para converger con α = 0.15 en grafos de este tamaño.
const ITERATIONS: usize = 20;
/// Constante de RRF: amortigua el peso de los primeros puestos (valor estándar de la literatura).
const RRF_K: f32 = 60.0;

/// Una señal ordenada: ids de mejor a peor y su peso en la fusión.
pub struct Signal {
    pub ranking: Vec<usize>,
    pub weight: f32,
}

/// PageRank con reinicio sobre las `seeds` (nodo, peso); devuelve la masa de cada nodo.
pub fn personalized_pagerank(graph: &Graph, seeds: &[(usize, f32)]) -> Vec<f32> {
    let n = graph.node_count();
    let mut restart = vec![0.0f32; n];
    for &(node, weight) in seeds {
        restart[node] += weight;
    }
    let total: f32 = restart.iter().sum();
    if total <= 0.0 {
        return vec![0.0; n];
    }
    restart.iter_mut().for_each(|r| *r /= total);

    let mut rank = restart.clone();
    for _ in 0..ITERATIONS {
        let mut next: Vec<f32> = restart.iter().map(|r| RESTART * r).collect();
        let mut dangling = 0.0f32;
        for (node, &mass) in rank.iter().enumerate() {
            let edges = graph.neighbors(node);
            let out: f32 = edges.iter().map(|(_, w)| w).sum();
            if out == 0.0 {
                dangling += mass;
                continue;
            }
            for &(to, w) in edges {
                next[to] += (1.0 - RESTART) * mass * w / out;
            }
        }
        // la masa de los nodos sin aristas vuelve a las semillas
        for (n, r) in next.iter_mut().zip(&restart) {
            *n += (1.0 - RESTART) * dangling * r;
        }
        rank = next;
    }
    rank
}

/// Orden de los nodos con masa positiva, de mayor a menor (desempate por índice).
pub fn ranking_by_mass(mass: &[f32]) -> Vec<usize> {
    let mut ids: Vec<usize> = (0..mass.len()).filter(|&i| mass[i] > 0.0).collect();
    ids.sort_by(|&a, &b| mass[b].total_cmp(&mass[a]).then(a.cmp(&b)));
    ids
}

/// RRF: cada señal aporta `peso / (K + puesto)` a los ids que ordena.
pub fn rrf(n: usize, signals: &[Signal]) -> Vec<f32> {
    let mut fused = vec![0.0f32; n];
    for signal in signals {
        for (place, &id) in signal.ranking.iter().enumerate() {
            fused[id] += signal.weight / (RRF_K + place as f32 + 1.0);
        }
    }
    fused
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph;
    use crate::model::{Candidate, Origin, Ranked, Relevance};

    fn chain(contents: &[&str]) -> Graph {
        // nodo i = método `Ci.Run`; el contenido nombra a los demás
        let ranked: Vec<Ranked> = contents
            .iter()
            .enumerate()
            .map(|(i, content)| Ranked {
                candidate: Candidate {
                    origin: Origin::local(format!("f{i}.cs"), 1, 1),
                    content: (*content).into(),
                    symbol: Some(format!("Service{i}Helper")),
                    kind: Some("class".into()),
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
            })
            .collect();
        graph::build(&ranked)
    }

    #[test]
    fn mass_flows_from_the_seed_to_its_neighbours() {
        // 0 cita a 1; 2 está aislado
        let g = chain(&["Service1Helper", "", ""]);
        let mass = personalized_pagerank(&g, &[(0, 1.0)]);
        assert!(mass[0] > mass[1] && mass[1] > mass[2], "{mass:?}");
        assert!(mass[2] == 0.0);
        let total: f32 = mass.iter().sum();
        assert!((total - 1.0).abs() < 1e-3, "{total}");
    }

    #[test]
    fn without_seeds_there_is_no_mass() {
        let g = chain(&["", ""]);
        assert_eq!(personalized_pagerank(&g, &[]), vec![0.0, 0.0]);
    }

    #[test]
    fn ranking_skips_nodes_without_mass() {
        assert_eq!(ranking_by_mass(&[0.1, 0.0, 0.3, 0.1]), vec![2, 0, 3]);
    }

    #[test]
    fn rrf_rewards_agreement_between_signals() {
        let signals = [
            Signal {
                ranking: vec![0, 1, 2],
                weight: 1.0,
            },
            Signal {
                ranking: vec![2, 1],
                weight: 1.0,
            },
        ];
        let fused = rrf(3, &signals);
        // el 1 es 2º en ambas; el 2 es 3º y 1º; el 0 solo está en una
        assert!(fused[1] > fused[0]);
        assert!(fused[2] > fused[1]);
    }

    #[test]
    fn rrf_weights_scale_each_signal() {
        let fused = rrf(
            2,
            &[
                Signal {
                    ranking: vec![0],
                    weight: 1.0,
                },
                Signal {
                    ranking: vec![1],
                    weight: 0.5,
                },
            ],
        );
        assert!(fused[0] > fused[1]);
    }
}
