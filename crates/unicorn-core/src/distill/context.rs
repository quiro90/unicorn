//! Dependencias de contexto: lo que un bloque elegido necesita para entenderse aunque no
//! nombre la pregunta. Reglas fijas, sin modelo; siempre texto original (oraciones enteras).
//!
//! - Un bloque que empieza refiriéndose a lo anterior ("This…", "Sin embargo…") trae la última
//!   oración del bloque anterior.
//! - Una sigla que el bloque usa y no define trae la oración de la página que la define.
//! - Un bloque de código trae la última oración del párrafo que lo presenta.
//!
//! Las tablas van enteras (con su encabezado) y un párrafo recortado conserva las oraciones
//! vecinas de cada una elegida: esas dependencias ya se cumplen al cortar.
use std::sync::LazyLock;

use regex::Regex;

use super::text::sentences;
use super::{Block, Kind};

/// Comienzos que se refieren a lo anterior (en minúsculas).
const ANAPHORA: [&str; 22] = [
    "this ",
    "these ",
    "that ",
    "those ",
    "it ",
    "they ",
    "such ",
    "however",
    "therefore",
    "thus",
    "also",
    "then ",
    "esto ",
    "este ",
    "esta ",
    "estos ",
    "estas ",
    "eso ",
    "sin embargo",
    "además",
    "por eso",
    "entonces",
];
/// Siglas por bloque que se buscan definir (más es ruido).
const MAX_DEFINITIONS: usize = 2;

/// Sigla: 2 a 6 mayúsculas (`HTTP`, `CPU`) o dos mayúsculas y unas minúsculas (`ETag`); no
/// una palabra en camello como `JavaScript`.
static ACRONYM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:[A-Z]{2,6}|[A-Z]{2}[a-z]{1,3})\b").expect("regex"));

/// Una oración de contexto para el bloque `i`: (bloque de donde sale, oración).
pub(super) fn direct(all: &[Block], i: usize) -> Option<(usize, String)> {
    let b = &all[i];
    let previous = i
        .checked_sub(1)
        .filter(|&p| all[p].path == b.path && all[p].kind == Kind::Paragraph);
    if let Some(p) = previous {
        let first = b.text.trim_start_matches("… ").to_lowercase();
        let refers_back =
            b.kind == Kind::Paragraph && ANAPHORA.iter().any(|a| first.starts_with(a));
        if (refers_back || b.kind == Kind::Code)
            && let Some(last) = sentences(&all[p].text).last()
        {
            return Some((p, (*last).to_owned()));
        }
    }
    None
}

pub(super) fn definitions(all: &[Block], i: usize) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    for acronym in undefined_acronyms(&all[i].text)
        .into_iter()
        .take(MAX_DEFINITIONS)
    {
        if let Some(def) = definition(all, &acronym)
            && def.0 != i
            && !out.iter().any(|o| o.0 == def.0)
        {
            out.push(def);
        }
    }
    out
}

/// Siglas que aparecen en `text` sin su definición.
fn undefined_acronyms(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for m in ACRONYM.find_iter(text) {
        let a = m.as_str().to_owned();
        if !out.contains(&a) && !defines(text, &a) {
            out.push(a);
        }
    }
    out
}

/// La primera oración de la página que define `acronym`: `(HTTP)`, `HTTP (…)` o `HTTP is/es…`.
fn definition(all: &[Block], acronym: &str) -> Option<(usize, String)> {
    all.iter().enumerate().find_map(|(i, b)| {
        if !matches!(b.kind, Kind::Paragraph | Kind::List) {
            return None;
        }
        sentences(&b.text)
            .into_iter()
            .find(|s| defines(s, acronym))
            .map(|s| (i, s.to_owned()))
    })
}

fn defines(text: &str, acronym: &str) -> bool {
    let a = regex::escape(acronym);
    let pattern =
        format!(r"\({a}\)|\b{a} \(|\b{a},? (is|are|stands for|means|refers to|es|son|significa)\b");
    Regex::new(&pattern).is_ok_and(|re| re.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(kind: Kind, text: &str, section: &str) -> Block {
        Block {
            kind,
            text: text.into(),
            path: vec![section.into()],
            anchor: None,
        }
    }

    #[test]
    fn a_block_that_refers_back_brings_the_previous_sentence() {
        let all = [
            block(
                Kind::Paragraph,
                "Caches store responses. A shared cache serves many users.",
                "A",
            ),
            block(
                Kind::Paragraph,
                "This makes private data risky to store.",
                "A",
            ),
        ];
        assert_eq!(
            direct(&all, 1),
            Some((0, "A shared cache serves many users.".to_owned()))
        );
        // en otra sección, no
        let mut other = all.clone();
        other[1].path = vec!["B".into()];
        assert!(direct(&other, 1).is_none());
    }

    #[test]
    fn an_acronym_brings_its_definition_and_code_its_introduction() {
        let all = [
            block(
                Kind::Paragraph,
                "The entity tag (ETag) identifies a version. More text.",
                "A",
            ),
            block(
                Kind::Paragraph,
                "Send the ETag back to revalidate. Use this request:",
                "B",
            ),
            block(Kind::Code, "```\nIf-None-Match: \"33a64df5\"\n```", "B"),
        ];
        assert_eq!(
            definitions(&all, 1),
            [(0, "The entity tag (ETag) identifies a version.".to_owned())]
        );
        assert_eq!(direct(&all, 2), Some((1, "Use this request:".to_owned())));
    }
}
