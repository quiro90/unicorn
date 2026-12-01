//! Sugerencias `TRY:` para una búsqueda floja: nombres reales del código, tomados de los
//! candidatos, que se parecen a los términos de la consulta. No interpreta nada: compara partes
//! de identificadores (`camelCase`/`snake_case`) con los términos y sus sinónimos, para que el
//! agente reformule con el vocabulario del repositorio en vez de adivinarlo.
use std::collections::HashMap;

use crate::model::Ranked;
use crate::symbol::{identifiers, short_name};
use crate::tokenize::{is_stopword, split_identifier};

/// Máximo de nombres sugeridos.
const MAX_SUGGESTIONS: usize = 5;
/// Candidatos (en orden de score) de los que se toman nombres.
const POOL: usize = 30;
/// Largo mínimo de un término o de una parte para comparar por prefijo (`autosave` ~ `Autosaver`).
const MIN_PREFIX: usize = 4;

/// Hasta `MAX_SUGGESTIONS` identificadores de los candidatos parecidos a `terms` o `expanded`,
/// del más al menos frecuente entre los candidatos (empate: el que aparece primero). Se omiten
/// los que ya son un término de la consulta.
pub fn suggestions(terms: &[String], expanded: &[String], ranked: &[Ranked]) -> Vec<String> {
    let wanted: Vec<String> = terms
        .iter()
        .chain(expanded)
        .map(|t| t.to_lowercase())
        .filter(|t| t.chars().count() >= 3 && !is_stopword(t))
        .collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    // nombre -> (candidatos que lo contienen, orden de aparición)
    let mut seen: HashMap<String, (usize, usize)> = HashMap::new();
    for rk in ranked.iter().take(POOL) {
        let c = &rk.candidate;
        // el símbolo de una sección Markdown es un título, no un nombre del código
        let symbol = c
            .symbol
            .as_deref()
            .filter(|_| c.kind.as_deref() != Some("section"))
            .map(short_name)
            .filter(|n| !n.contains(char::is_whitespace));
        let mut names: Vec<&str> = identifiers(&c.content)
            .into_iter()
            .filter(|id| looks_like_code(id))
            .collect();
        names.extend(symbol);
        names.sort_unstable();
        names.dedup();
        for name in names {
            let lower = name.to_lowercase();
            if wanted.contains(&lower) || !resembles(name, &wanted) {
                continue;
            }
            let order = seen.len();
            seen.entry(name.to_owned()).or_insert((0, order)).0 += 1;
        }
    }
    let mut ranked_names: Vec<(String, (usize, usize))> = seen.into_iter().collect();
    ranked_names.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.1.1.cmp(&b.1.1)));
    ranked_names
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|(name, _)| name)
        .collect()
}

/// Identificador de código, no una palabra suelta de prosa: `snake_case` o `camelCase`.
fn looks_like_code(id: &str) -> bool {
    id.chars().count() >= MIN_PREFIX
        && (id.contains('_')
            || id
                .chars()
                .zip(id.chars().skip(1))
                .any(|(a, b)| a.is_lowercase() && b.is_uppercase()))
}

/// Alguna parte del identificador es un término o comparte prefijo largo con él.
fn resembles(name: &str, wanted: &[String]) -> bool {
    split_identifier(name).iter().any(|part| {
        let part = part.to_lowercase();
        wanted.iter().any(|w| {
            part == *w
                || (part.len() >= MIN_PREFIX
                    && w.len() >= MIN_PREFIX
                    && (part.starts_with(w.as_str()) || w.starts_with(part.as_str())))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Candidate, Origin, Relevance};

    fn rk(symbol: &str, content: &str) -> Ranked {
        Ranked {
            candidate: Candidate {
                origin: Origin::local("a.dart", 1, 3),
                content: content.into(),
                symbol: Some(symbol.into()),
                kind: None,
                matches: vec![],
                signature: None,
                name_match: false,
                decl_line: 1,
                members: vec![],
            },
            score: 0.3,
            relevance: Relevance::from_score(0.3),
            present: vec![],
            via_family: false,
            boost: 0.0,
        }
    }

    #[test]
    fn suggests_code_names_that_resemble_the_terms() {
        let ranked = vec![
            rk(
                "EditorController.save",
                "_autosaver.touch(); final maxDelay = x;",
            ),
            rk("Autosaver", "static const debounce = 5; _debounceTimer"),
        ];
        let got = suggestions(&["autosave".into(), "delay".into()], &[], &ranked);
        assert_eq!(got, ["_autosaver", "maxDelay", "Autosaver"]);
    }

    #[test]
    fn skips_prose_words_and_names_equal_to_a_term() {
        let ranked = vec![rk("notes", "the autosave runs; autosave_thing")];
        let got = suggestions(&["autosave".into()], &[], &ranked);
        assert_eq!(got, ["autosave_thing"]);
        assert!(suggestions(&["of".into()], &[], &ranked).is_empty());
    }

    #[test]
    fn synonyms_also_count() {
        let ranked = vec![rk("Store", "void persistNow() {}")];
        let got = suggestions(&["guardar".into()], &["persist".into()], &ranked);
        assert_eq!(got, ["persistNow"]);
    }
}
