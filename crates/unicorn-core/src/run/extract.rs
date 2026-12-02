//! Extractos de una página sin LLM: se corta en bloques (párrafos, listas, tablas y código
//! enteros), cada bloque se puntúa contra la pregunta con BM25 y la proximidad de los términos,
//! MMR evita repetir, y los elegidos van en su orden original hasta el tope.
use std::collections::HashSet;

use super::words::fold;
use crate::tokenize::{is_stopword, tokenize};
use crate::tokens::estimate_tokens;

const K1: f32 = 1.2;
const B: f32 = 0.75;
/// Peso del bono de proximidad frente a BM25.
const PROXIMITY: f32 = 0.5;
/// Dos bloques con más solapamiento de tokens que esto son el mismo contenido.
const DUPLICATE: f32 = 0.8;
/// Bloques que pasan por el motor semántico (los mejores léxicos y después en orden).
const SEMANTIC_BLOCKS: usize = 60;
/// Peso de la similitud alta frente al mejor puntaje léxico de la página.
const SEMANTIC_WEIGHT: f32 = 0.5;

/// Qué es un bloque (las tablas, listas y código van enteros).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Paragraph,
    List,
    Table,
    Code,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub kind: Kind,
    pub text: String,
    /// Encabezado de la sección donde está el bloque.
    pub heading: Option<String>,
}

/// Corta Markdown en bloques.
pub fn blocks(markdown: &str) -> Vec<Block> {
    let mut out: Vec<Block> = vec![];
    let mut heading: Option<String> = None;
    let mut lines = markdown.lines().peekable();
    let mut para: Vec<&str> = vec![];
    let flush = |para: &mut Vec<&str>, out: &mut Vec<Block>, heading: &Option<String>| {
        if para.is_empty() {
            return;
        }
        let first = para[0].trim_start();
        let kind = if first.starts_with('|') {
            Kind::Table
        } else if first.starts_with(['-', '*', '+'])
            || first
                .split_once(". ")
                .is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
        {
            Kind::List
        } else {
            Kind::Paragraph
        };
        out.push(Block {
            kind,
            text: para.join("\n"),
            heading: heading.clone(),
        });
        para.clear();
    };
    while let Some(line) = lines.next() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            flush(&mut para, &mut out, &heading);
            let fence = &t[..3];
            let mut code = vec![line];
            for l in lines.by_ref() {
                code.push(l);
                if l.trim_start().starts_with(fence) {
                    break;
                }
            }
            out.push(Block {
                kind: Kind::Code,
                text: code.join("\n"),
                heading: heading.clone(),
            });
            continue;
        }
        if t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') {
            flush(&mut para, &mut out, &heading);
            heading = Some(t.trim_start_matches('#').trim().to_owned());
            out.push(Block {
                kind: Kind::Heading,
                text: t.to_owned(),
                heading: heading.clone(),
            });
            continue;
        }
        if t.is_empty() {
            flush(&mut para, &mut out, &heading);
            continue;
        }
        para.push(line);
    }
    flush(&mut para, &mut out, &heading);
    out
}

/// Términos de la pregunta, sin palabras vacías.
pub fn question_terms(question: &str) -> Vec<String> {
    let mut out = vec![];
    for t in tokenize(&fold(question)) {
        if t.chars().count() >= 2 && !is_stopword(&t) && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

fn block_tokens(b: &Block) -> Vec<String> {
    let mut text = fold(&b.text);
    // el encabezado da contexto a la prosa; una tabla o un bloque de código vale por sí mismo
    if let (Some(h), Kind::Paragraph | Kind::List) = (&b.heading, b.kind) {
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

/// Puntaje de cada bloque contra `terms` (0 si no tiene ninguno).
pub fn scores(blocks: &[Block], terms: &[String]) -> Vec<f32> {
    let docs: Vec<Vec<String>> = blocks.iter().map(block_tokens).collect();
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

fn overlap(a: &[String], b: &[String]) -> f32 {
    let a: HashSet<&String> = a.iter().collect();
    let b: HashSet<&String> = b.iter().collect();
    let inter = a.intersection(&b).count() as f32;
    inter / a.len().min(b.len()).max(1) as f32
}

/// Lo elegido de una página y lo que quedó afuera.
#[derive(Debug, Default, Clone)]
pub struct Picked {
    /// Bloques elegidos, en su orden original.
    pub text: Vec<String>,
    pub tables_left: usize,
    pub code_left: usize,
    /// Encabezados de las secciones que no entraron.
    pub other_sections: Vec<String>,
    /// El mejor bloque tenía al menos la mitad de los términos.
    pub answered: bool,
}

/// Sin motor semántico: solo la señal léxica.
#[cfg(test)]
pub fn pick(markdown: &str, terms: &[String], max_tokens: usize) -> Picked {
    pick_with(markdown, terms, max_tokens, |_| None)
}

/// Bloques de `markdown` que responden a `terms`, hasta `max_tokens`; sin términos, el
/// principio de la página. `similar` recibe los textos y devuelve su similitud semántica con la
/// pregunta (o `None` sin motor): un bloque de similitud alta entra aunque no comparta palabras.
pub fn pick_with(
    markdown: &str,
    terms: &[String],
    max_tokens: usize,
    similar: impl FnOnce(&[String]) -> Option<Vec<Option<f32>>>,
) -> Picked {
    // un párrafo más largo que un tercio del tope se parte en sus líneas: si no, nunca entra
    let limit = (max_tokens / 3).max(40);
    let all: Vec<Block> = blocks(markdown)
        .into_iter()
        .flat_map(|b| {
            if b.kind == Kind::Paragraph && estimate_tokens(&b.text) > limit {
                b.text
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .map(|l| Block {
                        kind: Kind::Paragraph,
                        text: l.to_owned(),
                        heading: b.heading.clone(),
                    })
                    .collect()
            } else {
                vec![b]
            }
        })
        .collect();
    let mut s = scores(&all, terms);
    if !terms.is_empty() {
        let mut candidates: Vec<usize> = (0..all.len())
            .filter(|&i| all[i].kind != Kind::Heading)
            .collect();
        candidates.sort_by(|&a, &b| s[b].total_cmp(&s[a]).then(a.cmp(&b)));
        candidates.truncate(SEMANTIC_BLOCKS);
        let texts: Vec<String> = candidates.iter().map(|&i| all[i].text.clone()).collect();
        if let Some(sims) = (!texts.is_empty()).then(|| similar(&texts)).flatten() {
            let top = s.iter().copied().fold(0.0f32, f32::max).max(1.0);
            for (&i, sim) in candidates.iter().zip(sims) {
                if let Some(sim) = sim.filter(|v| *v >= crate::neural::HIGH_SIMILARITY) {
                    s[i] += top * SEMANTIC_WEIGHT * sim;
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..all.len()).collect();
    if !terms.is_empty() {
        order.retain(|&i| s[i] > 0.0);
        order.sort_by(|&a, &b| s[b].total_cmp(&s[a]).then(a.cmp(&b)));
    } else {
        order.retain(|&i| all[i].kind != Kind::Heading || i == 0);
    }
    let tokens: Vec<Vec<String>> = all.iter().map(block_tokens).collect();
    let mut chosen: Vec<usize> = vec![];
    let mut used = 0;
    for i in order {
        if chosen
            .iter()
            .any(|&c| overlap(&tokens[c], &tokens[i]) > DUPLICATE)
        {
            continue;
        }
        let cost = estimate_tokens(&all[i].text) + 1;
        if used + cost > max_tokens {
            if terms.is_empty() {
                break;
            }
            continue;
        }
        used += cost;
        chosen.push(i);
    }
    let answered = chosen.first().is_some_and(|&c| {
        let present = terms.iter().filter(|t| tokens[c].contains(t)).count();
        terms.is_empty() || present * 2 >= terms.len()
    });
    chosen.sort_unstable();
    let mut picked = Picked {
        answered,
        ..Picked::default()
    };
    let mut last_heading: Option<&str> = None;
    for &i in &chosen {
        // el encabezado de la sección va una vez antes de su primer bloque elegido
        if let Some(h) = all[i].heading.as_deref()
            && all[i].kind != Kind::Heading
            && last_heading != Some(h)
        {
            picked.text.push(format!("## {h}"));
        }
        last_heading = all[i].heading.as_deref();
        picked.text.push(all[i].text.clone());
    }
    let chosen_set: HashSet<usize> = chosen.into_iter().collect();
    for (i, b) in all.iter().enumerate() {
        if chosen_set.contains(&i) {
            continue;
        }
        match b.kind {
            Kind::Table => picked.tables_left += 1,
            Kind::Code => picked.code_left += 1,
            Kind::Heading => {
                let h = b.text.trim_start_matches('#').trim().to_owned();
                if !picked
                    .text
                    .iter()
                    .any(|t| t.trim_start_matches('#').trim() == h)
                {
                    picked.other_sections.push(h);
                }
            }
            _ => {}
        }
    }
    picked
}

/// JSON ya convertido a `clave: valor` por línea (`## [n]` por elemento): solo las claves que
/// nombran `words` (palabras tal como las escribió la IA, en minúsculas). `None` si ninguna
/// clave coincide.
pub fn json_fields(text: &str, words: &[String]) -> Option<String> {
    let terms = words;
    let wanted = |key: &str| {
        let last = key.rsplit('.').next().unwrap_or(key);
        let last = last.split('[').next().unwrap_or(last);
        let folded = fold(last);
        terms.iter().any(|t| folded == *t || fold(key) == *t)
    };
    let mut out = String::new();
    let mut any = false;
    for line in text.lines() {
        if line.starts_with("## [") {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if let Some((key, _)) = line.split_once(": ")
            && wanted(key)
        {
            out.push_str(line);
            out.push('\n');
            any = true;
        }
    }
    any.then(|| {
        // sin campos elegidos, los `## [n]` sueltos sobran
        let mut cleaned = String::new();
        let lines: Vec<&str> = out.lines().collect();
        for (i, l) in lines.iter().enumerate() {
            let empty_item =
                l.starts_with("## [") && lines.get(i + 1).is_none_or(|n| n.starts_with("## ["));
            if !empty_item {
                cleaned.push_str(l);
                cleaned.push('\n');
            }
        }
        cleaned
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# Guide\n\nIntro paragraph about nothing in particular here.\n\n## Install\n\nRun cargo install foo to install it.\n\n## Speculative decoding\n\nThe release split DFlash speculative decoding into a draft model step.\n\n```rust\nfn main() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";

    #[test]
    fn blocks_keep_code_and_tables_whole() {
        let b = blocks(PAGE);
        assert!(
            b.iter()
                .any(|b| b.kind == Kind::Code && b.text.contains("fn main"))
        );
        assert!(
            b.iter()
                .any(|b| b.kind == Kind::Table && b.text.lines().count() == 3)
        );
        assert_eq!(
            b.iter()
                .find(|b| b.text.contains("DFlash"))
                .unwrap()
                .heading
                .as_deref(),
            Some("Speculative decoding")
        );
    }

    #[test]
    fn the_answering_paragraph_is_picked_with_its_heading() {
        let p = pick(PAGE, &question_terms("speculative decoding split"), 100);
        assert!(p.answered);
        assert_eq!(p.text[0], "## Speculative decoding");
        assert!(p.text[1].contains("DFlash"));
        assert_eq!((p.tables_left, p.code_left), (1, 1));
        assert!(p.other_sections.contains(&"Install".to_owned()));
    }

    #[test]
    fn a_paragraph_that_says_it_with_other_words_enters_by_similarity() {
        let page = "## A\nThe cache expires after ten minutes.\n\n## B\nEntries are dropped once they get old.\n";
        let terms = question_terms("cache expire");
        // sin motor: solo el bloque con las palabras
        let p = pick(page, &terms, 100);
        assert!(p.text.iter().any(|t| t.contains("ten minutes")));
        assert!(!p.text.iter().any(|t| t.contains("dropped")));
        // con similitud alta, el otro también entra
        let p = pick_with(page, &terms, 100, |texts| {
            Some(
                texts
                    .iter()
                    .map(|t| Some(if t.contains("dropped") { 0.9 } else { 0.2 }))
                    .collect(),
            )
        });
        assert!(p.text.iter().any(|t| t.contains("dropped")), "{:?}", p.text);
    }

    #[test]
    fn json_keeps_the_named_keys() {
        let text =
            "## [1]\ntag_name: b100\nname: x\npublished_at: 2026\n## [2]\ntag_name: b99\nname: y\n";
        let out = json_fields(text, &["tag_name".into(), "published_at".into()]).unwrap();
        assert_eq!(
            out,
            "## [1]\ntag_name: b100\npublished_at: 2026\n## [2]\ntag_name: b99\n"
        );
        assert!(json_fields(text, &["nothing".into()]).is_none());
    }
}
