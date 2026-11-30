//! `unicorn files PATRÓN`: archivos (y directorios) por nombre o ruta, de cualquier tipo, sin leer su
//! contenido. Solo se miran los primeros bytes de los que se listan, para decir si son texto.
//!
//! Un patrón con `*`, `?` o `[` es un glob de `.gitignore` (sin distinguir mayúsculas): sin `/`
//! coincide con el nombre a cualquier profundidad. Si no, son términos partidos como
//! identificadores (`file explorer` → `FileExplorer.exe`, `file_explorer/`): todos tienen que
//! estar en la ruta y el nombre pesa más que los directorios.
use std::collections::BTreeMap;
use std::io::Read;
use std::time::Instant;

use anyhow::{Result, bail};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::Serialize;

use crate::model::{Filters, Query};
use crate::tokenize::tokenize;
use crate::walk::{MAX_FILE_BYTES, SourceFile, walk_all};

/// Bytes iniciales que se miran para decidir si un archivo listado es binario.
const PROBE_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct NameHit {
    /// Ruta de salida; los directorios terminan en `/`.
    pub path: String,
    /// `text`, `binary`, `large`, `unreadable` o `dir`.
    pub kind: &'static str,
    pub size: u64,
    /// Nanosegundos desde la época Unix (0 en directorios).
    pub mtime: i64,
    /// Archivos dentro (solo directorios).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Names {
    pub patterns: Vec<String>,
    pub items: Vec<NameHit>,
    /// Coincidencias en total (antes de `--limit` y del presupuesto).
    pub found: usize,
    /// Entradas recorridas.
    pub walked: usize,
    /// Se venció `--timeout`: lo que hay es lo recorrido hasta ahí.
    pub partial: bool,
    pub ms: u128,
}

enum Pattern {
    Glob(Gitignore),
    Terms(Vec<String>),
}

impl Pattern {
    fn new(raw: &str) -> Result<Self> {
        if raw.contains(['*', '?', '[']) {
            let mut b = GitignoreBuilder::new(".");
            b.case_insensitive(true)?;
            b.add_line(None, raw)
                .map_err(|e| anyhow::anyhow!("glob inválido '{raw}': {e}"))?;
            return Ok(Self::Glob(b.build()?));
        }
        let terms: Vec<String> = raw
            .split_whitespace()
            .map(|w| w.to_lowercase())
            .filter(|w| !w.is_empty())
            .collect();
        if terms.is_empty() {
            bail!("patrón vacío");
        }
        Ok(Self::Terms(terms))
    }

    /// Puntuación de `rel` (relativa a la raíz); `None` si no coincide.
    fn score(&self, rel: &str, is_dir: bool) -> Option<f32> {
        let name = rel.rsplit('/').next().unwrap_or(rel);
        match self {
            Self::Glob(gi) => {
                if gi.matched(name, is_dir).is_ignore() || gi.matched(rel, is_dir).is_ignore() {
                    Some(2.0)
                } else {
                    None
                }
            }
            Self::Terms(terms) => {
                let name_l = name.to_lowercase();
                let rel_l = rel.to_lowercase();
                let name_toks = tokenize(name);
                let path_toks = tokenize(rel);
                let mut total = 0.0;
                for t in terms {
                    let s = if name_toks.iter().any(|x| x == t) {
                        2.0
                    } else if name_l.contains(t.as_str()) {
                        1.5
                    } else if path_toks.iter().any(|x| x == t) || rel_l.contains(t.as_str()) {
                        0.5
                    } else {
                        return None;
                    };
                    total += s;
                }
                Some(total / terms.len() as f32)
            }
        }
    }
}

fn best(patterns: &[Pattern], rel: &str, is_dir: bool) -> Option<f32> {
    patterns
        .iter()
        .filter_map(|p| p.score(rel, is_dir))
        .fold(None, |acc: Option<f32>, s| {
            Some(acc.map_or(s, |a| a.max(s)))
        })
}

/// `text`, `binary` o `large`, mirando solo los primeros bytes (`unreadable` si no se puede abrir).
fn kind_of(f: &SourceFile) -> &'static str {
    if f.size > MAX_FILE_BYTES {
        return "large";
    }
    let mut buf = vec![0u8; PROBE_BYTES];
    let Ok(n) = std::fs::File::open(&f.abs).and_then(|mut h| h.read(&mut buf)) else {
        return "unreadable";
    };
    if buf[..n].contains(&0) {
        "binary"
    } else {
        "text"
    }
}

/// Busca por nombre en las raíces de `q` con los filtros de universo (`--include`,
/// `--exclude`). Devuelve también los filtros aplicados.
pub fn find(
    q: &Query,
    raw: &[String],
    limit: usize,
    deadline: Option<Instant>,
) -> Result<(Names, Option<Filters>)> {
    let started = Instant::now();
    let raw: Vec<String> = raw
        .iter()
        .flat_map(|v| crate::walk::split_list(v))
        .collect();
    let patterns = raw
        .iter()
        .map(|r| Pattern::new(r))
        .collect::<Result<Vec<_>>>()?;
    let walked = walk_all(q, deadline)?;
    // (puntuación, profundidad, ruta) → mejor primero, luego lo menos profundo
    let mut hits: Vec<(f32, usize, NameHit)> = Vec::new();
    let mut dirs: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for f in &walked.files {
        if let Some(s) = best(&patterns, &f.rel, false) {
            hits.push((
                s,
                f.rel.matches('/').count(),
                NameHit {
                    path: f.display.clone(),
                    kind: "text",
                    size: f.size,
                    mtime: f.mtime,
                    files: None,
                },
            ));
        }
        // directorios que contienen el archivo (para los que coinciden por nombre)
        let prefix = &f.display[..f.display.len().saturating_sub(f.rel.len())];
        let mut acc = String::new();
        let parts: Vec<&str> = f.rel.split('/').collect();
        for dir in &parts[..parts.len().saturating_sub(1)] {
            if !acc.is_empty() {
                acc.push('/');
            }
            acc.push_str(dir);
            dirs.entry(acc.clone())
                .or_insert_with(|| (format!("{prefix}{acc}/"), 0))
                .1 += 1;
        }
    }
    for (rel, (display, n)) in &dirs {
        if let Some(s) = best(&patterns, rel, true) {
            hits.push((
                s,
                rel.matches('/').count(),
                NameHit {
                    path: display.clone(),
                    kind: "dir",
                    size: 0,
                    mtime: 0,
                    files: Some(*n),
                },
            ));
        }
    }
    hits.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(a.1.cmp(&b.1))
            .then_with(|| a.2.path.cmp(&b.2.path))
    });
    let found = hits.len();
    let by_path: BTreeMap<&str, &SourceFile> = walked
        .files
        .iter()
        .map(|f| (f.display.as_str(), f))
        .collect();
    let items = hits
        .into_iter()
        .take(limit)
        .map(|(_, _, mut h)| {
            if h.kind != "dir"
                && let Some(f) = by_path.get(h.path.as_str())
            {
                h.kind = kind_of(f);
            }
            h
        })
        .collect();
    Ok((
        Names {
            patterns: raw,
            items,
            found,
            walked: walked.entries,
            partial: walked.partial,
            ms: started.elapsed().as_millis(),
        },
        walked.filters,
    ))
}

/// `1.2 MB`, `545 KB`, `12 B`.
pub fn human_size(n: u64) -> String {
    const K: f64 = 1024.0;
    let f = n as f64;
    if f >= K * K * K {
        format!("{:.1} GB", f / (K * K * K))
    } else if f >= K * K {
        format!("{:.1} MB", f / (K * K))
    } else if f >= K {
        format!("{:.0} KB", f / K)
    } else {
        format!("{n} B")
    }
}

/// `AAAA-MM-DD` (UTC) de nanosegundos desde la época Unix.
pub fn ymd(nanos: i64) -> String {
    let days = nanos.div_euclid(86_400 * 1_000_000_000);
    // civil_from_days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{m:02}-{d:02}", if m <= 2 { y + 1 } else { y })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_match_names_case_insensitively() {
        let p = Pattern::new("*explore*").unwrap();
        assert!(p.score("Windows/ExplorerFrame.dll", false).is_some());
        assert!(p.score("bin/explorer.exe", false).is_some());
        assert!(p.score("bin/notepad.exe", false).is_none());
    }

    #[test]
    fn terms_split_like_identifiers_and_prefer_the_name() {
        let p = Pattern::new("file explorer").unwrap();
        let name = p.score("tools/FileExplorer.exe", false).unwrap();
        let dir = p.score("file_explorer/readme.txt", false).unwrap();
        assert!(name > dir, "{name} {dir}");
        assert!(p.score("tools/notes.txt", false).is_none());
    }

    #[test]
    fn sizes_and_dates() {
        assert_eq!(human_size(12), "12 B");
        assert_eq!(human_size(545 * 1024), "545 KB");
        assert_eq!(ymd(0), "1970-01-01");
        assert_eq!(ymd(1_764_460_800 * 1_000_000_000), "2025-11-30");
    }
}
