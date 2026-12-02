//! Tokenizador de código: partes de `camelCase`/`PascalCase`/`snake_case`
//! más el identificador completo, en minúsculas.

const STOPWORDS: &[&str] = &[
    "the", "of", "and", "to", "in", "is", "it", "for", "on", "with", "as", "at", "by", "an", "or",
    "de", "la", "el", "en", "los", "las", "un", "una", "y", "que", "del", "por", "con", "para",
    "se", "es",
];

pub fn is_stopword(t: &str) -> bool {
    STOPWORDS.contains(&t)
}

/// Divide un identificador (`[alfanumérico_]+`) en partes camel/Pascal/snake; letras y
/// números van juntos (`bm25_k1` → bm25, k1).
pub fn split_identifier(ident: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for seg in ident.split('_').filter(|s| !s.is_empty()) {
        let chars: Vec<char> = seg.chars().collect();
        let mut cur = String::new();
        for (i, &c) in chars.iter().enumerate() {
            if i > 0 {
                let p = chars[i - 1];
                let next = chars.get(i + 1).copied();
                // letras y números quedan juntos: `bm25`, `k1`, `gpt2`, `int32`
                let boundary = (p.is_lowercase() && c.is_uppercase())
                    // HTTPServer -> HTTP | Server
                    || (p.is_uppercase()
                        && c.is_uppercase()
                        && next.is_some_and(|n| n.is_lowercase()));
                if boundary {
                    parts.push(std::mem::take(&mut cur));
                }
            }
            cur.push(c);
        }
        if !cur.is_empty() {
            parts.push(cur);
        }
    }
    parts.into_iter().map(|p| p.to_lowercase()).collect()
}

fn keep(t: &str) -> bool {
    t.chars().count() >= 2 && !is_stopword(t)
}

/// Tokens (con repeticiones, en orden de aparición) de un texto.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for ident in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if ident.is_empty() {
            continue;
        }
        let parts = split_identifier(ident);
        if parts.is_empty() {
            continue;
        }
        if parts.len() > 1 {
            let full = ident.to_lowercase();
            if keep(&full) {
                out.push(full);
            }
        }
        out.extend(parts.into_iter().filter(|p| keep(p)));
    }
    out
}

/// Tokens únicos preservando el orden.
pub fn unique_tokens(text: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    tokenize(text)
        .into_iter()
        .filter(|t| seen.insert(t.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_case() {
        assert_eq!(tokenize("setOpacity"), ["setopacity", "set", "opacity"]);
    }

    #[test]
    fn snake_case() {
        assert_eq!(
            tokenize("layer_opacity"),
            ["layer_opacity", "layer", "opacity"]
        );
    }

    #[test]
    fn acronym_and_digits() {
        // letras y números van juntos
        assert_eq!(tokenize("HTTPServer2"), ["httpserver2", "http", "server2"]);
        assert_eq!(tokenize("bm25_k1"), ["bm25_k1", "bm25", "k1"]);
    }

    #[test]
    fn stopwords_and_short() {
        assert_eq!(tokenize("the a layer de x"), ["layer"]);
    }

    #[test]
    fn plain_word_single_token() {
        assert_eq!(tokenize("Layer"), ["layer"]);
    }
}
