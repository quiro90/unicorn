//! Enumeración de archivos: `.gitignore` (sin exigir repo), ocultos y
//! filtros `--include`/`--exclude`. Un comprimido suma sus
//! entradas como archivos virtuales (`backup.zip/src/a.rs`).
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Instant;

use anyhow::{Result, bail};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::{Match, WalkBuilder, WalkState};

use crate::content::{self, Target, archive};
use crate::exclude::Exclusions;
use crate::model::{Filters, Query};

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
    /// El archivo está dentro de un comprimido: `abs`, `rel` y `display` llevan la ruta virtual
    /// (`backup.zip/src/a.rs`) y la fecha es la del comprimido.
    pub inside: Option<Inside>,
}

/// Dónde está un archivo que vive dentro de un comprimido.
#[derive(Debug, Clone)]
pub struct Inside {
    pub archive: PathBuf,
    /// Ruta interna con `/`.
    pub name: String,
    /// El comprimido pasa los topes de contenido: se lista, pero no se lee al buscar.
    pub readable: bool,
}

/// Nanosegundos desde la época Unix de una fecha de modificación.
pub fn mtime_nanos(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
}

/// Segundos desde la época Unix (0 si el reloj está antes de 1970).
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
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

pub(crate) fn to_slash(p: &Path) -> String {
    p.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Separa una lista con comas (`"*.md,archived/"`); `\,` es una coma literal.
pub fn split_list(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = v.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&',') => {
                cur.push(',');
                chars.next();
            }
            ',' => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

/// `rel` relativa a `root` comparando componentes (sin distinguir mayúsculas en Windows).
pub(crate) fn strip_root(abs: &Path, root: &Path) -> Option<String> {
    let mut a = abs.components();
    for r in root.components() {
        let x = a.next()?;
        let same = if cfg!(windows) {
            x.as_os_str()
                .to_string_lossy()
                .eq_ignore_ascii_case(&r.as_os_str().to_string_lossy())
        } else {
            x == r
        };
        if !same {
            return None;
        }
    }
    Some(to_slash(a.as_path()))
}

/// Un patrón de `--include`/`--exclude` llevado a un glob relativo a `root`.
///
/// - `\` pasa a `/` en Windows.
/// - `./x`, `../x` y las rutas absolutas son rutas del sistema: se resuelven contra el
///   directorio actual y se anclan a la raíz (`/x`). Fuera de la raíz: `None`.
/// - El resto es un glob de `.gitignore` y queda igual.
fn normalize_pattern(raw: &str, root: &Path, cwd: &Path) -> Option<String> {
    let s = if cfg!(windows) {
        raw.replace('\\', "/")
    } else {
        raw.to_string()
    };
    let fs_path = s == "."
        || s == ".."
        || s.starts_with("./")
        || s.starts_with("../")
        || Path::new(&s).is_absolute()
        || (!cfg!(windows) && s.starts_with('/') && Path::new(&s).starts_with(root));
    if !fs_path {
        return Some(s);
    }
    let dir_only = s.ends_with('/');
    let abs = normalize(&cwd.join(&s));
    // con enlaces en el camino (macOS: `/var` → `/private/var`) se comparan las rutas reales
    let rel = strip_root(&abs, root).or_else(|| {
        let real = std::fs::canonicalize(&abs).ok()?;
        strip_root(&real, &std::fs::canonicalize(root).ok()?)
    })?;
    if rel.is_empty() {
        // la raíz entera: todo
        return Some("**".into());
    }
    Some(format!("/{rel}{}", if dir_only { "/" } else { "" }))
}

/// Patrones pedidos ya separados por comas, en el orden en que se escribieron.
struct Patterns {
    include: Vec<String>,
    exclude: Vec<String>,
}

impl Patterns {
    fn new(q: &Query) -> Self {
        let split = |v: &[String]| v.iter().flat_map(|g| split_list(g)).collect();
        Self {
            include: split(&q.include),
            exclude: split(&q.exclude),
        }
    }

    fn is_empty(&self) -> bool {
        self.include.is_empty() && self.exclude.is_empty()
    }

    fn all(&self) -> impl Iterator<Item = &String> {
        self.include.iter().chain(&self.exclude)
    }
}

/// Lo que se cuenta mientras se recorre, compartido por los hilos y las raíces.
struct FilterStats {
    /// Un indicador por patrón (`include` y luego `exclude`): coincidió con algo.
    hits: Vec<AtomicBool>,
    files: AtomicUsize,
    dirs: AtomicUsize,
    /// Entradas recorridas (archivos y directorios).
    entries: AtomicUsize,
    /// Se venció el plazo y se dejó de recorrer.
    partial: AtomicBool,
}

/// Filtros del usuario para una raíz. Se evalúan aparte del walker para que un
/// `--include` nunca reactive archivos ignorados por `.gitignore`.
///
/// Se arma sobre `Gitignore` (lo mismo que usa `Override`, invertido) para saber qué
/// patrón coincidió: los `include` son líneas normales y los `exclude`, líneas `!`, así un
/// `exclude` gana sobre un `include` (en `.gitignore` gana la última línea que coincide).
struct UserFilter {
    gi: Option<Gitignore>,
    has_include: bool,
    /// Línea del `Gitignore` (sin `!`) → índice del patrón en `FilterStats::hits`.
    index: HashMap<String, usize>,
}

impl UserFilter {
    /// `None` si algún patrón de ruta queda fuera de esta raíz (otra raíz puede contenerlo).
    fn new(p: &Patterns, root: &Path, cwd: &Path) -> Result<(Self, Vec<Option<String>>)> {
        let mut norm = Vec::new();
        for raw in p.all() {
            norm.push(normalize_pattern(raw, root, cwd));
        }
        if p.is_empty() {
            return Ok((
                Self {
                    gi: None,
                    has_include: false,
                    index: HashMap::new(),
                },
                norm,
            ));
        }
        let mut b = GitignoreBuilder::new(".");
        let mut index = HashMap::new();
        let mut has_include = false;
        for (i, n) in norm.iter().enumerate() {
            let Some(g) = n else { continue };
            let is_include = i < p.include.len();
            let (flag, line) = if is_include {
                has_include = true;
                ("--include", g.clone())
            } else {
                ("--exclude", format!("!{g}"))
            };
            b.add_line(None, &line).map_err(|e| {
                anyhow::anyhow!("invalid {flag} glob '{}': {e}", p.all().nth(i).unwrap())
            })?;
            index.insert(g.clone(), i);
        }
        Ok((
            Self {
                gi: Some(b.build()?),
                has_include,
                index,
            },
            norm,
        ))
    }

    fn hit(&self, glob: &ignore::gitignore::Glob, stats: &FilterStats) {
        let key = glob.original().trim_start_matches('!');
        if let Some(&i) = self.index.get(key) {
            stats.hits[i].store(true, Ordering::Relaxed);
        }
    }

    /// El directorio queda fuera por un `--exclude`: no se entra en él.
    fn prunes(&self, rel: &str, stats: &FilterStats) -> bool {
        let Some(gi) = &self.gi else { return false };
        match gi.matched(rel, true) {
            Match::Whitelist(g) => {
                self.hit(g, stats);
                stats.dirs.fetch_add(1, Ordering::Relaxed);
                true
            }
            Match::Ignore(g) => {
                self.hit(g, stats);
                false
            }
            Match::None => false,
        }
    }

    fn allows(&self, rel: &str, stats: &FilterStats) -> bool {
        let Some(gi) = &self.gi else { return true };
        // la carpeta que contiene al archivo también cuenta: `--include docs/` trae todo lo de adentro
        let ok = match gi.matched_path_or_any_parents(rel, false) {
            Match::Whitelist(g) => {
                self.hit(g, stats);
                false
            }
            Match::Ignore(g) => {
                self.hit(g, stats);
                true
            }
            Match::None => !self.has_include,
        };
        if !ok {
            stats.files.fetch_add(1, Ordering::Relaxed);
        }
        ok
    }
}

/// `--prefer`: rutas que la búsqueda sube en el orden sin quitar nada. Mismas formas de ruta
/// que `--include`/`--exclude`, normalizadas contra la primera raíz de búsqueda.
#[derive(Debug, Clone, Default)]
pub struct Prefer {
    gi: Option<Gitignore>,
    /// Patrones ya normalizados (para `FILTER`).
    pub applied: Vec<String>,
}

impl Prefer {
    pub fn new(values: &[String], root: &Path) -> Result<Self> {
        let raw: Vec<String> = values.iter().flat_map(|v| split_list(v)).collect();
        if raw.is_empty() {
            return Ok(Self::default());
        }
        let cwd = std::env::current_dir()
            .ok()
            .map(|c| normalize(&c))
            .unwrap_or_else(|| PathBuf::from("."));
        let root_abs = normalize(&std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()));
        let mut b = GitignoreBuilder::new(".");
        let mut applied = Vec::new();
        for r in &raw {
            let Some(g) = normalize_pattern(r, &root_abs, &cwd) else {
                bail!("--prefer outside the search: {r} (not inside --path)");
            };
            b.add_line(None, &g)
                .map_err(|e| anyhow::anyhow!("invalid --prefer glob '{r}': {e}"))?;
            applied.push(g);
        }
        Ok(Self {
            gi: Some(b.build()?),
            applied,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.gi.is_none()
    }

    /// `rel`, relativa a la raíz, o algún directorio que la contiene coincide.
    pub fn matches(&self, rel: &str) -> bool {
        self.gi
            .as_ref()
            .is_some_and(|gi| gi.matched_path_or_any_parents(rel, false).is_ignore())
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
    exclusions: &'a Exclusions,
    stats: &'a FilterStats,
    cwd: Option<&'a Path>,
    deadline: Option<Instant>,
}

impl Scan<'_> {
    /// El archivo de una entrada del recorrido si pasa los filtros.
    fn accept(&self, entry: &ignore::DirEntry) -> Option<SourceFile> {
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            return None;
        }
        let path = entry.path();
        let rel = if self.root_is_file {
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            to_slash(path.strip_prefix(self.root).unwrap_or(path))
        };
        if rel.is_empty() || !self.filter.allows(&rel, self.stats) {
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
            inside: None,
        })
    }
}

/// La entrada está excluida. La raíz no se juzga: alguien la nombró.
fn is_excluded_entry(e: &ignore::DirEntry, exclusions: &Exclusions) -> bool {
    e.depth() > 0 && exclusions.hides(e.path(), e.file_type().is_some_and(|t| t.is_dir()))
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
                scan.stats.entries.fetch_add(1, Ordering::Relaxed);
                if scan.deadline.is_some_and(|d| Instant::now() >= d) {
                    scan.stats.partial.store(true, Ordering::Relaxed);
                    return WalkState::Quit;
                }
                if is_excluded_entry(&entry, scan.exclusions) {
                    return WalkState::Skip;
                }
                if entry.depth() > 0
                    && entry.file_type().is_some_and(|t| t.is_dir())
                    && let Ok(rel) = entry.path().strip_prefix(scan.root)
                    && scan.filter.prunes(&to_slash(rel), scan.stats)
                {
                    return WalkState::Skip;
                }
                if let Some(file) = scan.accept(&entry) {
                    let named = entry.depth() == 0;
                    let inner = expand(&file, named, "", scan);
                    // el receptor vive hasta el final del recorrido
                    let _ = tx.send(file);
                    for f in inner {
                        let _ = tx.send(f);
                    }
                }
                WalkState::Continue
            })
        });
    drop(tx);
    rx.into_iter().collect()
}

/// Entradas de `file` si es un comprimido, bajo `prefix` (vacío = todas), con los mismos filtros
/// que un archivo real. `named`: la IA nombró el comprimido, así que se abre aunque sea grande.
fn expand(file: &SourceFile, named: bool, prefix: &str, scan: &Scan) -> Vec<SourceFile> {
    if !archive::expands(&file.rel, file.size, named) {
        return vec![];
    }
    let Ok(listing) = archive::list(&file.abs) else {
        return vec![];
    };
    listing
        .under(prefix)
        .map(|e| SourceFile {
            abs: file.abs.join(&e.name),
            rel: format!("{}/{}", file.rel, e.name),
            display: format!("{}/{}", file.display, e.name),
            size: e.size,
            mtime: file.mtime,
            inside: Some(Inside {
                archive: file.abs.clone(),
                name: e.name.clone(),
                readable: !listing.names_only,
            }),
        })
        .filter(|f| !scan.exclusions.hides(&f.abs, false))
        .filter(|f| scan.filter.allows(&f.rel, scan.stats))
        .collect()
}

/// Una raíz que apunta dentro de un comprimido (`backup.zip/src`): sus entradas.
fn virtual_root(archive: &Path, prefix: &str, scan: &Scan) -> Vec<SourceFile> {
    let Ok(meta) = std::fs::metadata(archive) else {
        return vec![];
    };
    let file = SourceFile {
        abs: archive.to_path_buf(),
        rel: archive
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        display: display_path(archive, scan.cwd),
        size: meta.len(),
        mtime: mtime_nanos(&meta),
        inside: None,
    };
    expand(&file, true, prefix, scan)
}

/// Los documentos y comprimidos bajo `roots` (con esas reglas de ocultos, ignore y
/// profundidad), en orden de ruta. Un recorrido en paralelo que solo mira nombres: el motor
/// interno trabaja después sobre esta lista sin volver a recorrer el árbol.
pub fn opaque_files(
    roots: &[PathBuf],
    hidden: bool,
    ignore: bool,
    max_depth: Option<usize>,
    exclusions: &Exclusions,
) -> Vec<PathBuf> {
    let Some((first, rest)) = roots.split_first() else {
        return vec![];
    };
    let mut builder = WalkBuilder::new(first);
    for r in rest {
        builder.add(r);
    }
    builder
        .hidden(!hidden)
        .git_ignore(ignore)
        .git_exclude(ignore)
        .git_global(ignore)
        .ignore(ignore)
        .parents(ignore)
        .require_git(false)
        .max_depth(max_depth)
        .filter_entry({
            let exclusions = exclusions.clone();
            move |e| !is_excluded_entry(e, &exclusions)
        });
    let (tx, rx) = mpsc::channel();
    builder.build_parallel().run(|| {
        let tx = tx.clone();
        Box::new(move |entry| {
            if let Ok(entry) = entry
                && entry.file_type().is_some_and(|t| t.is_file())
                && content::is_opaque_file(&entry.path().to_string_lossy())
            {
                let _ = tx.send(entry.into_path());
            }
            WalkState::Continue
        })
    });
    drop(tx);
    let mut files: Vec<PathBuf> = rx.into_iter().collect();
    files.sort();
    files
}

pub fn walk(q: &Query) -> Result<Vec<SourceFile>> {
    Ok(walk_filtered(q)?.0)
}

/// Recorre las raíces de la consulta y devuelve también qué filtros se aplicaron
/// (`None` sin `--include`/`--exclude`).
pub fn walk_filtered(q: &Query) -> Result<(Vec<SourceFile>, Option<Filters>)> {
    let w = walk_all(q, None)?;
    Ok((w.files, w.filters))
}

/// Resultado completo de un recorrido.
pub struct Walked {
    pub files: Vec<SourceFile>,
    pub filters: Option<Filters>,
    /// Entradas recorridas (archivos y directorios).
    pub entries: usize,
    /// Se venció `deadline`: `files` es lo recorrido hasta ahí.
    pub partial: bool,
}

/// Como [`walk_filtered`], con un plazo opcional y los conteos del recorrido.
pub fn walk_all(q: &Query, deadline: Option<Instant>) -> Result<Walked> {
    let patterns = Patterns::new(q);
    let n = patterns.include.len() + patterns.exclude.len();
    let stats = FilterStats {
        hits: (0..n).map(|_| AtomicBool::new(false)).collect(),
        files: AtomicUsize::new(0),
        dirs: AtomicUsize::new(0),
        entries: AtomicUsize::new(0),
        partial: AtomicBool::new(false),
    };
    let exclusions = q.exclusions.clone().unwrap_or_else(Exclusions::defaults);
    let exclusions = exclusions.naming(&q.paths);
    let multi_root = q.paths.len() > 1;
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut files = Vec::new();
    let cwd = std::env::current_dir().ok().map(|c| normalize(&c));
    let cwd_or_dot = cwd.clone().unwrap_or_else(|| PathBuf::from("."));
    // patrón normalizado con que se aplicó cada uno (de la primera raíz que lo contiene)
    let mut applied: Vec<Option<String>> = vec![None; n];
    for root in &q.paths {
        let inner = match content::resolve(root) {
            Target::Disk(_) => None,
            Target::Entry { archive, name } => Some((archive, name)),
            Target::Missing => bail!("path does not exist: {}", root.display()),
        };
        let root_abs = normalize(&std::path::absolute(root).unwrap_or_else(|_| root.clone()));
        let (filter, norm) = UserFilter::new(&patterns, &root_abs, &cwd_or_dot)?;
        for (a, b) in applied.iter_mut().zip(norm) {
            if a.is_none() {
                *a = b;
            }
        }
        let scan = Scan {
            root,
            root_is_file: root.is_file(),
            filter: &filter,
            exclusions: &exclusions,
            stats: &stats,
            cwd: cwd.as_deref(),
            deadline,
        };
        let mut found = match &inner {
            Some((archive, name)) => virtual_root(archive, name, &scan),
            None => scan_root(root, q.hidden, &scan),
        };
        // con varias raíces gana la primera: se decide en orden de ruta, no de hilo
        found.sort_by(|a, b| a.display.cmp(&b.display));
        files.extend(
            found
                .into_iter()
                .filter(|f| seen.insert(dedup_key(&f.abs, multi_root))),
        );
    }
    files.sort_by(|a, b| a.display.cmp(&b.display));
    let entries = stats.entries.load(Ordering::Relaxed);
    let partial = stats.partial.load(Ordering::Relaxed);
    if patterns.is_empty() {
        return Ok(Walked {
            files,
            filters: None,
            entries,
            partial,
        });
    }
    let raw: Vec<&String> = patterns.all().collect();
    if let Some(i) = applied.iter().position(Option::is_none) {
        let flag = if i < patterns.include.len() {
            "--include"
        } else {
            "--exclude"
        };
        bail!(
            "{flag} outside the search: {} (not inside any --path)",
            raw[i]
        );
    }
    let applied: Vec<String> = applied.into_iter().flatten().collect();
    let unmatched = raw
        .iter()
        .zip(&stats.hits)
        .filter(|(_, h)| !h.load(Ordering::Relaxed))
        .map(|(r, _)| (*r).clone())
        .collect();
    let (inc, exc) = applied.split_at(patterns.include.len());
    Ok(Walked {
        files,
        entries,
        partial,
        filters: Some(Filters {
            include: inc.to_vec(),
            exclude: exc.to_vec(),
            excluded_files: stats.files.into_inner(),
            excluded_dirs: stats.dirs.into_inner(),
            unmatched,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_files_follow_the_tool_rules() {
        let root = crate::test_util::TempPath::new("walk-any-opaque");
        fs_write(&root.join("src/a.rs"), "fn a() {}");
        let roots = [root.to_path_buf()];
        let skip = Exclusions::defaults();
        assert!(opaque_files(&roots, false, true, None, &skip).is_empty());
        // un docx en una carpeta ignorada: rg no lo ve, find sí
        fs_write(
            &root.join(".gitignore"),
            "out/
",
        );
        fs_write(&root.join("out/informe.docx"), "x");
        assert!(opaque_files(&roots, false, true, None, &skip).is_empty());
        assert_eq!(
            opaque_files(&roots, false, false, None, &skip),
            [root.join("out").join("informe.docx")]
        );
        // profundidad: `ls` (1) no baja a `out/`
        assert!(opaque_files(&roots, false, false, Some(1), &skip).is_empty());
        fs_write(&root.join("backup.tgz"), "x");
        assert_eq!(
            opaque_files(&roots, false, true, Some(1), &skip),
            [root.join("backup.tgz")]
        );
    }

    fn fs_write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn formerly_sensitive_files_are_walked_and_read() {
        let root = crate::test_util::TempPath::new("walk-formerly-sensitive");
        let files = [
            ".env",
            ".env.local",
            ".env.example",
            "cert.pem",
            "dev.key",
            "id_rsa",
            "credentials.json",
        ];
        for name in files {
            fs_write(&root.join(name), "contenido");
        }
        // `.git` y `.unicorn` están entre las exclusiones por defecto
        fs_write(&root.join(".git/config"), "core");
        fs_write(&root.join(".unicorn/state"), "state");

        let mut q = Query::new("");
        q.paths = vec![root.to_path_buf()];
        q.hidden = true;
        let walked = walk_all(&q, None).unwrap();
        let rels: Vec<&str> = walked.files.iter().map(|f| f.rel.as_str()).collect();
        for name in files {
            assert!(rels.contains(&name), "falta {name} en {rels:?}");
        }
        assert!(
            !rels
                .iter()
                .any(|r| r.starts_with(".git/") || r.starts_with(".unicorn/")),
            "no debe entrar en .git ni .unicorn: {rels:?}"
        );

        // lectura directa apuntando a `.env`
        let mut direct = Query::new("");
        direct.paths = vec![root.join(".env")];
        let direct_walked = walk_all(&direct, None).unwrap();
        assert_eq!(direct_walked.files.len(), 1);
        assert_eq!(direct_walked.files[0].rel, ".env");
    }

    #[test]
    fn gitignore_still_applies_to_env_in_broad_walk_but_not_direct_read() {
        let root = crate::test_util::TempPath::new("walk-gitignore-env");
        fs_write(&root.join(".gitignore"), ".env\n");
        fs_write(&root.join(".env"), "PORT=8080\n");
        fs_write(&root.join("app.rs"), "fn main() {}\n");

        let mut broad = Query::new("");
        broad.paths = vec![root.to_path_buf()];
        broad.hidden = true;
        let rels: Vec<String> = walk_all(&broad, None)
            .unwrap()
            .files
            .into_iter()
            .map(|f| f.rel)
            .collect();
        assert!(!rels.iter().any(|r| r == ".env"), "{rels:?}");
        assert!(rels.iter().any(|r| r == "app.rs"), "{rels:?}");

        let mut direct = Query::new("");
        direct.paths = vec![root.join(".env")];
        let direct_walked = walk_all(&direct, None).unwrap();
        assert_eq!(direct_walked.files.len(), 1);
        assert_eq!(direct_walked.files[0].rel, ".env");
    }

    #[test]
    fn archive_exposes_env_and_key_entries() {
        use std::io::Write;
        let root = crate::test_util::TempPath::new("walk-archive-env");
        let zip_path = root.join("bundle.zip");
        std::fs::create_dir_all(&*root).unwrap();
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut w = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file(".env", opts).unwrap();
        w.write_all(b"PORT=3000\n").unwrap();
        w.start_file("app.key", opts).unwrap();
        w.write_all(b"dummy\n").unwrap();
        w.finish().unwrap();

        let mut q = Query::new("");
        q.paths = vec![zip_path];
        let rels: Vec<String> = walk_all(&q, None)
            .unwrap()
            .files
            .into_iter()
            .map(|f| f.rel)
            .collect();
        assert!(rels.iter().any(|r| r.ends_with("/.env")), "{rels:?}");
        assert!(rels.iter().any(|r| r.ends_with("/app.key")), "{rels:?}");
    }

    #[test]
    fn a_named_folder_is_walked_even_if_it_is_excluded() {
        let root = crate::test_util::TempPath::new("walk-named-excluded");
        fs_write(&root.join(".git/config"), "core");
        fs_write(&root.join("dist/a.rs"), "fn a() {}");
        fs_write(&root.join("src/b.rs"), "fn b() {}");
        let walk = |path: &Path, globs: &[&str]| -> Vec<String> {
            let globs: Vec<String> = globs.iter().map(|g| g.to_string()).collect();
            let mut q = Query::new("");
            q.paths = vec![path.to_path_buf()];
            q.exclusions = Some(Exclusions::new(&globs, &root));
            let files = walk_all(&q, None).unwrap().files;
            files.into_iter().map(|f| f.rel).collect()
        };
        assert_eq!(walk(&root, &["dist/", ".git/"]), ["src/b.rs"]);
        assert_eq!(walk(&root.join(".git"), &["dist/", ".git/"]), ["config"]);
        // nada queda fijo: sin exclusiones se recorre todo
        assert_eq!(walk(&root, &[]).len(), 3);
    }
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    #[test]
    fn lists_split_on_unescaped_commas() {
        assert_eq!(split_list("*.md, archived/ ,"), ["*.md", "archived/"]);
        assert_eq!(split_list(r"a\,b.txt,c"), ["a,b.txt", "c"]);
    }

    #[test]
    fn filesystem_paths_are_anchored_to_the_root() {
        let root = Path::new(if cfg!(windows) {
            "C:/p/root"
        } else {
            "/p/root"
        });
        let cwd = root.join("lib");
        let n = |s: &str| normalize_pattern(s, root, &cwd);
        assert_eq!(n("*.md").as_deref(), Some("*.md"));
        assert_eq!(n("docs/archived").as_deref(), Some("docs/archived"));
        assert_eq!(n("./x").as_deref(), Some("/lib/x"));
        assert_eq!(n("../docs/").as_deref(), Some("/docs/"));
        assert_eq!(n("../../other"), None);
        let abs = format!("{}/docs", root.display());
        assert_eq!(n(&abs).as_deref(), Some("/docs"));
    }
}
