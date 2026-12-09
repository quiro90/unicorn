//! Una lista de rutas achicada: por el tema si separa, tal cual si entra o agrupada por carpeta.
use std::collections::{BTreeMap, HashSet};

use super::super::analyze::{self, Intent};
use super::super::found::Output;
use super::super::page;
use super::Level;
use crate::config::Config;
use crate::tokenize::fold;
use crate::tokens::chars_for;

/// El tema ordena rutas solo si separa: coinciden algunas, no casi todas.
const TOPIC_MAX_SHARE: f32 = 0.6;
/// Carpetas mostradas al agrupar por cada 1000 tokens de presupuesto (una línea de carpeta con
/// sus ejemplos ronda los 30 tokens).
const GROUPS_PER_1000: usize = 30;
/// Nombres de ejemplo por carpeta al agrupar; con un techo masivo, más.
const EXAMPLES: usize = 3;
const EXAMPLES_MASSIVE: usize = 5;

/// Rutas: ordenadas por el tema si separa con claridad; si no, la lista tal cual si entra, o
/// agrupada por carpeta.
pub(super) fn paths_page(
    out: &Output,
    paths: &[String],
    patterns: &[String],
    topic: &[String],
    config: &Config,
    hid_noise: bool,
) -> (String, Level) {
    let limits = &config.output;
    let budget = chars_for(limits.total_tokens);
    let notes = || {
        out.notes
            .iter()
            .map(|n| format!("{n}\n"))
            .collect::<String>()
    };
    if let Some(items) = by_topic(paths, patterns, topic, config) {
        let head = format!(
            "-- {} (most related first):",
            page::plural(paths.len(), "path", "paths")
        );
        let tally = super::super::strikes::Tally {
            status: super::super::strikes::Status::Ok,
            streak: 0,
            limit: u32::MAX,
        };
        let (text, _) = page::paths(out, &head, &items, None, limits, usize::MAX, &tally);
        return (text, Level::Ranked);
    }
    let listed: String = paths.iter().map(|p| format!("{p}\n")).collect();
    if hid_noise && listed.chars().count() <= budget {
        return (listed + &notes(), Level::Noise);
    }
    (
        grouped(paths, budget, limits.total_tokens) + &notes(),
        Level::Grouped,
    )
}

/// `paths` de la más a la menos relacionada con el tema, o `None` si el tema no las separa.
pub(super) fn by_topic(
    paths: &[String],
    patterns: &[String],
    topic: &[String],
    config: &Config,
) -> Option<Vec<String>> {
    let intent = separating_topic(paths, patterns, topic)?.configured(config);
    let order = analyze::rank_paths(paths, &intent);
    Some(order.into_iter().map(|i| paths[i].clone()).collect())
}

/// La intención para ordenar rutas: el patrón del comando y las palabras del pedido, solo si
/// coinciden con algunas rutas y no con casi todas (si no, ordenar no separa nada).
fn separating_topic(paths: &[String], patterns: &[String], topic: &[String]) -> Option<Intent> {
    let pattern_words: Vec<String> = patterns
        .iter()
        .flat_map(|p| super::super::words::pattern_words(p))
        .collect();
    let words: Vec<String> = pattern_words.iter().chain(topic).cloned().collect();
    if words.is_empty() || paths.is_empty() {
        return None;
    }
    let matched = paths
        .iter()
        .filter(|p| {
            let p = fold(p);
            words.iter().any(|w| p.contains(w.as_str()))
        })
        .count();
    let share = matched as f32 / paths.len() as f32;
    (matched > 0 && share <= TOPIC_MAX_SHARE).then(|| Intent::new(patterns, topic, &[]))
}

/// Rutas agrupadas por carpeta, en el orden en que aparecen: `carpeta/ (N): a, b, c, …`. La
/// profundidad es la mayor que deja las carpetas que entran en `tokens`.
fn grouped(paths: &[String], budget: usize, tokens: usize) -> String {
    let max_groups = (GROUPS_PER_1000 * tokens / 1000).max(10);
    let examples = if tokens >= 2000 {
        EXAMPLES_MASSIVE
    } else {
        EXAMPLES
    };
    let key = |p: &str, depth: usize| -> String {
        let p = p.trim_end_matches('/');
        let parent: Vec<&str> = match p.rsplit_once('/') {
            Some((dir, _)) => dir.split('/').collect(),
            None => vec![],
        };
        if parent.is_empty() {
            ".".to_owned()
        } else {
            parent[..depth.min(parent.len())].join("/")
        }
    };
    let depth = (1..=6)
        .rev()
        .find(|&d| {
            paths
                .iter()
                .map(|p| key(p, d))
                .collect::<HashSet<_>>()
                .len()
                <= max_groups
        })
        .unwrap_or(1);
    let mut order: Vec<String> = vec![];
    let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for p in paths {
        let k = key(p, depth);
        if !groups.contains_key(&k) {
            order.push(k.clone());
        }
        groups.entry(k).or_default().push(p);
    }
    let mut text = format!(
        "-- {} in {} (grouped by folder):\n",
        page::plural(paths.len(), "path", "paths"),
        page::plural(order.len(), "folder", "folders")
    );
    let mut shown = 0;
    for k in &order {
        let members = &groups[k];
        let names: Vec<&str> = members
            .iter()
            .take(examples)
            .map(|p| p.trim_end_matches('/').rsplit('/').next().unwrap_or(p))
            .collect();
        let more = if members.len() > examples {
            ", …"
        } else {
            ""
        };
        let line = format!("{k}/ ({}): {}{more}\n", members.len(), names.join(", "));
        if text.chars().count() + line.chars().count() > budget {
            break;
        }
        text.push_str(&line);
        shown += 1;
    }
    if shown < order.len() {
        text.push_str(&format!(
            "-- {} more\n",
            page::plural(order.len() - shown, "folder", "folders")
        ));
    }
    text
}
