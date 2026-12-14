//! La forma de la salida: coincidencias `archivo:línea:texto` o una ruta por línea, si son la
//! mayoría y existen en disco. Lo demás queda aparte, tal cual.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use super::super::found::{Found, Hit, Output, tidy_path};
use crate::exclude::Exclusions;

/// Fracción mínima de líneas con la forma esperada. Con menos, la salida es sobre todo algo que
/// Unicorn no entiende (tablas, logs) y no se toca; con más, el resto va tal cual.
/// En enteros (3 de cada 5): un `f32` dejaría el borde exacto librado al redondeo.
const SHAPE_SHARE: (usize, usize) = (3, 5);
/// Con menos coincidencias o rutas no hay nada que ordenar.
const MIN_ROWS: usize = 5;
/// Líneas de la muestra que decide la forma.
const SHAPE_SAMPLE: usize = 200;
/// Rutas que se comprueban en disco (repartidas en la salida) y fracción que tiene que existir.
const PATH_SAMPLE: usize = 30;
const EXIST_SHARE: f32 = 0.5;

/// Las palabras de un comando de shell, sin comillas ni separadores.
pub(super) fn words(command: &str) -> impl Iterator<Item = &str> {
    command
        .split(|c: char| c.is_whitespace() || ",;|(){}'\"".contains(c))
        .filter(|w| !w.is_empty())
}

/// Carpetas que nombra el comando (`Get-ChildItem crates -Recurse -Name` da rutas relativas a
/// `crates`): se prueban si las rutas no existen desde la carpeta de trabajo.
pub(super) fn named_dirs(command: &str, cwd: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    for word in words(command) {
        let word = word.trim_end_matches(['/', '\\']);
        if word.is_empty() || word == "." || word.starts_with(['-', '$']) {
            continue;
        }
        let dir = cwd.join(word);
        if dir.is_dir() && !out.contains(&dir) {
            out.push(dir);
        }
        if out.len() == 5 {
            break;
        }
    }
    out
}

/// Una salida leída: lo que tiene forma y el resto.
pub(super) struct Shaped<'a> {
    /// Coincidencias o rutas, relativas a la carpeta de trabajo.
    pub(super) out: Output,
    pub(super) form: Form,
    /// La línea original de cada coincidencia o ruta de `out`, en el mismo orden.
    pub(super) rows: Vec<&'a str>,
    /// Las líneas sin forma (encabezados del script, otra salida), en su orden.
    pub(super) rest: Vec<&'a str>,
}

impl<'a> Shaped<'a> {
    /// Saca las coincidencias o rutas excluidas junto con sus líneas, y devuelve esas líneas.
    pub(super) fn hide(&mut self, exclusions: &Exclusions) -> HashSet<&'a str> {
        let paths = self.out.found.paths();
        let mut judged: HashMap<&str, bool> = HashMap::new();
        let keep: Vec<bool> = paths
            .into_iter()
            .map(|p| {
                *judged
                    .entry(p)
                    .or_insert_with(|| !exclusions.hides_listed(p))
            })
            .collect();
        let mut hidden = HashSet::new();
        let mut kept = keep.iter();
        self.rows.retain(|row| {
            let keep = *kept.next().unwrap_or(&true);
            if !keep {
                hidden.insert(*row);
            }
            keep
        });
        let mut kept = keep.iter();
        self.out
            .found
            .retain_paths(&mut |_| *kept.next().unwrap_or(&true));
        hidden
    }

    /// Cada archivo, en el orden en que aparece, con sus líneas de [`rows`](Shaped::rows).
    pub(super) fn rows_by_file(&self) -> Vec<(&str, Vec<&'a str>)> {
        let paths = self.out.found.paths();
        let mut files: Vec<(&str, Vec<&'a str>)> = vec![];
        for (path, &row) in paths.into_iter().zip(&self.rows) {
            match files.iter_mut().find(|(p, _)| *p == path) {
                Some((_, rows)) => rows.push(row),
                None => files.push((path, vec![row])),
            }
        }
        files
    }
}

/// La forma de lo que Unicorn entiende de la salida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// `archivo:línea:texto`.
    Lines,
    /// Una ruta por línea.
    Paths,
}

impl Form {
    /// `n` líneas o rutas, en singular o plural.
    pub(super) fn count(self, n: usize) -> String {
        match self {
            Form::Lines => super::super::plural(n, "line", "lines"),
            Form::Paths => super::super::plural(n, "path", "paths"),
        }
    }
}

/// Lee la salida como coincidencias o como rutas; `None` si no tiene una de esas formas o sus
/// rutas no existen (ni desde `cwd` ni desde una carpeta que nombra el comando). Las rutas quedan
/// relativas a `cwd`.
pub(super) fn shape<'a>(lines: &[&'a str], cwd: &Path, named: &[PathBuf]) -> Option<Shaped<'a>> {
    let rows: Vec<&str> = lines
        .iter()
        .map(|l| l.trim_end_matches(['\r', '\0']))
        .filter(|l| !l.trim().is_empty() && *l != "--")
        .collect();
    if rows.is_empty() {
        return None;
    }
    let bases: Vec<&Path> = std::iter::once(cwd)
        .chain(named.iter().map(PathBuf::as_path))
        .collect();
    if let Some((hits, shaped, rest)) = split_rows(&rows, |l| parse_hit(l, cwd)) {
        let paths: Vec<&str> = hits.iter().map(|h| h.path.as_str()).collect();
        let base = bases.iter().find(|b| exist(&paths, b))?;
        let hits = hits
            .into_iter()
            .map(|h| Hit {
                path: rebase(&h.path, base, cwd),
                ..h
            })
            .collect();
        return Some(Shaped {
            out: Output::new(Found::Lines(hits), "command"),
            form: Form::Lines,
            rows: shaped,
            rest,
        });
    }
    let path = |l: &str| looks_like_path(l).then(|| tidy_path(l.trim(), cwd));
    let (paths, shaped, rest) = split_rows(&rows, path)?;
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let base = bases.iter().find(|b| exist(&refs, b))?;
    let paths = paths.iter().map(|p| rebase(p, base, cwd)).collect();
    Some(Shaped {
        out: Output::new(Found::Files(paths), "command"),
        form: Form::Paths,
        rows: shaped,
        rest,
    })
}

/// Lo entendido, sus líneas y las demás.
type Split<'a, T> = (Vec<T>, Vec<&'a str>, Vec<&'a str>);

/// Lo que `parse` entiende de `rows`, si entiende al menos [`SHAPE_SHARE`] y [`MIN_ROWS`]. Se decide primero con
/// una muestra repartida: una salida de megas que no tiene la forma no se recorre entera.
fn split_rows<'a, T>(rows: &[&'a str], parse: impl Fn(&str) -> Option<T>) -> Option<Split<'a, T>> {
    let (share, of_all) = SHAPE_SHARE;
    let enough = |n: usize, of: usize| n * of_all >= of * share;
    let step = (rows.len() / SHAPE_SAMPLE).max(1);
    let sample: Vec<&str> = rows.iter().step_by(step).copied().collect();
    let sampled = sample.iter().filter(|l| parse(l).is_some()).count();
    if !enough(sampled, sample.len()) {
        return None;
    }
    let (mut items, mut shaped, mut rest) = (vec![], vec![], vec![]);
    for &row in rows {
        match parse(row) {
            Some(item) => {
                items.push(item);
                shaped.push(row);
            }
            None => rest.push(row),
        }
    }
    // con pocas filas se corta acá, antes de tocar el disco para ver si las rutas existen
    (items.len() >= MIN_ROWS && enough(items.len(), rows.len())).then_some((items, shaped, rest))
}

/// `path` (relativa a `base`) relativa a `cwd`.
fn rebase(path: &str, base: &Path, cwd: &Path) -> String {
    if base == cwd || Path::new(path).is_absolute() {
        return path.to_owned();
    }
    tidy_path(&base.join(path).to_string_lossy(), cwd)
}

/// `ruta:línea:texto` (o `ruta:línea-texto`, contexto), con la letra de unidad de Windows.
pub(super) fn parse_hit(line: &str, cwd: &Path) -> Option<Hit> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^((?:[A-Za-z]:[\\/])?[^:\t]+?):(\d+)([:-])(.*)$").unwrap());
    let c = RE.captures(line)?;
    let path = c.get(1)?.as_str();
    if path.trim() != path || !(path.contains('.') || path.contains('/') || path.contains('\\')) {
        return None;
    }
    Some(Hit {
        path: tidy_path(path, cwd),
        line: c.get(2)?.as_str().parse().ok()?,
        text: c.get(4)?.as_str().to_owned(),
        context: c.get(3)?.as_str() == "-",
    })
}

/// Una línea que puede ser una ruta: sin tabuladores ni marcas de tabla o de encabezado, con una
/// carpeta o una extensión.
fn looks_like_path(line: &str) -> bool {
    let l = line.trim();
    !l.is_empty()
        && l.chars().count() <= 400
        && !l.contains('\t')
        && !l.contains("  ")
        && !l.starts_with(['-', '=', '#', '>', '|', '['])
        && (l.contains('/') || l.contains('\\') || Path::new(l).extension().is_some())
}

/// La mayoría de una muestra repartida de rutas existe en disco: la salida habla de este
/// proyecto (y no de otra carpeta, por un `cd` previo, o de algo que no son rutas).
fn exist(paths: &[&str], cwd: &Path) -> bool {
    let mut seen: Vec<&str> = paths.to_vec();
    seen.dedup();
    let step = (seen.len() / PATH_SAMPLE).max(1);
    let sample: Vec<&str> = seen
        .iter()
        .step_by(step)
        .take(PATH_SAMPLE)
        .copied()
        .collect();
    let found = sample
        .iter()
        .filter(|p| crate::content::exists(&cwd.join(p.trim_end_matches('/'))))
        .count();
    !sample.is_empty() && found as f32 >= sample.len() as f32 * EXIST_SHARE
}
