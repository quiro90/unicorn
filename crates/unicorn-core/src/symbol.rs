//! Partes de un símbolo cualificado (`Clase.metodo`, `Tipo::fn`) e identificadores de un texto.
use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

static IDENT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").unwrap());

/// Identificadores distintos de un texto.
pub fn identifiers(text: &str) -> HashSet<&str> {
    IDENT_RE.find_iter(text).map(|m| m.as_str()).collect()
}

/// Nombre corto: lo que sigue al último separador (`Clase.metodo` -> `metodo`).
pub fn short_name(symbol: &str) -> &str {
    let after_path = symbol.rsplit("::").next().unwrap_or(symbol);
    after_path.rsplit('.').next().unwrap_or(after_path)
}

/// Contenedor: lo que precede al nombre corto, sin el separador (vacío si no hay).
pub fn container(symbol: &str) -> &str {
    let head = &symbol[..symbol.len() - short_name(symbol).len()];
    head.trim_end_matches([':', '.'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_name_is_the_last_segment() {
        assert_eq!(short_name("Layer::set_opacity"), "set_opacity");
        assert_eq!(short_name("Layer.setOpacity"), "setOpacity");
        assert_eq!(short_name("free_fn"), "free_fn");
    }

    #[test]
    fn identifiers_are_distinct_words() {
        let ids = identifiers("foo(bar_baz, foo) + 3x");
        assert_eq!(ids, HashSet::from(["foo", "bar_baz", "x"]));
    }

    #[test]
    fn container_is_everything_before_the_short_name() {
        assert_eq!(container("a::Layer::set_opacity"), "a::Layer");
        assert_eq!(container("Layer.setOpacity"), "Layer");
        assert_eq!(container("free_fn"), "");
    }
}
