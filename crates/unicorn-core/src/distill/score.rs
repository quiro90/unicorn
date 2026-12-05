//! Puntaje léxico de cada bloque contra la pregunta: BM25, proximidad y cobertura.
use std::collections::HashSet;

use super::{Block, Kind};
use crate::tokenize::fold;
use crate::tokenize::tokenize;

const K1: f32 = 1.2;
const B: f32 = 0.75;
/// Peso del bono de proximidad frente a BM25.
const PROXIMITY: f32 = 0.5;

pub(super) fn block_tokens(b: &Block) -> Vec<String> {
    let mut text = fold(&b.text);
    // el encabezado da contexto a la prosa; una tabla o un bloque de código vale por sí mismo
    if let (Some(h), Kind::Paragraph | Kind::List) = (b.heading(), b.kind) {
        text.push(' ');
        text.push_str(&fold(h));
    }
    tokenize(&text)
}

/// Ventana más corta (en tokens) que contiene a todos los términos presentes del bloque.
fn min_window(tokens: &[String], terms: &[String]) -> Option<usize> {
    let present: Vec<&String> = terms.iter().filter(|t| tokens.contains(t)).collect();
    if present.len() < 2 {
        return None;
    }
    let mut best = usize::MAX;
    for start in 0..tokens.len() {
        if !present.contains(&&tokens[start]) {
            continue;
        }
        let mut seen: HashSet<&String> = HashSet::new();
        for (end, tok) in tokens.iter().enumerate().skip(start) {
            if present.contains(&tok) {
                seen.insert(tok);
                if seen.len() == present.len() {
                    best = best.min(end - start + 1);
                    break;
                }
            }
        }
    }
    (best != usize::MAX).then_some(best)
}

/// Puntaje de cada bloque contra `terms` (0 si no tiene ninguno). `docs` son los tokens de cada
/// bloque ([`block_tokens`]).
pub(super) fn scores(blocks: &[Block], docs: &[Vec<String>], terms: &[String]) -> Vec<f32> {
    let n = docs.len().max(1) as f32;
    let avg = docs.iter().map(Vec::len).sum::<usize>() as f32 / n;
    let idf: Vec<f32> = terms
        .iter()
        .map(|t| {
            let df = docs.iter().filter(|d| d.contains(t)).count() as f32;
            (1.0 + (n - df + 0.5) / (df + 0.5)).ln()
        })
        .collect();
    docs.iter()
        .zip(blocks)
        .map(|(d, b)| {
            if b.kind == Kind::Heading {
                return 0.0;
            }
            let len = d.len() as f32;
            let mut s = 0.0;
            for (t, idf) in terms.iter().zip(&idf) {
                let tf = d.iter().filter(|x| *x == t).count() as f32;
                if tf > 0.0 {
                    s += idf * tf * (K1 + 1.0) / (tf + K1 * (1.0 - B + B * len / avg.max(1.0)));
                }
            }
            if let Some(w) = min_window(d, terms) {
                s += PROXIMITY * s / (1.0 + w as f32 / 8.0);
            }
            // cobertura: un bloque corto con la mitad de los términos no le gana a uno que los
            // tiene todos (BM25 premia lo corto)
            let present = terms.iter().filter(|t| d.contains(t)).count() as f32;
            s * present / terms.len().max(1) as f32
        })
        .collect()
}

pub(super) fn overlap(a: &[String], b: &[String]) -> f32 {
    let a: HashSet<&String> = a.iter().collect();
    let b: HashSet<&String> = b.iter().collect();
    let inter = a.intersection(&b).count() as f32;
    inter / a.len().min(b.len()).max(1) as f32
}
