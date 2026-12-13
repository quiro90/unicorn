//! Agrupación de rutas por carpeta para listados grandes que superan el techo de salida.
//!
//! Se comparte entre `run/page.rs` (listados locales sin filtro que superan `output.max_tokens`)
//! y `run/after/paths.rs` (`post-tool`) para mantener una única implementación.

use std::collections::{BTreeMap, HashSet};

use super::plural;
use crate::tokens::chars_for;

/// Carpetas mostradas al agrupar por cada 1000 tokens de presupuesto (una línea de carpeta con
/// sus ejemplos ronda los 30 tokens).
const GROUPS_PER_1000: usize = 30;
/// Nombres de ejemplo por carpeta al agrupar; con presupuestos grandes, más.
const EXAMPLES: usize = 3;
const EXAMPLES_LARGE: usize = 5;

/// El listado agrupado y los índices de las rutas que quedaron nombradas.
pub(super) struct Grouped {
    pub text: String,
    pub shown: Vec<usize>,
}

/// Rutas agrupadas por carpeta, en el orden en que aparecen: `carpeta/ (N): a, b, c, …`.
///
/// Elige la mayor profundidad (`1..=6`) que deja entrar las carpetas dentro de `max_tokens` y,
/// si sobra lugar, nombra más rutas de cada una.
pub(super) fn grouped(paths: &[String], max_tokens: usize) -> Grouped {
    let budget = chars_for(max_tokens);
    let max_groups = (GROUPS_PER_1000 * max_tokens / 1000).max(10);
    let examples = if max_tokens >= 2000 {
        EXAMPLES_LARGE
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
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, p) in paths.iter().enumerate() {
        let k = key(p, depth);
        if !groups.contains_key(&k) {
            order.push(k.clone());
        }
        groups.entry(k).or_default().push(i);
    }
    let head = format!(
        "-- {} in {} (grouped by folder):\n",
        plural(paths.len(), "path", "paths"),
        plural(order.len(), "folder", "folders")
    );
    let name = |i: usize| {
        let p = paths[i].trim_end_matches('/');
        p.rsplit('/').next().unwrap_or(p)
    };
    let line = |k: &str, taken: usize| {
        let members = &groups[k];
        let names: Vec<&str> = members.iter().take(taken).map(|&i| name(i)).collect();
        let more = if members.len() > taken { ", …" } else { "" };
        format!("{k}/ ({}): {}{more}\n", members.len(), names.join(", "))
    };

    // primero todas las carpetas que entran; el espacio que sobra se reparte en más nombres
    let mut used = head.chars().count();
    let mut taken: Vec<usize> = vec![];
    for k in &order {
        let count = groups[k].len().min(examples);
        let len = line(k, count).chars().count();
        if !taken.is_empty() && used + len > budget {
            break;
        }
        used += len;
        taken.push(count);
    }
    fill_names(
        &mut taken,
        &order,
        &groups,
        name,
        budget.saturating_sub(used),
    );

    let mut text = head;
    let mut shown = vec![];
    for (k, &count) in order.iter().zip(&taken) {
        text.push_str(&line(k, count));
        shown.extend(groups[k].iter().take(count));
    }
    if taken.len() < order.len() {
        text.push_str(&format!(
            "-- {} more\n",
            plural(order.len() - taken.len(), "folder", "folders")
        ));
    }
    Grouped { text, shown }
}

/// Un nombre más por carpeta y por vuelta, mientras entren en `room` caracteres.
fn fill_names<'a>(
    taken: &mut [usize],
    order: &[String],
    groups: &BTreeMap<String, Vec<usize>>,
    name: impl Fn(usize) -> &'a str,
    mut room: usize,
) {
    let mut grew = true;
    while grew {
        grew = false;
        for (count, k) in taken.iter_mut().zip(order) {
            let Some(&next) = groups[k].get(*count) else {
                continue;
            };
            let len = name(next).chars().count() + ", ".len();
            if len <= room {
                room -= len;
                *count += 1;
                grew = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spare_room_names_more_paths_and_reports_only_the_named_ones() {
        let paths: Vec<String> = (0..1200).map(|i| format!("src/module_{i:04}.rs")).collect();
        let all = grouped(&paths, 5000);
        assert!(
            all.text.chars().count() > chars_for(4500),
            "{}",
            all.text.len()
        );
        assert!(all.text.chars().count() <= chars_for(5000));
        assert!(all.shown.len() > 500 && all.shown.len() < 1200);
        for &i in &all.shown {
            assert!(all.text.contains(&format!("module_{i:04}.rs")));
        }
        assert_eq!(all.text.matches("module_").count(), all.shown.len());
    }
}
