//! Lo que sale de una salida antes de achicarla: las carpetas de dependencias y lo que el agente
//! ya vio hace poco.
use std::collections::BTreeMap;

use super::super::found::{Found, Output};
use super::super::page;
use crate::memory::recent::{Kind, Recent};

/// Carpetas de dependencias, de compilación o de herramientas: casi nunca son lo que se busca y
/// llenan la salida.
const NOISE_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    "__pycache__",
    ".venv",
    "venv",
    ".next",
    ".cache",
    ".gradle",
    "bower_components",
];

/// Saca las rutas bajo carpetas de ruido y deja un aviso por carpeta; devuelve cuántas sacó.
pub(super) fn hide_noise(out: &mut Output) -> usize {
    let mut by_dir: BTreeMap<String, usize> = BTreeMap::new();
    let mut keep = |path: &str| match noise_dir(path) {
        Some(dir) => {
            *by_dir.entry(dir).or_default() += 1;
            false
        }
        None => true,
    };
    out.found.retain_paths(&mut keep);
    for (dir, n) in &by_dir {
        out.notes.push(format!(
            "-- omitted {} under {dir} (dependencies or build output)",
            page::plural(*n, "line", "lines")
        ));
    }
    by_dir.values().sum()
}

/// La carpeta de ruido que contiene `path` (`web/node_modules/`), si hay una.
pub(super) fn noise_dir(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    let i = parts[..parts.len().saturating_sub(1)]
        .iter()
        .position(|p| NOISE_DIRS.contains(p))?;
    Some(format!("{}/", parts[..=i].join("/")))
}

/// Saca de `out` lo que este agente ya vio; devuelve cuánto queda y hace cuánto se vio lo más
/// reciente de lo sacado (`None` si no se sacó nada).
pub(super) fn drop_shown(out: &mut Output, recent: &Recent) -> (usize, Option<u64>) {
    let mut youngest: Option<u64> = None;
    let mut unseen = |path: &str| match recent.age(Kind::Shown, path) {
        Some(age) => {
            youngest = Some(youngest.map_or(age, |y| y.min(age)));
            false
        }
        None => true,
    };
    let left = out.found.retain_paths(&mut unseen);
    (left, youngest)
}

/// Las rutas que quedaron a la vista en `body`: enteras o como ejemplo de su carpeta
/// (`src/a/ (12): x.rs, y.rs, …`). De las coincidencias cuenta el archivo.
pub(super) fn shown_paths(out: &Output, body: &str) -> Vec<String> {
    let groups: Vec<(&str, Vec<&str>)> = body
        .lines()
        .filter_map(|l| {
            let (dir, rest) = l.split_once("/ (")?;
            let (_, names) = rest.split_once("): ")?;
            Some((dir, names.split(", ").collect()))
        })
        .collect();
    let in_group = |path: &str| {
        let (dir, name) = path.rsplit_once('/').unwrap_or((".", path));
        groups.iter().any(|(d, names)| {
            (*d == dir || dir.starts_with(&format!("{d}/"))) && names.contains(&name)
        })
    };
    // los grupos por carpeta solo existen en listas de rutas
    let grouped = matches!(out.found, Found::Files(_));
    let mut paths: Vec<String> = out
        .found
        .paths()
        .into_iter()
        .filter(|p| body.contains(p) || (grouped && in_group(p)))
        .map(str::to_owned)
        .collect();
    paths.sort();
    paths.dedup();
    paths
}
