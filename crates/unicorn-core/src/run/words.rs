//! Qué busca la IA: los términos del patrón, `--words` y `--weight`, normalizados como el
//! tokenizador (minúsculas, sin acentos, identificadores partidos).
use crate::tokenize::{is_stopword, split_identifier};

/// Minúsculas y sin acentos (`Búsqueda` → `busqueda`).
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Palabras normalizadas de una lista (`pageBytes` → page, bytes), sin repetir.
pub fn normalize(words: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in words {
        let raw = w.split(|c: char| !c.is_alphanumeric() && c != '_');
        for t in raw.flat_map(split_identifier) {
            let t = fold(&t);
            if t.chars().count() >= 2 && !is_stopword(&t) && !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out
}

/// `--weight`: un término con `/` o comodines es una zona (ruta); si no, una palabra.
pub fn is_zone(term: &str) -> bool {
    term.contains(['/', '\\', '*', '?'])
}

/// Palabras literales de un patrón regex: sin escapes de clase (`\b`, `\w`), sin clases
/// `[...]` ni cuantificadores. `fn .*(combine|score)` → fn, combine, score.
pub fn pattern_words(pattern: &str) -> Vec<String> {
    let mut cleaned = String::new();
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                // `\b`, `\w`, `\d`, `\s`… son clases; `\.` o `\(` son literales sin valor
                chars.next();
                cleaned.push(' ');
            }
            '[' => {
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                }
                cleaned.push(' ');
            }
            '{' => {
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                }
                cleaned.push(' ');
            }
            c if c.is_alphanumeric() || c == '_' => cleaned.push(c),
            _ => cleaned.push(' '),
        }
    }
    let mut out = vec![];
    for raw in cleaned.split_whitespace() {
        if raw.chars().count() < 2 {
            continue;
        }
        let folded = fold(raw.trim_matches('_'));
        if folded.chars().count() >= 2 && !out.contains(&folded) && !is_stopword(&folded) {
            out.push(folded);
        }
    }
    out
}

/// El patrón pide código: regex o un identificador (`snake_case`, `CamelCase`, `::`, `(`).
pub fn wants_code(pattern: &str) -> bool {
    let meta = pattern.contains(['(', ')', '|', '*', '+', '?', '\\', '[', '^', '$'])
        || pattern.contains("::")
        || pattern.contains(".*");
    let ident = pattern
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| {
            w.contains('_') && w.len() > 2
                || (w.chars().next().is_some_and(char::is_uppercase)
                    && w.chars().skip(1).any(char::is_uppercase)
                    && w.chars().any(char::is_lowercase))
                || (w.chars().any(char::is_lowercase) && w.chars().skip(1).any(char::is_uppercase))
        });
    meta || ident
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_ignore_case_and_accents() {
        assert_eq!(
            normalize(&["Búsqueda".into(), "pageBytes".into()]),
            ["busqueda", "page", "bytes"]
        );
    }

    #[test]
    fn literal_words_of_a_regex() {
        assert_eq!(
            pattern_words(r"fn .*(combine|score)\b"),
            ["fn", "combine", "score"]
        );
        assert_eq!(
            pattern_words(r"MAX_.*(SIZE|BYTES)"),
            ["max", "size", "bytes"]
        );
        assert_eq!(pattern_words(r"bm25_k1|[A-Z]{2}"), ["bm25_k1"]);
    }

    #[test]
    fn code_queries() {
        assert!(wants_code("fn combine("));
        assert!(!wants_code("combine score"));
        assert!(wants_code("context_weight"));
        assert!(wants_code("HighScore"));
        assert!(wants_code("a|b"));
    }

    #[test]
    fn zones_and_words() {
        assert!(is_zone("src/") && is_zone("*.rs") && !is_zone("decode"));
    }
}
