//! Puntuación de candidatos externos: BM25F sobre el título y la descripción.
//!
//! El IDF sale del lote de cada fuente y el score se normaliza de 0 a 1 contra el mejor
//! candidato, así que `high`/`medium`, `COVERAGE` y `LOW`/`CUT` funcionan como en local.
use std::collections::HashSet;

use super::SourceKind;
use crate::fuse::{Signal, rrf};
use crate::model::{Candidate, MEDIUM_SCORE, Query, Ranked, Relevance, Retrieved};
use crate::score::{B, K1, idf};
use crate::tokenize::{tokenize, unique_tokens};

/// Peso del título y de la descripción (referencia = 1).
const FIELD_WEIGHTS: [f32; 2] = [2.0, 1.0];

/// Tokens del título y de la descripción de un candidato.
type Fields = [Vec<String>; 2];

fn fields(c: &Candidate) -> Fields {
    [
        tokenize(c.symbol.as_deref().unwrap_or_default()),
        tokenize(&c.content),
    ]
}

/// Por término: aparece en el título o en la descripción.
pub(super) fn presence(terms: &[String], c: &Candidate) -> Vec<bool> {
    let fields = fields(c);
    terms
        .iter()
        .map(|t| fields.iter().any(|f| f.contains(t)))
        .collect()
}

/// BM25F de cada documento: la frecuencia de cada campo se normaliza por su longitud
/// media, se pondera y se satura.
fn bm25f(docs: &[Fields], terms: &[String]) -> Vec<f32> {
    let n = docs.len() as f32;
    let avg: [f32; 2] = std::array::from_fn(|f| {
        let total: usize = docs.iter().map(|d| d[f].len()).sum();
        (total as f32 / n).max(1.0)
    });
    let idfs: Vec<f32> = terms
        .iter()
        .map(|t| {
            let df = docs
                .iter()
                .filter(|d| d.iter().any(|f| f.contains(t)))
                .count();
            idf(n, df)
        })
        .collect();
    docs.iter()
        .map(|doc| {
            terms
                .iter()
                .zip(&idfs)
                .map(|(term, idf)| {
                    let weighted_tf: f32 = (0..2)
                        .map(|f| {
                            let tf = doc[f].iter().filter(|t| *t == term).count() as f32;
                            let norm = 1.0 - B + B * doc[f].len() as f32 / avg[f];
                            FIELD_WEIGHTS[f] * tf / norm
                        })
                        .sum();
                    idf * weighted_tf / (K1 + weighted_tf)
                })
                .sum()
        })
        .collect()
}

/// Posiciones de `scores` de mayor a menor (empate: el orden original).
fn order_by_score(scores: &[f32]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..scores.len()).collect();
    order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then(a.cmp(&b)));
    order
}

/// Candidatos de una fuente externa, puntuados y ordenados. El orden propio de un
/// servidor MCP entra como una señal más de RRF.
pub(super) fn rank(q: &Query, kind: SourceKind, found: Vec<Candidate>) -> Retrieved {
    if found.is_empty() {
        return Retrieved::default();
    }
    let terms = unique_tokens(&q.text);
    let docs: Vec<Fields> = found.iter().map(fields).collect();
    let raw = bm25f(&docs, &terms);
    let best = raw.iter().copied().fold(0.0, f32::max);

    let mut order = order_by_score(&raw);
    if kind == SourceKind::Mcp {
        let signals = [order, (0..found.len()).collect()].map(|ranking| Signal {
            ranking,
            weight: 1.0,
        });
        order = order_by_score(&rrf(found.len(), &signals));
    }

    let mut slots: Vec<Option<Candidate>> = found.into_iter().map(Some).collect();
    let ranked: Vec<Ranked> = order
        .into_iter()
        .filter_map(|i| {
            let candidate = slots[i].take()?;
            let score = if best > 0.0 { raw[i] / best } else { 0.0 };
            Some(Ranked {
                present: presence(&terms, &candidate),
                candidate,
                score,
                relevance: Relevance::from_score(score),
                via_family: false,
                boost: 0.0,
            })
        })
        .collect();
    let documents: HashSet<&str> = ranked.iter().map(|r| r.candidate.origin.path()).collect();
    Retrieved {
        files_found: documents.len(),
        low_confidence: !ranked.iter().any(|r| r.score >= MEDIUM_SCORE),
        terms,
        ranked,
        ..Retrieved::default()
    }
}
