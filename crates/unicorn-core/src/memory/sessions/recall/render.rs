//! La respuesta de `recall` en texto: los puntos completos agrupados por tema, una línea por cada
//! tema que quedó afuera y una pista de otras palabras para buscar. Sin techo de tokens: el
//! límite es cuántos puntos se eligieron, y un punto elegido no se corta.
use std::collections::{HashMap, HashSet};

use super::select::{Group, Point, Selection, Topic};
use crate::memory::recent::ago;
use crate::memory::sessions::relevance::Terms;
use crate::tokenize::{fold, fold_tokens, is_filler};

/// Palabras del extracto de un tema secundario: alcanzan para ver por qué coincide.
const EXTRACT_WORDS: usize = 16;
/// Palabras del extracto que van antes de la que coincidió.
const EXTRACT_LEAD: usize = 4;
/// Tags que se muestran en toda la respuesta como mucho.
const MAX_TAGS_SHOWN: usize = 5;
/// Un tag más largo es una frase suelta del modelo, no una palabra para buscar.
const MAX_TAG_WORDS: usize = 4;

/// `all` son todos los temas guardados: dicen qué tags son propios de los que se muestran.
pub(super) fn render(found: &Selection, all: &[Topic], terms: Option<&Terms>) -> String {
    let mut out = String::new();
    if found.seen > 0 {
        let s = if found.seen == 1 { "" } else { "s" };
        out.push_str(&format!(
            "-- {} point{s} already shown {}, omitted\n",
            found.seen,
            ago(found.seen_age)
        ));
    }
    for g in &found.main {
        group(&mut out, g);
    }
    secondary(&mut out, found, terms);
    tags(&mut out, found, all, terms);
    out
}

/// Todo lo que responde ya lo tiene el agente: distinto de que nada responda.
pub(super) fn nothing_new(age: u64) -> String {
    format!(
        "-- no other points than those shown {}; change the words or the period\n",
        ago(age)
    )
}

/// Un tema y sus puntos elegidos, con la fecha de cada uno.
fn group(out: &mut String, g: &Group) {
    out.push_str(&format!("topic: {}\n", header(g.topic)));
    for p in &g.points {
        // con la hora: dos notas del mismo día muestran el orden en que ocurrieron
        let mut dates: Vec<String> = p.dates.iter().map(|at| date_and_time(at)).collect();
        dates.dedup();
        let mark = if p.unverified { " (unverified)" } else { "" };
        out.push_str(&format!(
            "  hint ({}): {}{mark}\n",
            dates.join(", "),
            p.text
        ));
    }
    if g.more > 0 {
        out.push_str(&format!("  … {} more\n", g.more));
    }
}

/// Los temas que también responden, con el punto que mejor coincide: la IA ve por qué vale la
/// pena abrir uno en vez de adivinarlo por el título.
fn secondary(out: &mut String, found: &Selection, terms: Option<&Terms>) {
    if found.secondary.is_empty() {
        return;
    }
    out.push_str("-- more matches (unicorn recall \"<title>\" for one):\n");
    for (topic, point) in &found.secondary {
        out.push_str(&format!(
            "  {} · \"{}\"\n",
            header(topic),
            extract(point, terms)
        ));
    }
    if found.unnamed > 0 {
        let s = if found.unnamed == 1 { "" } else { "s" };
        out.push_str(&format!("  … {} more topic{s}\n", found.unnamed));
    }
}

/// `TÍTULO · N points · DESDE..HASTA`, y de qué proyecto es si no es el actual.
fn header(topic: &Topic) -> String {
    let n = topic.points.len();
    let s = if n == 1 { "" } else { "s" };
    let project = topic
        .project
        .as_deref()
        .map_or(String::new(), |root| format!(" · project: {root}"));
    format!("{} · {n} point{s} · {}{project}", topic.title, span(topic))
}

/// Los días del primer y el último punto del tema.
fn span(topic: &Topic) -> String {
    let day = |p: &Point| p.at.get(..10).unwrap_or(&p.at).to_owned();
    let mut dated = topic.points.iter().filter(|p| !p.at.is_empty());
    let Some(last) = dated.next().map(day) else {
        return "unknown date".into();
    };
    match dated.next_back().map(day) {
        Some(first) if first != last => format!("{first}..{last}"),
        _ => last,
    }
}

fn date_and_time(at: &str) -> String {
    if at.is_empty() {
        "unknown date".to_owned()
    } else {
        at.get(..16).unwrap_or(at).replace('T', " ")
    }
}

/// Unas palabras del punto alrededor de la primera que coincide con la consulta; el comienzo si
/// coincidió solo por significado.
fn extract(point: &Point, terms: Option<&Terms>) -> String {
    let words: Vec<&str> = point.text.split_whitespace().collect();
    if words.len() <= EXTRACT_WORDS {
        return words.join(" ");
    }
    let hit = terms
        .and_then(|t| words.iter().position(|w| t.matches(w)))
        .unwrap_or(0);
    let start = if hit < EXTRACT_WORDS {
        0
    } else {
        (hit - EXTRACT_LEAD).min(words.len() - EXTRACT_WORDS)
    };
    let end = start + EXTRACT_WORDS;
    format!(
        "{}{}{}",
        if start > 0 { "… " } else { "" },
        words[start..end].join(" "),
        if end < words.len() { " …" } else { "" }
    )
}

/// Una línea con otras palabras para buscar: los tags de los temas mostrados, sin los que no dicen
/// nada nuevo frente a la consulta y los títulos. Primero los que comparten varios de ellos y
/// pocos del resto de la memoria: «git» está en todos lados y no orienta.
fn tags(out: &mut String, found: &Selection, all: &[Topic], terms: Option<&Terms>) {
    let topics: Vec<&Topic> = found
        .main
        .iter()
        .map(|g| g.topic)
        .chain(found.secondary.iter().map(|(t, _)| *t))
        .collect();
    // los de otro proyecto hablan de otra cosa: solo si no hay nada del actual
    let here = topics.iter().any(|t| t.project.is_none());
    let sources = topics.iter().filter(|t| t.project.is_none() || !here);
    let mut everywhere: HashMap<String, usize> = HashMap::new();
    for tag in all.iter().flat_map(|t| &t.tags) {
        *everywhere.entry(fold(tag.trim())).or_default() += 1;
    }
    let mut counted: Vec<(String, &str, usize)> = Vec::new();
    for tag in sources.flat_map(|t| &t.tags) {
        let folded = fold(tag.trim());
        match counted.iter_mut().find(|(f, ..)| *f == folded) {
            Some((.., n)) => *n += 1,
            None => counted.push((folded, tag.trim(), 1)),
        }
    }
    let weight = |(folded, _, n): &(String, &str, usize)| {
        let total = everywhere.get(folded).copied().unwrap_or(1);
        *n as f64 * (1.0 + all.len() as f64 / total as f64).ln()
    };
    // estable: a igual peso, el orden de los temas
    counted.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    let mut known: HashSet<String> = topics.iter().flat_map(|t| fold_tokens(&t.title)).collect();
    let mut chosen: Vec<&str> = Vec::new();
    for (folded, tag, _) in &counted {
        let words = fold_tokens(folded);
        let is_new = |w: &String| {
            !is_filler(w) && !known.contains(w) && !terms.is_some_and(|t| t.matches(w))
        };
        if tag.split_whitespace().count() > MAX_TAG_WORDS || !words.iter().any(is_new) {
            continue;
        }
        known.extend(words);
        chosen.push(tag);
        if chosen.len() == MAX_TAGS_SHOWN {
            break;
        }
    }
    if !chosen.is_empty() {
        out.push_str(&format!("-- related tags: {}\n", chosen.join(", ")));
    }
}
