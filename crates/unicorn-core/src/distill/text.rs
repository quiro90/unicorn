//! Oraciones de un párrafo: partir, recortar a las que nombran la pregunta y tomar el comienzo.
use crate::run::fold;
use crate::tokenize::tokenize;
use crate::tokens::estimate_tokens;

/// Un párrafo con más oraciones que esto se recorta a las que nombran la pregunta.
const FOCUS_SENTENCES: usize = 3;

/// Oraciones de un párrafo: corta tras `.`, `?` o `!` seguidos de espacio y mayúscula, dígito
/// o comilla (no tras abreviaturas en minúscula como "e.g. the").
pub fn sentences(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for w in chars.windows(3) {
        let [(_, end), (_, space), (next_at, next)] = [w[0], w[1], w[2]];
        if matches!(end, '.' | '?' | '!')
            && space.is_whitespace()
            && (next.is_uppercase()
                || next.is_ascii_digit()
                || matches!(next, '"' | '\'' | '¿' | '¡'))
        {
            let s = text[start..next_at].trim();
            if !s.is_empty() {
                out.push(s);
            }
            start = next_at;
        }
    }
    let rest = text[start..].trim();
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

/// Un párrafo largo reducido a las oraciones que nombran la pregunta y sus vecinas (contexto);
/// los saltos se marcan con `…`. Sin ninguna oración con la pregunta, queda entero.
pub(super) fn focus(text: &str, terms: &[String]) -> String {
    let all = sentences(text);
    if all.len() <= FOCUS_SENTENCES || terms.is_empty() {
        return text.to_owned();
    }
    let hits: Vec<usize> = all
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            let toks = tokenize(&fold(s));
            terms.iter().any(|t| toks.contains(t))
        })
        .map(|(i, _)| i)
        .collect();
    if hits.is_empty() {
        return text.to_owned();
    }
    let keep: Vec<bool> = (0..all.len())
        .map(|i| hits.iter().any(|&h| i + 1 >= h && i <= h + 1))
        .collect();
    let mut out = String::new();
    for (i, s) in all.iter().enumerate() {
        if keep[i] {
            if !out.is_empty() {
                out.push(' ');
            }
            if i > 0 && !keep[i - 1] {
                out.push_str("… ");
            }
            out.push_str(s);
        }
    }
    if keep.last() == Some(&false) {
        out.push_str(" …");
    }
    out
}

/// Oraciones agrupadas en trozos de hasta `limit` tokens (una oración más larga va sola).
pub(super) fn chunks(text: &str, limit: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut current = String::new();
    for s in sentences(text) {
        if !current.is_empty() && estimate_tokens(&current) + estimate_tokens(s) > limit {
            out.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(s);
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Las primeras `n` oraciones de un párrafo (con `…` si había más).
pub(super) fn lead(text: &str, n: usize) -> String {
    let all = sentences(text);
    if all.len() <= n {
        return text.to_owned();
    }
    format!("{} …", all[..n].join(" "))
}
