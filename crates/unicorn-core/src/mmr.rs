//! MMR (Maximal Marginal Relevance): reordena los candidatos para cubrir
//! piezas distintas en lugar de repetir el mismo contenido.
use std::collections::HashSet;

/// Equilibrio relevancia/diversidad: 0.7 prioriza la relevancia pero penaliza lo repetido.
const LAMBDA: f32 = 0.7;
/// Peso de «mismo archivo» en la similitud; el resto es el solapamiento de tokens.
const SAME_FILE_WEIGHT: f32 = 0.5;

/// Lo que MMR necesita saber de un candidato.
pub struct Item<'a> {
    /// Relevancia (score) del candidato.
    pub relevance: f32,
    pub file: &'a str,
    pub tokens: HashSet<String>,
    /// Los miembros de una misma familia se piden juntos: no se penalizan entre sí.
    pub family: Option<usize>,
}

/// Similitud 0..=1: mismo archivo y solapamiento (Jaccard) de tokens.
fn similarity(a: &Item, b: &Item) -> f32 {
    if a.family.is_some() && a.family == b.family {
        return 0.0;
    }
    let same_file = if a.file == b.file { 1.0 } else { 0.0 };
    let shared = a.tokens.intersection(&b.tokens).count() as f32;
    let union = (a.tokens.len() + b.tokens.len()) as f32 - shared;
    let overlap = if union > 0.0 { shared / union } else { 0.0 };
    SAME_FILE_WEIGHT * same_file + (1.0 - SAME_FILE_WEIGHT) * overlap
}

/// Índices de `items` en orden MMR: el más relevante primero y, después, el que
/// más aporta (`λ·relevancia − (1−λ)·similitud máxima con lo ya elegido`).
pub fn reorder(items: &[Item]) -> Vec<usize> {
    let top = items.iter().map(|i| i.relevance).fold(0.0, f32::max);
    let relevance = |i: usize| {
        if top > 0.0 {
            items[i].relevance / top
        } else {
            0.0
        }
    };
    let mut remaining: Vec<usize> = (0..items.len()).collect();
    let mut picked: Vec<usize> = Vec::with_capacity(items.len());
    while !remaining.is_empty() {
        let value = |c: usize| {
            let closest = picked
                .iter()
                .map(|&p| similarity(&items[c], &items[p]))
                .fold(0.0, f32::max);
            LAMBDA * relevance(c) - (1.0 - LAMBDA) * closest
        };
        let best = (0..remaining.len())
            .max_by(|&a, &b| {
                value(remaining[a])
                    .total_cmp(&value(remaining[b]))
                    .then(remaining[b].cmp(&remaining[a]))
            })
            .expect("quedan candidatos");
        picked.push(remaining.remove(best));
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item<'a>(relevance: f32, file: &'a str, tokens: &[&str]) -> Item<'a> {
        Item {
            relevance,
            file,
            tokens: tokens.iter().map(|t| t.to_string()).collect(),
            family: None,
        }
    }

    #[test]
    fn keeps_the_relevance_order_when_everything_is_different() {
        let items = [
            item(0.9, "a", &["x"]),
            item(0.8, "b", &["y"]),
            item(0.7, "c", &["z"]),
        ];
        assert_eq!(reorder(&items), vec![0, 1, 2]);
    }

    #[test]
    fn a_near_duplicate_gives_way_to_a_different_piece() {
        let items = [
            item(0.90, "a", &["rate", "limit", "check"]),
            item(0.88, "a", &["rate", "limit", "check"]),
            item(0.80, "b", &["session", "renew"]),
        ];
        assert_eq!(reorder(&items), vec![0, 2, 1]);
    }

    #[test]
    fn a_large_relevance_gap_outweighs_the_similarity_penalty() {
        let items = [
            item(0.9, "a", &["p", "q"]),
            item(0.8, "a", &["p", "q"]),
            item(0.2, "b", &["z"]),
        ];
        assert_eq!(reorder(&items), vec![0, 1, 2]);
    }

    #[test]
    fn family_members_do_not_penalise_each_other() {
        let mut items = [
            item(0.9, "svc", &["execute", "request"]),
            item(0.85, "svc", &["execute", "request"]),
            item(0.8, "other", &["unrelated"]),
        ];
        items[0].family = Some(0);
        items[1].family = Some(0);
        assert_eq!(reorder(&items), vec![0, 1, 2]);
    }

    #[test]
    fn empty_and_zero_relevance_inputs_are_safe() {
        assert!(reorder(&[]).is_empty());
        let items = [item(0.0, "a", &[]), item(0.0, "b", &[])];
        assert_eq!(reorder(&items), vec![0, 1]);
    }
}
