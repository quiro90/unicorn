//! Ruido de una página: avisos de relleno, listas de enlaces y etiquetas sueltas.
use super::{Block, Kind};
use crate::run::fold;
use crate::tokenize::tokenize;

/// Frases de relleno de una página (en minúsculas): un bloque corto que las tiene es ruido.
const BOILERPLATE: [&str; 28] = [
    "cookie",
    "consent",
    "accept all",
    "privacy policy",
    "terms of service",
    "terms of use",
    "all rights reserved",
    "©",
    "subscribe",
    "newsletter",
    "sign up",
    "sign in",
    "log in",
    "share on",
    "share this",
    "follow us",
    "skip to content",
    "advertisement",
    "aceptar",
    "suscrib",
    "política de privacidad",
    "derechos reservados",
    // notas de enlace de Wikipedia y de la documentación: apuntan a otra página
    "see also:",
    "main article:",
    "further information:",
    "véase también:",
    "artículo principal:",
    "más información:",
];
/// Secciones de referencias (en minúsculas): citas, enlaces y bibliografía, no contenido.
const REFERENCE_SECTIONS: [&str; 15] = [
    "references",
    "see also",
    "external links",
    "further reading",
    "notes",
    "bibliography",
    "citations",
    "footnotes",
    "sources",
    "referencias",
    "véase también",
    "enlaces externos",
    "bibliografía",
    "notas",
    "lecturas adicionales",
];
/// Palabras de un bloque corto (los avisos de relleno lo son).
const SHORT_BLOCK: usize = 40;
/// Un párrafo de hasta estas palabras es una etiqueta.
const LABEL_WORDS: usize = 2;

/// Ruido de la página: un bloque corto de relleno (cookies, suscripción, derechos), una nota
/// de enlace, una etiqueta suelta, lo que está en una sección de referencias, o una lista de
/// enlaces sueltos (6 o más elementos de hasta 3 palabras); estas dos últimas, salvo que nombren
/// la pregunta.
pub(super) fn is_noise(b: &Block, terms: &[String]) -> bool {
    // sin espacios (japonés, chino) las palabras salen del segmentador: un párrafo entero no es
    // una etiqueta de una palabra
    let words = if crate::tokenize::has_unspaced(&b.text) {
        tokenize(&b.text).len()
    } else {
        b.text.split_whitespace().count()
    };
    let names_the_question = || {
        let toks = tokenize(&fold(&b.text));
        terms.iter().any(|t| toks.contains(t))
    };
    let in_references = b.path.iter().any(|h| {
        let h = h.trim().to_lowercase();
        REFERENCE_SECTIONS.contains(&h.as_str())
    });
    if in_references && b.kind != Kind::Heading && !names_the_question() {
        return true;
    }
    let lower = b.text.to_lowercase();
    if matches!(b.kind, Kind::Paragraph | Kind::List)
        && words <= SHORT_BLOCK
        && BOILERPLATE.iter().any(|w| lower.contains(w))
    {
        return true;
    }
    // una etiqueta suelta ("Python" sobre una pestaña de código, "Output"): no es contenido
    if b.kind == Kind::Paragraph
        && words <= LABEL_WORDS
        && !b.text.chars().any(|c| c.is_ascii_digit())
    {
        return true;
    }
    if b.kind != Kind::List {
        return false;
    }
    let items: Vec<&str> = b.text.lines().filter(|l| !l.trim().is_empty()).collect();
    let link_list = items.len() >= 6
        && items.iter().all(|l| {
            l.trim_start_matches([' ', '-', '*', '+'])
                .split_whitespace()
                .count()
                <= 3
        });
    link_list && !names_the_question()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(kind: Kind, text: &str, path: &[&str]) -> Block {
        Block {
            kind,
            text: text.into(),
            path: path.iter().map(|p| (*p).to_owned()).collect(),
            anchor: None,
        }
    }

    #[test]
    fn references_notes_and_labels_are_noise() {
        let terms = vec!["branch".to_owned()];
        let refs = block(
            Kind::List,
            "- Instruction processing\n- Concurrency",
            &["Page", "See also"],
        );
        assert!(is_noise(&refs, &terms));
        // salvo que nombre la pregunta
        let named = block(Kind::List, "- Branch predictor", &["Page", "See also"]);
        assert!(!is_noise(&named, &terms));
        let note = block(
            Kind::Paragraph,
            "See also: Speculative execution CPU vulnerabilities",
            &["Page", "Security"],
        );
        assert!(is_noise(&note, &terms));
        assert!(is_noise(
            &block(Kind::Paragraph, "Python", &["Page"]),
            &terms
        ));
        assert!(!is_noise(
            &block(
                Kind::Paragraph,
                "Branch prediction guesses the path.",
                &["Page"]
            ),
            &terms
        ));
    }

    #[test]
    fn an_unspaced_paragraph_is_not_a_label() {
        let ja = block(
            Kind::Paragraph,
            "冪等なリクエストにだけ再試行を有効にしてください。",
            &["Page", "Usage"],
        );
        assert!(!is_noise(&ja, &[]));
        // una etiqueta corta sigue siéndolo
        assert!(is_noise(&block(Kind::Paragraph, "出力", &["Page"]), &[]));
    }
}
