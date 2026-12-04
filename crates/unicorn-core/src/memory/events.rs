//! Registro de eventos (`memory/events.jsonl`): lo único que la memoria escribe en caliente.
//!
//! Unicorn y el hook agregan una línea por evento (una sola escritura chica en modo append, que
//! varios procesos pueden hacer a la vez) y nunca abren la base. La integración la hacen después
//! el daemon o la exploración, en una transacción corta.
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::store;

/// Tope del registro: si nadie integra (daemon apagado, sin exploraciones), se deja de anotar
/// antes que crecer sin límite.
pub const MAX_BYTES: u64 = 8 * 1024 * 1024;
/// Eventos del mismo proyecto separados por menos de esto son el mismo período de trabajo.
const WINDOW_SECS: u64 = 10 * 60;
/// Más archivos que esto en un período no relaciona nada: es un barrido, no un tema.
const MAX_FILES_TOGETHER: usize = 20;

/// Qué pasó.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Una búsqueda mostró `files` (y quizás sugirió `suggested`).
    Search,
    /// El agente leyó `files`.
    Open,
    /// El agente editó `files`.
    Edit,
}

/// Un evento, con rutas relativas a `root`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub t: u64,
    pub root: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fp: Vec<u32>,
    pub files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggested: Vec<String>,
}

/// Agrega `event` a `path`. Nunca falla hacia afuera: si no se puede, no se anota.
pub fn append(path: &Path, event: &Event) {
    if event.files.is_empty() || std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES) {
        return;
    }
    let Ok(mut line) = serde_json::to_string(event) else {
        return;
    };
    line.push('\n');
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        // una sola escritura: las líneas de dos procesos no se mezclan
        let _ = file.write_all(line.as_bytes());
    }
}

/// Integra el registro en la base y lo vacía. Primero lo renombra, para que lo que se agregue
/// mientras tanto vaya a un registro nuevo; los renombrados que quedaron de una integración
/// cortada se integran también. Devuelve cuántos eventos integró.
pub fn integrate(store: &mut store::Store, path: &Path) -> Result<usize> {
    let pending = take(path);
    let mut events = Vec::new();
    for file in &pending {
        if let Ok(text) = std::fs::read_to_string(file) {
            events.extend(text.lines().filter_map(|l| serde_json::from_str(l).ok()));
        }
    }
    let count = events.len();
    store.write(|c| apply(c, events))?;
    // recién después de guardar: si algo falla, quedan para la próxima integración
    for file in &pending {
        let _ = std::fs::remove_file(file);
    }
    Ok(count)
}

/// El registro renombrado más los pendientes de antes (`events.*.jsonl`).
fn take(path: &Path) -> Vec<PathBuf> {
    let Some(dir) = path.parent() else {
        return vec![];
    };
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("events");
    let taken = dir.join(format!("{stem}.{}.jsonl", std::process::id()));
    let _ = std::fs::rename(path, &taken);
    let prefix = format!("{stem}.");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(std::result::Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".jsonl"))
        })
        .collect();
    files.sort();
    files
}

/// Aplica eventos ya leídos: por proyecto y por período de trabajo.
pub fn apply(c: &Connection, mut events: Vec<Event>) -> Result<()> {
    events.sort_by_key(|e| e.t);
    let mut by_root: BTreeMap<String, Vec<Event>> = BTreeMap::new();
    for e in events {
        by_root.entry(e.root.clone()).or_default().push(e);
    }
    for (root, events) in by_root {
        let since = events.first().map_or(0, |e| e.t);
        for window in windows(&events) {
            apply_window(c, &root, window)?;
        }
        store::decay(c, &root, since)?;
    }
    Ok(())
}

/// Corta eventos ordenados donde hay más de `WINDOW_SECS` entre uno y el siguiente.
fn windows(events: &[Event]) -> Vec<&[Event]> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..=events.len() {
        if i == events.len() || events[i].t.saturating_sub(events[i - 1].t) > WINDOW_SECS {
            out.push(&events[start..i]);
            start = i;
        }
    }
    out
}

fn apply_window(c: &Connection, root: &str, window: &[Event]) -> Result<()> {
    let used: BTreeSet<&String> = window
        .iter()
        .filter(|e| e.kind != Kind::Search)
        .flat_map(|e| &e.files)
        .collect();
    let last = window.last().map_or(0, |e| e.t);
    if (2..=MAX_FILES_TOGETHER).contains(&used.len()) {
        let used: Vec<String> = used.iter().map(|s| (*s).clone()).collect();
        store::add_use(c, root, &used, last)?;
    }
    for (i, search) in window.iter().enumerate() {
        if search.kind != Kind::Search {
            continue;
        }
        let after: Vec<&String> = window[i + 1..]
            .iter()
            .filter(|e| e.kind != Kind::Search)
            .flat_map(|e| &e.files)
            .collect();
        // la búsqueda terminó en lo que mostró y después se abrió; si no abrió nada de eso,
        // en lo primero que se abrió
        let shown: Vec<&String> = after
            .iter()
            .copied()
            .filter(|f| search.files.contains(f))
            .collect();
        let ended: Vec<&String> = if shown.is_empty() {
            after.first().copied().into_iter().collect()
        } else {
            shown
        };
        for file in ended {
            store::add_query(c, root, &search.fp, file, search.t)?;
        }
        if let Some(anchor) = search.files.first() {
            for s in &search.suggested {
                store::mark_suggestion(c, root, anchor, s, after.contains(&s))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    fn event(t: u64, root: &str, kind: Kind, files: &[&str]) -> Event {
        Event {
            t,
            root: root.to_owned(),
            kind,
            fp: vec![],
            files: files.iter().map(|f| (*f).to_owned()).collect(),
            suggested: vec![],
        }
    }

    fn setup(tmp: &Path, names: &[&str]) -> (store::Store, String) {
        let root = tmp.join("repo");
        for n in names {
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join(n), "x").unwrap();
        }
        (
            store::Store::open(&tmp.join("relations.db")).unwrap(),
            root.to_string_lossy().to_string(),
        )
    }

    #[test]
    fn a_search_followed_by_an_open_ends_in_that_file() {
        let tmp = TempPath::new("mem-ev-search");
        let (mut s, r) = setup(&tmp, &["auth.rs", "ws.rs"]);
        let mut search = event(10, &r, Kind::Search, &["ws.rs", "auth.rs"]);
        search.fp = vec![7, 8];
        let events = vec![search, event(20, &r, Kind::Open, &["auth.rs"])];
        s.write(|c| apply(c, events)).unwrap();
        let found = store::by_query(s.conn(), &r, &[7, 8], 3).unwrap();
        assert_eq!(found[0].0, "auth.rs");
    }

    #[test]
    fn files_used_in_the_same_period_relate_and_far_ones_do_not() {
        let tmp = TempPath::new("mem-ev-window");
        let (mut s, r) = setup(&tmp, &["a", "b", "c"]);
        let events = vec![
            event(10, &r, Kind::Open, &["a"]),
            event(30, &r, Kind::Edit, &["b"]),
            event(10_000, &r, Kind::Open, &["c"]),
        ];
        s.write(|c| apply(c, events)).unwrap();
        let n = store::neighbors(s.conn(), &r, "a", 5).unwrap();
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].path, "b");
    }

    #[test]
    fn an_ignored_suggestion_counts_against_the_pair() {
        let tmp = TempPath::new("mem-ev-ignored");
        let (mut s, r) = setup(&tmp, &["a", "b"]);
        s.write(|c| store::add_use(c, &r, &["a".into(), "b".into()], 1))
            .unwrap();
        let mut search = event(10, &r, Kind::Search, &["a"]);
        search.suggested = vec!["b".into()];
        s.write(|c| apply(c, vec![search])).unwrap();
        let n = store::neighbors(s.conn(), &r, "a", 5).unwrap();
        assert!(n[0].score < 2.0);
    }

    #[test]
    fn the_log_tolerates_bad_lines_and_is_emptied_once() {
        let tmp = TempPath::new("mem-ev-log");
        let (mut s, r) = setup(&tmp, &["a", "b"]);
        let log = tmp.join("events.jsonl");
        append(&log, &event(10, &r, Kind::Open, &["a"]));
        std::fs::OpenOptions::new()
            .append(true)
            .open(&log)
            .unwrap()
            .write_all(b"{cortado\n")
            .unwrap();
        append(&log, &event(20, &r, Kind::Open, &["b"]));
        assert_eq!(integrate(&mut s, &log).unwrap(), 2);
        assert_eq!(integrate(&mut s, &log).unwrap(), 0);
        let n = store::neighbors(s.conn(), &r, "a", 5).unwrap();
        assert_eq!(n[0].used, 1.0);
    }

    #[test]
    fn a_full_log_takes_no_more_events() {
        let tmp = TempPath::new("mem-ev-full");
        std::fs::create_dir_all(&*tmp).unwrap();
        let log = tmp.join("events.jsonl");
        std::fs::write(&log, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        append(&log, &event(1, "r", Kind::Open, &["a"]));
        assert_eq!(
            std::fs::metadata(&log).unwrap().len(),
            MAX_BYTES + 1,
            "no agrega con el registro lleno"
        );
    }
}
