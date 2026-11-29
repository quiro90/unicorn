//! Fusión de las listas de varias fuentes: RRF entre listas y deduplicación por ref.
use std::collections::HashMap;

use super::rank::presence;
use crate::fuse::{Signal, rrf};
use crate::model::{MEDIUM_SCORE, Origin, Ranked, Ref, Retrieved};

/// Candidatos únicos por ref, con el mejor de los repetidos.
#[derive(Default)]
struct Pool {
    items: Vec<Ranked>,
    ids: HashMap<Ref, usize>,
}

impl Pool {
    /// Suma una lista y devuelve sus ids en orden (cada id una sola vez).
    fn add(&mut self, ranked: Vec<Ranked>) -> Vec<usize> {
        let mut ranking: Vec<usize> = Vec::with_capacity(ranked.len());
        for r in ranked {
            let next = self.items.len();
            let id = *self
                .ids
                .entry(r.candidate.origin.reference())
                .or_insert(next);
            if id == next {
                self.items.push(r);
            } else if r.score > self.items[id].score {
                self.items[id] = r;
            }
            if !ranking.contains(&id) {
                ranking.push(id);
            }
        }
        ranking
    }
}

fn extend_unique(into: &mut Vec<String>, from: Vec<String>) {
    for item in from {
        if !into.contains(&item) {
            into.push(item);
        }
    }
}

/// Una sola lista ordenada con las de todas las fuentes; la primera aporta la vía, las
/// familias y los términos de la consulta.
pub(super) fn merge(mut lists: Vec<Retrieved>) -> Retrieved {
    if lists.len() <= 1 {
        return lists.pop().unwrap_or_default();
    }
    let mut merged = lists.remove(0);
    let mut pool = Pool::default();
    let mut rankings = vec![pool.add(std::mem::take(&mut merged.ranked))];
    for list in lists {
        merged.files_found += list.files_found;
        merged.stale += list.stale;
        extend_unique(&mut merged.warnings, list.warnings);
        extend_unique(&mut merged.expanded, list.expanded);
        if merged.terms.is_empty() {
            merged.terms = list.terms;
        }
        rankings.push(pool.add(list.ranked));
    }
    // los externos se puntuaron con sus propios términos: se comparan con los de la fusión
    for r in &mut pool.items {
        if !matches!(r.candidate.origin, Origin::Local { .. }) {
            r.present = presence(&merged.terms, &r.candidate);
        }
    }
    let signals: Vec<Signal> = rankings
        .into_iter()
        .map(|ranking| Signal {
            ranking,
            weight: 1.0,
        })
        .collect();
    let fused = rrf(pool.items.len(), &signals);
    let mut order: Vec<usize> = (0..fused.len()).collect();
    order.sort_by(|&a, &b| fused[b].total_cmp(&fused[a]).then(a.cmp(&b)));
    let mut slots: Vec<Option<Ranked>> = pool.items.into_iter().map(Some).collect();
    merged.ranked = order.into_iter().filter_map(|i| slots[i].take()).collect();
    merged.low_confidence = !merged.ranked.iter().any(|r| r.score >= MEDIUM_SCORE);
    // el orden ya no es el de la vía: sus topes de contenido dejan de valer
    merged.token_cap = None;
    merged.content_cap = None;
    merged
}
