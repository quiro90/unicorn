//! Ruteo de consulta: decide si una consulta parece un identificador (vía de
//! símbolo exacto) o lenguaje natural (vía `text`).
use crate::model::Mode;
use crate::tokenize::is_stopword;

/// Una consulta con más palabras que esto ya describe un concepto, no un nombre.
const MAX_IDENTIFIER_WORDS: usize = 3;

/// Palabras de la consulta sin puntuación en los extremos.
fn words(text: &str) -> Vec<&str> {
    text.split_whitespace().map(trim_punctuation).collect()
}

/// Palabras de la consulta con forma de identificador (candidatas a nombre exacto).
pub fn identifier_words(text: &str) -> Vec<&str> {
    words(text)
        .into_iter()
        .filter(|w| has_identifier_shape(w))
        .collect()
}

/// Vía preferida para una consulta sin `--mode` explícito: `Symbol` si son 1–3
/// palabras, alguna con forma de identificador y ninguna stopword; si no, `Text`.
pub fn preferred_mode(text: &str) -> Mode {
    let words = words(text);
    let short = (1..=MAX_IDENTIFIER_WORDS).contains(&words.len());
    let identifier = words.iter().any(|w| has_identifier_shape(w));
    let prose = words.iter().any(|w| is_stopword(&w.to_lowercase()));
    if short && identifier && !prose {
        Mode::Symbol
    } else {
        Mode::Text
    }
}

/// Quita la puntuación de los extremos (`"foo,"`, `"(bar)"`), conservando `_`.
fn trim_punctuation(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric() && c != '_')
}

/// `snake_case`, ruta con `.` o `::`, o `camelCase`/`PascalCase` compuesto.
fn has_identifier_shape(word: &str) -> bool {
    word.contains(['_', '.']) || word.contains("::") || has_case_boundary(word)
}

/// Hay un cambio minúscula→MAYÚSCULA (`setOpacity`) o una sigla seguida de
/// palabra (`HTTPServer`).
fn has_case_boundary(word: &str) -> bool {
    let chars: Vec<char> = word.chars().collect();
    chars
        .windows(3)
        .any(|w| w[0].is_uppercase() && w[1].is_uppercase() && w[2].is_lowercase())
        || chars
            .windows(2)
            .any(|w| w[0].is_lowercase() && w[1].is_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_route_to_symbol() {
        for q in [
            "setOpacity",
            "SetOpacity",
            "set_opacity",
            "Layer.setOpacity",
            "Layer::set_opacity",
            "HTTPServer",
            "Layer setOpacity",
            "build_context max_tokens limit",
            "`setOpacity`,",
        ] {
            assert_eq!(preferred_mode(q), Mode::Symbol, "{q}");
        }
    }

    #[test]
    fn natural_language_routes_to_text() {
        for q in [
            "opacity",
            "Layer",
            "layer opacity rendering",
            "what is setOpacity",
            "setOpacity in the layer",
            "RateLimitHelper CheckRateLimit failed login",
            "a b c setOpacity",
            "",
        ] {
            assert_eq!(preferred_mode(q), Mode::Text, "{q}");
        }
    }

    #[test]
    fn identifier_words_are_the_identifier_shaped_ones() {
        let q = "RateLimitHelper CheckRateLimit failed login `set_opacity`, Layer.new";
        assert_eq!(
            identifier_words(q),
            [
                "RateLimitHelper",
                "CheckRateLimit",
                "set_opacity",
                "Layer.new"
            ]
        );
        assert!(identifier_words("how does the layer work").is_empty());
    }

    #[test]
    fn trailing_dot_of_a_sentence_is_not_a_path() {
        assert_eq!(preferred_mode("opacity."), Mode::Text);
    }
}
