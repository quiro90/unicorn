//! Una lista de rutas achicada: por el tema si separa, tal cual si entra o agrupada por carpeta
//! usando [`super::super::group_paths`].

use super::super::analyze::{self, Intent};
use super::super::found::Output;
use super::super::group_paths;
use super::super::page;
use super::super::strikes::Tally;
use super::{Level, Page};
use crate::config::Config;
use crate::tokenize::fold;
use crate::tokens::chars_for;

/// El tema ordena rutas solo si separa: coinciden algunas, no casi todas.
const TOPIC_MAX_SHARE: f32 = 0.6;

/// Rutas: ordenadas por el tema si separa con claridad; si no, la lista tal cual si entra, o
/// agrupada por carpeta.
pub(super) fn paths_page(
    out: &Output,
    paths: &[String],
    patterns: &[String],
    topic: &[String],
    config: &Config,
    budget_tokens: usize,
    hid_noise: bool,
) -> Page {
    let limits = &config.output;
    let budget = chars_for(budget_tokens);
    let notes = || {
        out.notes
            .iter()
            .map(|n| format!("{n}\n"))
            .collect::<String>()
    };
    if let Some((items, intent)) = by_topic_with_intent(paths, patterns, topic, config) {
        let head = format!(
            "-- {} (most related first):",
            super::super::plural(paths.len(), "path", "paths")
        );
        let request = page::Request {
            out,
            intent: &intent,
            limits,
            max_lines: usize::MAX,
            tally: &Tally::NEUTRAL,
            policy: page::Policy::Reduce(budget_tokens),
        };
        let (text, shown) = page::paths(&request, &head, &items, None);
        return Page {
            text,
            level: Level::Ranked,
            shown: shown.into_iter().map(|i| items[i].clone()).collect(),
        };
    }
    let listed: String = paths.iter().map(|p| format!("{p}\n")).collect();
    if hid_noise && listed.chars().count() <= budget {
        return Page {
            text: listed + &notes(),
            level: Level::Noise,
            shown: paths.to_vec(),
        };
    }
    let grouped = group_paths::grouped(paths, budget_tokens);
    Page {
        text: grouped.text + &notes(),
        level: Level::Grouped,
        shown: grouped
            .shown
            .into_iter()
            .map(|i| paths[i].clone())
            .collect(),
    }
}

/// `paths` de la más a la menos relacionada con el tema, o `None` si el tema no las separa.
pub(super) fn by_topic(
    paths: &[String],
    patterns: &[String],
    topic: &[String],
    config: &Config,
) -> Option<Vec<String>> {
    by_topic_with_intent(paths, patterns, topic, config).map(|(items, _)| items)
}

fn by_topic_with_intent(
    paths: &[String],
    patterns: &[String],
    topic: &[String],
    config: &Config,
) -> Option<(Vec<String>, Intent)> {
    let intent = separating_topic(paths, patterns, topic)?.configured(config);
    let order = analyze::rank_paths(paths, &intent);
    let items = order.into_iter().map(|i| paths[i].clone()).collect();
    Some((items, intent))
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
