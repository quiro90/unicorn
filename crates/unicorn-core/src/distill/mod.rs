//! Reducción fiel de un documento, sin LLM y sin saber de qué formato vino ([`Doc`]). No es un
//! resumen: entrega texto original, en su orden, con su estructura y con el contexto que hace
//! falta para entenderlo.
//!
//! 1. **Limpieza** ([`clean`]): avisos de relleno, listas de enlaces, etiquetas sueltas.
//! 2. **Relevancia:** BM25 + proximidad + cobertura de la pregunta ([`score`]) y la similitud
//!    con Blink multilingüe, medida contra su umbral alto (sirve con la pregunta en otro idioma).
//! 3. **Importancia general:** TextRank sobre los vectores de los bloques ([`rank`]).
//! 4. **Selección:** primero el mejor bloque de cada tema, sin repetidos (MMR por vectores),
//!    mientras el puntaje no caiga por debajo de [`KNEE`] del mejor y entre en el tope.
//! 5. **Contexto** ([`context`]): la oración anterior de un bloque que se refiere a ella, la
//!    definición de una sigla, la presentación de un bloque de código.
//! 6. **Reconstrucción:** orden original, cada sección con su ruta de títulos y su ancla.
//!
//! Sin pregunta: el comienzo de cada sección y, con lugar, lo más central.
mod clean;
mod context;
mod doc;
mod rank;
mod score;
mod text;

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::budget::KNEE;

pub use doc::{Block, Doc, Kind};
pub use text::sentences;
use text::{chunks, focus, lead};

use crate::neural::{Embedded, Model};
use crate::tokenize::{fold_tokens, is_stopword};
use crate::tokens::estimate_tokens;

/// Sin vectores: dos bloques con más solapamiento de tokens que esto son el mismo contenido.
const DUPLICATE: f32 = 0.8;
/// Coseno desde el que dos bloques dicen lo mismo: el segundo no entra.
const SAME_TEXT: f32 = 0.95;
/// Coseno desde el que dos bloques son del mismo tema: el segundo espera a que haya entrado el
/// mejor de cada tema.
const SAME_TOPIC: f32 = 0.8;
/// Peso de la similitud calibrada (1 = alta) frente al léxico normalizado (1 = el mejor bloque).
const SEMANTIC_WEIGHT: f32 = 0.6;
/// Peso de la importancia general (TextRank, 0 a 1) en el orden.
const CENTRAL_WEIGHT: f32 = 0.15;
/// Sin ninguna palabra de la pregunta, un bloque necesita al menos esta similitud calibrada.
const SEMANTIC_FLOOR: f32 = 0.5;
/// Bloques que se vectorizan como máximo (una página larga de documentación tiene ~200).
const MAX_EMBEDDED: usize = 300;
/// Oraciones del comienzo de cada sección en el resumen sin pregunta.
const LEAD_SENTENCES: usize = 2;
/// Tope de ventana para partir párrafos largos en oraciones, independiente del techo global
/// `max_tokens` (evita ventanas gigantes cuando `max_tokens = 5000`).
const MAX_PARAGRAPH_WINDOW: usize = 350;

/// Lo elegido de una página y lo que quedó afuera.
#[derive(Debug, Default, Clone)]
pub struct Picked {
    /// Bloques elegidos, en su orden original, con la ruta de títulos de cada sección.
    pub text: Vec<String>,
    pub tables_left: usize,
    pub code_left: usize,
    /// Secciones que no entraron, con su ancla: `Install (#install)`.
    pub other_sections: Vec<String>,
    /// El mejor bloque tenía al menos la mitad de los términos o una similitud alta.
    pub answered: bool,
}

/// Sin motor semántico: solo la señal léxica.
#[cfg(test)]
pub fn pick(markdown: &str, terms: &[String], max_tokens: usize) -> Picked {
    pick_with(
        &Doc::from_markdown(markdown, &[]),
        terms,
        max_tokens,
        |_| None,
    )
}

/// Lo que de `doc` responde a `terms`, hasta `max_tokens`; sin términos (o si nada responde),
/// el comienzo de cada sección. `embed` recibe los textos y devuelve su similitud con la
/// pregunta y sus vectores (o `None` sin motor).
pub fn pick_with(
    doc: &Doc,
    terms: &[String],
    max_tokens: usize,
    embed: impl FnOnce(&[String]) -> Option<Embedded>,
) -> Picked {
    let (all, origins) = prepare(doc, terms, max_tokens);
    // los tokens de cada bloque: para el puntaje léxico, los repetidos y si hubo respuesta
    let tokens: Vec<Vec<String>> = if terms.is_empty() {
        vec![]
    } else {
        all.iter().map(score::block_tokens).collect()
    };
    let lexical = if terms.is_empty() {
        vec![]
    } else {
        score::scores(&all, &tokens, terms)
    };
    let indices = if terms.is_empty() {
        (0..all.len().min(MAX_EMBEDDED)).collect()
    } else {
        embedding_indices(&all, &lexical)
    };
    let texts: Vec<_> = indices.iter().map(|&i| all[i].text.clone()).collect();
    let embedded = (!texts.is_empty())
        .then(|| embed(&texts))
        .flatten()
        .unwrap_or_default();
    let batch_central = rank::textrank(&embedded.vectors);
    let mut vectors = vec![None; all.len()];
    let mut central = vec![0.0; all.len()];
    let mut similarity = vec![0.0; all.len()];
    for (k, &i) in indices.iter().enumerate() {
        vectors[i] = embedded.vectors.get(k).and_then(Option::as_ref);
        central[i] = batch_central.get(k).copied().unwrap_or_default();
        similarity[i] = embedded
            .similarity
            .get(k)
            .copied()
            .flatten()
            .unwrap_or_default()
            / Model::Text.high();
    }
    if terms.is_empty() {
        // Si la página limpia entra entera en el techo, se entrega completa sin resumirla.
        if fits_whole(&all, max_tokens) {
            let chosen: Vec<_> = all
                .iter()
                .enumerate()
                .filter(|(_, b)| b.kind != Kind::Heading)
                .map(|(i, b)| (i, b.text.clone()))
                .collect();
            return render(&all, chosen, true);
        }
        let chosen = outline(&all, max_tokens, &central);
        return render(&all, chosen, true);
    }
    let best_lexical = lexical.iter().copied().fold(0.0f32, f32::max);
    let total: Vec<f32> = (0..all.len())
        .map(|i| {
            let l = if best_lexical > 0.0 {
                lexical[i] / best_lexical
            } else {
                0.0
            };
            let s = similarity[i];
            if all[i].kind == Kind::Heading || (l == 0.0 && s < SEMANTIC_FLOOR) {
                return 0.0;
            }
            l + SEMANTIC_WEIGHT * s + CENTRAL_WEIGHT * central[i]
        })
        .collect();
    // un párrafo largo sin señal semántica se recorta a las oraciones con la pregunta; si el
    // motor lo eligió, la respuesta puede ser una paráfrasis: va entero
    let texts: Vec<String> = (0..all.len())
        .map(|i| {
            if all[i].kind == Kind::Paragraph && similarity[i] < SEMANTIC_FLOOR {
                focus(&all[i].text, terms)
            } else {
                all[i].text.clone()
            }
        })
        .collect();
    let (picked, chosen) = select(
        &all, &origins, &texts, &total, &vectors, &tokens, max_tokens,
    );
    let Some(&best) = picked.first() else {
        // nada nombra la pregunta ni se le parece: la estructura de la página, para que la IA
        // vea qué hay (y la búsqueda cuenta como débil)
        let chosen = outline(&all, max_tokens, &central);
        return render(&all, chosen, false);
    };
    let answered = terms.iter().filter(|t| tokens[best].contains(t)).count() * 2 >= terms.len()
        || similarity[best] >= 1.0;
    render(&all, chosen, answered)
}

/// Solo la sección con el ancla `anchor` (y sus subsecciones): `web URL#ancla`.
pub fn section(doc: &Doc, anchor: &str) -> Option<Doc> {
    let start = doc
        .blocks
        .iter()
        .position(|b| b.kind == Kind::Heading && b.anchor.as_deref() == Some(anchor))?;
    let root = doc.blocks[start].path.clone();
    // el título de la página va adelante, para que la ruta de la sección no lo repita
    let title = doc
        .blocks
        .first()
        .filter(|b| start > 0 && page_title(&doc.blocks) == b.heading());
    let blocks = title
        .into_iter()
        .chain(
            doc.blocks[start..]
                .iter()
                .take_while(|b| b.path.starts_with(&root)),
        )
        .cloned()
        .collect();
    Some(Doc { blocks })
}

/// Solo el índice: ningún bloque y todas las secciones con su ancla en `other_sections`
/// (`web URL#ancla` con un ancla que la página no tiene).
pub fn index(doc: &Doc) -> Picked {
    render(&doc.blocks, vec![], false)
}

/// Una sección entera, en orden, hasta `max_tokens` (`web URL#ancla` sin pregunta).
pub fn whole(doc: &Doc, max_tokens: usize) -> Picked {
    let mut chosen = vec![];
    let mut used = 0;
    for (i, b) in doc.blocks.iter().enumerate() {
        if b.kind == Kind::Heading {
            continue;
        }
        let c = cost(&b.text);
        if used + c > max_tokens {
            break;
        }
        used += c;
        chosen.push((i, b.text.clone()));
    }
    render(&doc.blocks, chosen, true)
}

/// Términos de la pregunta, sin palabras vacías.
pub fn question_terms(question: &str) -> Vec<String> {
    let mut out = vec![];
    for t in fold_tokens(question) {
        if t.chars().count() >= 2 && !is_stopword(&t) && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

fn cost(text: &str) -> usize {
    estimate_tokens(text) + 1
}

/// `true` si todos los bloques de contenido de `all` entran enteros en `max_tokens`.
fn fits_whole(all: &[Block], max_tokens: usize) -> bool {
    let total: usize = all
        .iter()
        .filter(|b| b.kind != Kind::Heading)
        .map(|b| cost(&b.text))
        .sum();
    total <= max_tokens
}

/// Bloques sin ruido; un párrafo largo, partido en grupos de oraciones enteras si no entra en
/// su ventana (acotada independientemente de `max_tokens`).
/// También el bloque del documento de cada uno: el contexto no se pega a través de uno eliminado.
fn prepare(doc: &Doc, terms: &[String], max_tokens: usize) -> (Vec<Block>, Vec<usize>) {
    let limit = (max_tokens / 3).clamp(40, MAX_PARAGRAPH_WINDOW);
    let mut blocks = Vec::new();
    let mut origins = Vec::new();
    for (i, b) in doc
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| !clean::is_noise(b, terms))
    {
        let mut b = b.clone();
        if b.kind == Kind::Paragraph {
            b.text = crate::tokenize::squeeze(&b.text);
        }
        if b.kind == Kind::Paragraph && estimate_tokens(&b.text) > limit {
            for text in chunks(&b.text, limit) {
                blocks.push(Block { text, ..b.clone() });
                origins.push(i);
            }
        } else {
            blocks.push(b);
            origins.push(i);
        }
    }
    (blocks, origins)
}

/// Una ventana por sección y vuelta evita que el prefijo agote el cupo.
fn embedding_indices(all: &[Block], lexical: &[f32]) -> Vec<usize> {
    let eligible: Vec<_> = (0..all.len())
        .filter(|&i| all[i].kind != Kind::Heading)
        .collect();
    if eligible.len() <= MAX_EMBEDDED {
        return eligible;
    }
    let mut ids = HashMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in eligible {
        let next = groups.len();
        let id = *ids.entry(&all[i].path).or_insert(next);
        if id == next {
            groups.push(Vec::new());
        }
        groups[id].push(i);
    }
    for group in &mut groups {
        crate::fuse::sort_by_score(group, lexical);
    }
    if groups.len() > MAX_EMBEDDED {
        return (0..MAX_EMBEDDED)
            .map(|k| groups[k * (groups.len() - 1) / (MAX_EMBEDDED - 1)][0])
            .collect();
    }
    let mut indices = Vec::with_capacity(MAX_EMBEDDED);
    for round in 0.. {
        for group in &groups {
            if let Some(&i) = group.get(round) {
                indices.push(i);
            }
            if indices.len() == MAX_EMBEDDED {
                return indices;
            }
        }
    }
    unreachable!()
}

type Extracts = Vec<(usize, String)>;

/// Los bloques que entran, de mayor a menor puntaje: primero el mejor de cada tema, después
/// los demás del mismo tema; nunca un repetido; solo los que llegan a [`KNEE`] del mejor.
fn select(
    all: &[Block],
    origins: &[usize],
    texts: &[String],
    total: &[f32],
    vectors: &[Option<&Vec<f32>>],
    tokens: &[Vec<String>],
    max_tokens: usize,
) -> (Vec<usize>, Extracts) {
    let best = total.iter().copied().fold(0.0f32, f32::max);
    if best <= 0.0 {
        return (vec![], vec![]);
    }
    let mut order: Vec<usize> = (0..all.len())
        .filter(|&i| total[i] > 0.0 && total[i] >= KNEE * best)
        .collect();
    crate::fuse::sort_by_score(&mut order, total);
    let alike = |a: usize, b: usize, threshold: f32| match (vectors[a], vectors[b]) {
        (Some(x), Some(y)) => rank::cosine(x, y) >= threshold,
        _ => score::overlap(&tokens[a], &tokens[b]) > DUPLICATE,
    };
    let mut chosen: Vec<usize> = vec![];
    let mut later: Vec<usize> = vec![];
    let mut delivery = BTreeMap::new();
    let title = page_title(all);
    let mut accept = |i: usize| {
        if estimate_tokens(&texts[i]) > max_tokens {
            return false;
        }
        let mut trial = delivery.clone();
        trial.insert(i, texts[i].clone());
        if i > 0
            && origins[i].saturating_sub(origins[i - 1]) <= 1
            && let Some((j, sentence)) = context::direct(all, i)
        {
            trial.entry(j).or_insert_with(|| format!("… {sentence}"));
        }
        if fits_delivery(all, &trial, title, max_tokens) {
            delivery = trial;
            true
        } else {
            false
        }
    };
    for i in order {
        if chosen.iter().any(|&c| alike(c, i, SAME_TEXT)) {
            continue;
        }
        if chosen.iter().any(|&c| alike(c, i, SAME_TOPIC)) {
            later.push(i);
            continue;
        }
        if accept(i) {
            chosen.push(i);
        }
    }
    for i in later {
        if !chosen.iter().any(|&c| alike(c, i, SAME_TEXT)) && accept(i) {
            chosen.push(i);
        }
    }
    for &i in &chosen {
        for (j, sentence) in context::definitions(all, i) {
            if delivery.contains_key(&j) {
                continue;
            }
            delivery.insert(j, format!("… {sentence}"));
            if !fits_delivery(all, &delivery, title, max_tokens) {
                delivery.remove(&j);
            }
        }
    }
    (chosen, delivery.into_iter().collect())
}

/// Cuenta el contenido tal como lo separa la salida web, incluidos títulos y anclas.
fn fits_delivery(
    all: &[Block],
    pieces: &BTreeMap<usize, String>,
    title: Option<&str>,
    budget: usize,
) -> bool {
    let mut chars = 0usize;
    let mut last = None;
    for (&i, text) in pieces {
        let b = &all[i];
        if last != Some(&b.path)
            && let Some(line) = section_heading(b, title)
        {
            chars += line.chars().count() + 2;
        }
        chars += text.chars().count() + 2;
        last = Some(&b.path);
    }
    crate::tokens::tokens_for(chars) <= budget
}

/// Resumen sin pregunta dentro de `max_tokens`: primero el comienzo de cada sección (sus
/// primeras oraciones), en orden; con lugar, lo más central (o, sin vectores, lo que sigue).
fn outline(all: &[Block], max_tokens: usize, central: &[f32]) -> Vec<(usize, String)> {
    let mut chosen: Vec<(usize, String)> = vec![];
    let mut used = 0;
    let mut take = |i: usize, text: String, chosen: &mut Vec<(usize, String)>| {
        if used + cost(&text) <= max_tokens && !chosen.iter().any(|c| c.0 == i) {
            used += cost(&text);
            chosen.push((i, text));
        }
    };
    let mut section: Option<&[String]> = None;
    for (i, b) in all.iter().enumerate() {
        if b.kind == Kind::Heading || section == Some(b.path.as_slice()) {
            continue;
        }
        section = Some(&b.path);
        if matches!(b.kind, Kind::Paragraph | Kind::List) {
            take(i, lead(&b.text, LEAD_SENTENCES), &mut chosen);
        }
    }
    let mut rest: Vec<usize> = (0..all.len())
        .filter(|&i| matches!(all[i].kind, Kind::Paragraph | Kind::List))
        .collect();
    crate::fuse::sort_by_score(&mut rest, central);
    for i in rest {
        take(i, all[i].text.clone(), &mut chosen);
    }
    chosen
}

/// Lo elegido en su orden original; antes del primer bloque de cada sección, su ruta de
/// títulos y su ancla (`## Install › Windows (#windows)`). Las secciones que no entraron van
/// a `other_sections`.
fn render(all: &[Block], mut chosen: Vec<(usize, String)>, answered: bool) -> Picked {
    chosen.sort_by_key(|c| c.0);
    let title = page_title(all);
    let mut picked = Picked {
        answered,
        ..Picked::default()
    };
    let mut shown_sections: HashSet<&[String]> = HashSet::new();
    let mut last: Option<&[String]> = None;
    for (i, text) in &chosen {
        let b = &all[*i];
        if last != Some(b.path.as_slice())
            && let Some(line) = section_heading(b, title)
        {
            picked.text.push(line);
        }
        last = Some(&b.path);
        shown_sections.insert(&b.path);
        picked.text.push(text.clone());
    }
    let shown: HashSet<usize> = chosen.iter().map(|c| c.0).collect();
    for (i, b) in all.iter().enumerate() {
        if shown.contains(&i) {
            continue;
        }
        match b.kind {
            Kind::Table => picked.tables_left += 1,
            Kind::Code => picked.code_left += 1,
            Kind::Heading if !shown_sections.contains(b.path.as_slice()) => {
                let name = b.heading().unwrap_or_default();
                if title != Some(name) {
                    picked.other_sections.push(match &b.anchor {
                        Some(a) => format!("{name} (#{a})"),
                        None => name.to_owned(),
                    });
                }
            }
            _ => {}
        }
    }
    picked
}

fn section_heading(b: &Block, title: Option<&str>) -> Option<String> {
    let mut path = b.path.as_slice();
    if path.first().is_some_and(|p| Some(p.as_str()) == title) {
        path = &path[1..];
    }
    if path.is_empty() {
        return None;
    }
    let mut line = format!("## {}", path.join(" › "));
    if let Some(anchor) = &b.anchor {
        line.push_str(&format!(" (#{anchor})"));
    }
    Some(line)
}

/// El título de la página: un título de nivel 1 al comienzo.
fn page_title(all: &[Block]) -> Option<&str> {
    all.iter()
        .find(|b| b.kind == Kind::Heading)
        .filter(|b| b.text.starts_with("# ") && b.path.len() == 1)
        .and_then(Block::heading)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "# Guide\n\nIntro paragraph about nothing in particular here.\n\n## Install\n\nRun cargo install foo to install it.\n\n## Speculative decoding\n\nThe release split DFlash speculative decoding into a draft model step.\n\n```rust\nfn main() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";

    #[test]
    fn blocks_keep_code_and_tables_whole() {
        let b = Doc::from_markdown(PAGE, &[]).blocks;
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
                .heading(),
            Some("Speculative decoding")
        );
    }

    #[test]
    fn the_answering_paragraph_is_picked_with_its_heading() {
        let p = pick(PAGE, &question_terms("speculative decoding split"), 100);
        assert!(p.answered);
        assert_eq!(p.text[0], "## Speculative decoding (#speculative-decoding)");
        assert!(p.text[1].contains("DFlash"));
        assert_eq!((p.tables_left, p.code_left), (1, 1));
        assert!(p.other_sections.contains(&"Install (#install)".to_owned()));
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
        let doc = Doc::from_markdown(page, &[]);
        let p = pick_with(&doc, &terms, 100, |texts| {
            Some(Embedded {
                similarity: texts
                    .iter()
                    .map(|t| Some(if t.contains("dropped") { 0.9 } else { 0.2 }))
                    .collect(),
                vectors: vec![None; texts.len()],
            })
        });
        assert!(p.text.iter().any(|t| t.contains("dropped")), "{:?}", p.text);
    }

    #[test]
    fn a_long_paragraph_keeps_the_answer_and_its_neighbours() {
        let text = concat!(
            "Tokio is a runtime. It was created in 2016. The scheduler steals work between ",
            "threads. That keeps all cores busy. Many crates depend on it. The logo is a turtle."
        );
        let out = focus(text, &question_terms("scheduler work stealing"));
        // la oración con la respuesta y sus vecinas; lo demás, marcado con …
        assert_eq!(
            out,
            concat!(
                "… It was created in 2016. The scheduler steals work between threads. ",
                "That keeps all cores busy. …"
            )
        );
        // sin oraciones con la pregunta, el párrafo queda entero
        assert_eq!(focus(text, &question_terms("python")), text);
    }

    #[test]
    fn abbreviation_keeps_the_sentence_together() {
        assert_eq!(
            sentences("Use e.g. this one. Then 2 more."),
            ["Use e.g. this one.", "Then 2 more."]
        );
    }

    #[test]
    fn cookie_notices_and_link_lists_are_noise() {
        let page = concat!(
            "# Docs\n\nWe use cookies to improve your experience. Accept all?\n\n",
            "- Home\n- Blog\n- About us\n- Pricing\n- Careers\n- Contact\n\n",
            "The draft model proposes tokens and the target model verifies them in one pass.\n"
        );
        let text = |p: Picked| p.text.join("\n");
        let all = text(pick(page, &question_terms("draft model verifies"), 200));
        assert!(all.contains("verifies them"), "{all}");
        assert!(
            !all.contains("cookies") && !all.contains("Careers"),
            "{all}"
        );
        // una lista de enlaces que nombra la pregunta se queda
        assert!(text(pick(page, &question_terms("pricing"), 200)).contains("Pricing"));
        // sin pregunta, tampoco aparece el ruido
        assert!(!text(pick(page, &[], 200)).contains("cookies"));
    }

    #[test]
    fn without_a_question_each_section_starts_before_any_section_goes_deep() {
        let long =
            "First point of the section. Second point here. Third point that is extra. Fourth one.";
        let page = format!(
            "# Title\n\n## Install\n\n{long}\n\nMore install details nobody reads first.\n\n\
             ## Usage\n\n{long}\n\n## Limits\n\n{long}\n"
        );
        let p = pick(&page, &[], 80);
        let all = p.text.join("\n");
        // las tres secciones con su comienzo (2 oraciones), antes que el detalle de la primera
        for h in ["## Install", "## Usage", "## Limits"] {
            assert!(all.contains(h), "{all}");
        }
        assert!(
            all.contains("First point of the section. Second point here. …"),
            "{all}"
        );
        assert!(!all.contains("Third point"), "{all}");
        assert!(estimate_tokens(&all) <= 80 + 10, "{all}");
    }

    const CACHE: &str = "# HTTP caching\n\n## Shared cache\n\nA shared cache stores responses for many users. Proxies are shared caches.\n\n## Validation\n\nThe entity tag (ETag) names a version of a response. Clients send it back.\n\nThis lets the server answer 304 without a body. Revalidation saves bandwidth.\n\n## Examples\n\nUse this header:\n\n```\nCache-Control: no-cache\n```\n";

    #[test]
    fn a_block_that_refers_back_brings_the_sentence_it_needs() {
        let p = pick(CACHE, &question_terms("server answer 304 body"), 200);
        let all = p.text.join("\n");
        assert!(all.contains("This lets the server answer 304"), "{all}");
        // la oración anterior, marcada como extracto, aunque no nombra la pregunta
        assert!(all.contains("… Clients send it back."), "{all}");
        assert!(all.contains("## Validation (#validation)"), "{all}");
    }

    #[test]
    fn nothing_that_answers_gives_the_outline_and_is_not_answered() {
        let p = pick(CACHE, &question_terms("kubernetes pods"), 200);
        assert!(!p.answered);
        let all = p.text.join("\n");
        assert!(
            all.contains("## Shared cache") && all.contains("## Validation"),
            "{all}"
        );
    }

    #[test]
    fn a_section_is_read_alone_and_whole() {
        let doc = Doc::from_markdown(CACHE, &[]);
        let validation = section(&doc, "validation").unwrap();
        let p = whole(&validation, 200);
        let all = p.text.join("\n");
        assert!(all.contains("ETag") && all.contains("304"), "{all}");
        assert!(
            !all.contains("Proxies") && !all.contains("Cache-Control"),
            "{all}"
        );
        assert!(section(&doc, "missing").is_none());
    }

    #[test]
    fn every_line_delivered_is_original_text() {
        let doc = Doc::from_markdown(CACHE, &[]);
        for q in [
            "etag version",
            "shared cache proxies",
            "no-cache header",
            "",
        ] {
            let p = pick(CACHE, &question_terms(q), 60);
            for t in p.text.iter().filter(|t| !t.starts_with("## ")) {
                for part in t.split('…').map(str::trim).filter(|x| !x.is_empty()) {
                    assert!(
                        doc.blocks.iter().any(|b| b.text.contains(part)),
                        "{q}: «{part}» no está en la página"
                    );
                }
            }
        }
    }

    /// Motor inyectado: similitud alta solo para los textos con `answer`, sin vectores. Guarda
    /// el tamaño del lote para comprobar el tope.
    fn embed_answer<'a>(
        answer: &'a str,
        batch: &'a std::cell::Cell<usize>,
    ) -> impl FnOnce(&[String]) -> Option<Embedded> + 'a {
        move |texts| {
            batch.set(texts.len());
            Some(Embedded {
                similarity: texts
                    .iter()
                    .map(|t| t.contains(answer).then_some(0.6))
                    .collect(),
                vectors: texts.iter().map(|_| None).collect(),
            })
        }
    }

    #[test]
    fn a_semantic_window_keeps_its_paraphrase_whole() {
        let answer = "Idle cores borrow queued jobs from busy ones.";
        let page = format!(
            "# Runtime\n\n## Design\n\nThe scheduler starts with the runtime. Startup reads the \
             config. Threads are named by index. Logs go to stderr. {answer} Shutdown waits.\n"
        );
        let terms = question_terms("scheduler work stealing");
        // solo léxico: el párrafo se recorta a la mención y sus vecinas
        assert!(!pick(&page, &terms, 600).text.join("\n").contains(answer));
        // con señal semántica la paráfrasis llega entera
        let batch = std::cell::Cell::new(0);
        let doc = Doc::from_markdown(&page, &[]);
        let p = pick_with(&doc, &terms, 600, embed_answer(answer, &batch));
        assert!(p.text.join("\n").contains(answer), "{:?}", p.text);
    }

    #[test]
    fn a_late_section_is_embedded_past_the_cap() {
        let answer = "Idle cores borrow queued jobs from busy ones.";
        let filler: String = (0..320)
            .map(|n| format!("Filler note number {n} about naming.\n\n"))
            .collect();
        let late = format!("## Late\n\n{answer}\n\n");
        let terms = question_terms("work stealing");
        for page in [
            format!("# Guide\n\n## Details\n\n{filler}{late}"),
            format!("# Guide\n\n{late}## Details\n\n{filler}"),
        ] {
            let batch = std::cell::Cell::new(0);
            let doc = Doc::from_markdown(&page, &[]);
            let p = pick_with(&doc, &terms, 600, embed_answer(answer, &batch));
            assert_eq!(batch.get(), MAX_EMBEDDED);
            assert!(p.text.join("\n").contains(answer), "{:?}", p.text);
            assert!(
                p.text.contains(&"## Late (#late)".to_owned()),
                "{:?}",
                p.text
            );
        }
    }

    #[test]
    fn more_sections_than_slots_are_sampled_end_to_end() {
        let page: String = (0..400)
            .map(|n| format!("## S{n}\n\nBody of section {n}.\n\n"))
            .collect();
        let all = prepare(&Doc::from_markdown(&page, &[]), &[], 600).0;
        let lexical = vec![0.0; all.len()];
        let picked = embedding_indices(&all, &lexical);
        assert_eq!(picked.len(), MAX_EMBEDDED);
        assert!(picked.iter().all(|&i| all[i].kind != Kind::Heading));
        assert!(all[picked[0]].text.contains("section 0."));
        assert!(all[*picked.last().unwrap()].text.contains("section 399."));
    }

    #[test]
    fn an_example_comes_with_its_condition_or_not_at_all() {
        let condition = "Only enable retries for idempotent requests.";
        let page = format!(
            "# Manual\n\n## Usage\n\nRetries are off by default in every client we ship today. \
             {condition}\n\n```\nretry_request();\n```\n\n## Other\n\nSee retry_request for more.\n"
        );
        let terms = question_terms("retry_request");
        let roomy = pick(&page, &terms, 200).text.join("\n");
        let (c, code) = (
            roomy.find(condition).expect(&roomy),
            roomy.find("retry_request();").expect(&roomy),
        );
        assert!(c < code, "{roomy}");
        assert_eq!(roomy.matches(condition).count(), 1, "{roomy}");
        // el código solo cabe, el par no: no se entrega el ejemplo aislado
        let tight = pick(&page, &terms, 25).text.join("\n");
        assert!(
            !tight.contains("retry_request();") || tight.contains(condition),
            "{tight}"
        );
        assert!(estimate_tokens(&tight) <= 25, "{tight}");

        // japonés sin espacios: la condición es el párrafo entero y se cobra entero
        let ja = "再試行は既定で無効です。冪等なリクエストにだけ再試行を有効にしてください。";
        let page = format!(
            "# Manual

## Usage

{ja}

```
retry_request();
```
"
        );
        let roomy = pick(&page, &terms, 200).text.join(
            "
",
        );
        assert!(
            roomy.contains(ja) && roomy.contains("retry_request();"),
            "{roomy}"
        );
        let tight = pick(&page, &terms, 25).text.join(
            "
",
        );
        assert!(!tight.contains("retry_request();"), "{tight}");
    }
}
