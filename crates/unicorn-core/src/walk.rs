//! Enumeración de archivos: `.gitignore` (sin exigir repo), ocultos fuera,
//! exclusiones sensibles fijas y filtros `--include`/`--exclude`.
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;

use anyhow::{Result, bail};
use ignore::overrides::{Override, OverrideBuilder};
use ignore::{WalkBuilder, WalkState};

use crate::model::Query;

/// Tamaño máximo de archivo legible (1 MB).
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub abs: PathBuf,
    /// Relativa a la raíz de búsqueda, separador `/` (filtros y `map`).
    pub rel: String,
    /// Ruta de salida: relativa al directorio actual si está dentro de él;
    /// si no, absoluta. Separador `/`. Sirve para abrir el archivo directamente.
    pub display: String,
    /// Tamaño en bytes según el recorrido (sin otra llamada al sistema).
    pub size: u64,
    /// Última modificación en nanosegundos desde la época Unix (0 si no se conoce).
    pub mtime: i64,
}

/// Nanosegundos desde la época Unix de una fecha de modificación.
pub fn mtime_nanos(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
}

/// Normaliza `.`/`..` de forma léxica (sin tocar el sistema de archivos).
pub(crate) fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn display_path(path: &Path, cwd: Option<&Path>) -> String {
    let abs = normalize(&std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()));
    if let Some(rel) = cwd.and_then(|c| abs.strip_prefix(c).ok()) {
        return to_slash(rel);
    }
    abs.to_string_lossy().replace('\\', "/")
}

/// Ruta de salida de `path` respecto al directorio actual: la misma que dan los resultados de
/// la búsqueda.
pub(crate) fn display_in_cwd(path: &Path) -> String {
    let cwd = std::env::current_dir().ok().map(|c| normalize(&c));
    display_path(path, cwd.as_deref())
}

fn is_excluded_dir(name: &str) -> bool {
    name == ".git" || name == ".unicorn"
}

/// Archivos sensibles que nunca se leen (sin flag para desactivarlo).
pub fn is_sensitive_file(name: &str) -> bool {
    let n = name.to_lowercase();
    n == ".env"
        || n.starts_with(".env.")
        || [".pem", ".key", ".p12", ".pfx", ".keystore"]
            .iter()
            .any(|e| n.ends_with(e))
        || n.starts_with("id_rsa")
        || n.starts_with("id_ed25519")
        || n.starts_with("credentials")
}

/// La ruta pasa por `.git` o `.unicorn`, que nunca se leen.
pub(crate) fn path_has_excluded_dir(p: &Path) -> bool {
    p.components()
        .any(|c| matches!(c, Component::Normal(s) if is_excluded_dir(&s.to_string_lossy())))
}

pub(crate) fn to_slash(p: &Path) -> String {
    p.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Filtros del usuario. Se evalúan aparte del walker para que un
/// `--include` nunca reactive archivos ignorados por `.gitignore`.
struct UserFilter {
    ov: Option<Override>,
}

impl UserFilter {
    fn new(q: &Query) -> Result<Self> {
        if q.include.is_empty() && q.exclude.is_empty() {
            return Ok(Self { ov: None });
        }
        let mut b = OverrideBuilder::new(".");
        for g in &q.include {
            b.add(g)
                .map_err(|e| anyhow::anyhow!("glob --include inválido '{g}': {e}"))?;
        }
        for g in &q.exclude {
            b.add(&format!("!{g}"))
                .map_err(|e| anyhow::anyhow!("glob --exclude inválido '{g}': {e}"))?;
        }
        Ok(Self {
            ov: Some(b.build()?),
        })
    }

    fn allows(&self, rel: &str) -> bool {
        let Some(ov) = &self.ov else { return true };
        let p = Path::new(rel);
        // un directorio ancestro excluido excluye todo lo que contiene
        for a in p.ancestors().skip(1).filter(|a| !a.as_os_str().is_empty()) {
            if ov.matched(a, true).is_ignore() {
                return false;
            }
        }
        !ov.matched(p, false).is_ignore()
    }
}

/// Clave para no devolver dos veces un archivo alcanzable desde varias raíces.
/// Con una sola raíz no hay duplicados posibles (no se siguen enlaces), y
/// canonicalizar cada archivo cuesta un `open` por archivo.
fn dedup_key(path: &Path, multi_root: bool) -> PathBuf {
    if multi_root {
        path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    }
}

/// Lo que los hilos del recorrido necesitan para convertir una entrada en archivo.
struct Scan<'a> {
    root: &'a Path,
    /// La raíz es un archivo suelto: su ruta relativa es su nombre.
    root_is_file: bool,
    filter: &'a UserFilter,
    cwd: Option<&'a Path>,
}

impl Scan<'_> {
    /// El archivo de una entrada del recorrido si pasa los filtros.
    fn accept(&self, entry: &ignore::DirEntry) -> Option<SourceFile> {
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            return None;
        }
        let path = entry.path();
        if is_sensitive_file(&entry.file_name().to_string_lossy()) {
            return None;
        }
        let rel = if self.root_is_file {
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            to_slash(path.strip_prefix(self.root).unwrap_or(path))
        };
        if rel.is_empty() || !self.filter.allows(&rel) {
            return None;
        }
        let (size, mtime) = entry
            .metadata()
            .map_or((0, 0), |m| (m.len(), mtime_nanos(&m)));
        Some(SourceFile {
            abs: path.to_path_buf(),
            rel,
            display: display_path(path, self.cwd),
            size,
            mtime,
        })
    }
}

/// Los directorios `.git`/`.unicorn` nunca se recorren.
fn is_excluded_entry(e: &ignore::DirEntry) -> bool {
    e.depth() > 0
        && e.file_type().is_some_and(|t| t.is_dir())
        && is_excluded_dir(&e.file_name().to_string_lossy())
}

/// Recorre una raíz en paralelo (el orden de salida no está definido).
fn scan_root(root: &Path, hidden: bool, scan: &Scan) -> Vec<SourceFile> {
    let (tx, rx) = mpsc::channel();
    WalkBuilder::new(root)
        .hidden(!hidden)
        .require_git(false)
        .git_global(false)
        .build_parallel()
        .run(|| {
            let tx = tx.clone();
            Box::new(move |entry| {
                let Ok(entry) = entry else {
                    return WalkState::Continue;
                };
                if is_excluded_entry(&entry) {
                    return WalkState::Skip;
                }
                if let Some(file) = scan.accept(&entry) {
                    // el receptor vive hasta el final del recorrido
                    let _ = tx.send(file);
                }
                WalkState::Continue
            })
        });
    drop(tx);
    rx.into_iter().collect()
}

pub fn walk(q: &Query) -> Result<Vec<SourceFile>> {
    let filter = UserFilter::new(q)?;
    let multi_root = q.paths.len() > 1;
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut files = Vec::new();
    let cwd = std::env::current_dir().ok().map(|c| normalize(&c));
    for root in &q.paths {
        if !root.exists() {
            bail!("la ruta no existe: {}", root.display());
        }
        if path_has_excluded_dir(root) {
            continue;
        }
        let scan = Scan {
            root,
            root_is_file: root.is_file(),
            filter: &filter,
            cwd: cwd.as_deref(),
        };
        let mut found = scan_root(root, q.hidden, &scan);
        // con varias raíces gana la primera: se decide en orden de ruta, no de hilo
        found.sort_by(|a, b| a.display.cmp(&b.display));
        files.extend(
            found
                .into_iter()
                .filter(|f| seen.insert(dedup_key(&f.abs, multi_root))),
        );
    }
    files.sort_by(|a, b| a.display.cmp(&b.display));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_names() {
        for n in [
            ".env",
            ".env.local",
            "a.pem",
            "x.KEY",
            "id_rsa",
            "id_rsa.pub",
            "id_ed25519",
            "credentials.json",
            "s.p12",
            "s.pfx",
            "a.keystore",
        ] {
            assert!(is_sensitive_file(n), "{n}");
        }
        for n in ["main.rs", "environment.rs", "keyboard.rs", "monkey.txt"] {
            assert!(!is_sensitive_file(n), "{n}");
        }
    }

    #[test]
    fn excluded_dirs_in_path() {
        assert!(path_has_excluded_dir(Path::new("a/.git/b")));
        assert!(!path_has_excluded_dir(Path::new("a/git/b")));
    }
}
