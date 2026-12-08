//! Estado del índice (`unicorn status`): conteos, obsoletos, tamaño y fecha.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::schema::{SCHEMA_VERSION, meta_get};
use super::write::walk_project;
use super::{FileState, Index};

/// Lenguajes (extensiones) que muestra `status`.
const MAX_LANGUAGES: usize = 8;

#[derive(Debug, Clone)]
pub struct IndexStatus {
    pub db: PathBuf,
    pub root: PathBuf,
    pub files: usize,
    /// Unidades estructurales guardadas (definiciones y cabeceras de tree-sitter).
    pub chunks: usize,
    /// Archivos nuevos y modificados desde el último índice, y borrados.
    pub new: usize,
    pub modified: usize,
    pub removed: usize,
    pub db_bytes: u64,
    /// Extensión y número de archivos, de más a menos.
    pub languages: Vec<(String, usize)>,
    /// Segundos Unix de la última actualización.
    pub indexed_at: Option<i64>,
}

impl IndexStatus {
    pub fn stale(&self) -> usize {
        self.new + self.modified + self.removed
    }
}

/// Lee el estado de la base `db` y lo compara con el disco.
pub fn index_status(db: &Path) -> Result<IndexStatus> {
    let index = Index::open(db)?;
    let files = walk_project(index.root())?;
    let states = index.classify(&files)?;
    let count = |p: fn(&FileState) -> bool| states.iter().filter(|s| p(s)).count();
    let new = count(|s| matches!(s, FileState::New));
    let modified = count(|s| matches!(s, FileState::Modified));
    let total = scalar(&index, "SELECT count(*) FROM files")?;
    let present = states.len() - new;
    Ok(IndexStatus {
        db: db.to_path_buf(),
        root: index.root().to_path_buf(),
        files: total,
        chunks: scalar(
            &index,
            "SELECT (SELECT count(*) FROM chunks) + (SELECT count(*) FROM headers)",
        )?,
        new,
        modified,
        removed: total.saturating_sub(present),
        db_bytes: fs::metadata(db).map_or(0, |m| m.len()),
        languages: languages(&index)?,
        indexed_at: meta_get(&index.conn, "last_index")?.and_then(|v| v.parse().ok()),
    })
}

fn scalar(index: &Index, sql: &str) -> Result<usize> {
    let n: i64 = index.conn.query_row(sql, [], |r| r.get(0))?;
    Ok(usize::try_from(n).unwrap_or(0))
}

fn languages(index: &Index) -> Result<Vec<(String, usize)>> {
    let mut stmt = index
        .conn
        .prepare("SELECT ext, count(*) FROM files GROUP BY ext")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
    let mut counts: HashMap<String, usize> = HashMap::new();
    for row in rows {
        let (ext, n) = row?;
        counts.insert(
            if ext.is_empty() { "(none)".into() } else { ext },
            usize::try_from(n).unwrap_or(0),
        );
    }
    let mut langs: Vec<(String, usize)> = counts.into_iter().collect();
    langs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    langs.truncate(MAX_LANGUAGES);
    Ok(langs)
}

/// Texto de `unicorn status`.
pub fn render_status(s: &IndexStatus) -> String {
    let slash = |p: &Path| p.display().to_string().replace('\\', "/");
    let langs: Vec<String> = s
        .languages
        .iter()
        .map(|(e, n)| format!("{e} {n}"))
        .collect();
    let indexed = s
        .indexed_at
        .map_or_else(|| "unknown".to_string(), format_utc);
    format!(
        "INDEX: {}  schema {}\nROOT: {}\nFILES: {}  CHUNKS: {}  STALE: {} (new {}, modified {}, removed {})\nSIZE: {}  INDEXED: {}\nLANGS: {}\n",
        slash(&s.db),
        SCHEMA_VERSION,
        slash(&s.root),
        s.files,
        s.chunks,
        s.stale(),
        s.new,
        s.modified,
        s.removed,
        format_size(s.db_bytes),
        indexed,
        langs.join(" · "),
    )
}

fn format_size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= MB {
        format!("{:.1} MB", bytes as f64 / MB)
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

/// `AAAA-MM-DD HH:MM:SS UTC` de unos segundos Unix.
fn format_utc(secs: i64) -> String {
    use crate::calendar::{clock, date, day_of};
    format!("{} {} UTC", date(day_of(secs)), clock(secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_unix_seconds_as_utc() {
        assert_eq!(format_utc(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(format_utc(1_000_000_000), "2001-09-09 01:46:40 UTC");
        assert_eq!(format_utc(1_709_164_800), "2024-02-29 00:00:00 UTC");
    }

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(format_size(2048), "2.0 KB");
        assert_eq!(format_size(3 * 1024 * 1024), "3.0 MB");
    }
}
