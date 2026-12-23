//! Búsqueda de contenido: `rg`, `grep` y `Select-String`.
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;

use anyhow::{Result, bail};
use ignore::overrides::{Override, OverrideBuilder};
use ignore::types::{Types, TypesBuilder};
use ignore::{WalkBuilder, WalkState};
use rayon::prelude::*;
use regex::{Regex, RegexBuilder};

use super::super::analyze::Intent;
use super::super::args::{self, Arg};
use super::super::found::{Cut, Found, Hit, Output, tidy_path};
use super::super::glob;
use super::super::tool::Tool;
use super::{Reach, Scope, basic_to_extended, engine, ignored, parse_num, split_ps_list};
use crate::config::Run;
use crate::content::{self, Target, archive};
use crate::exclude::Exclusions;

/// De dónde sale el patrón que escribió la IA. Es la única lectura: la usan el ranking, el
/// armado con `--words`, este motor, su alcance y el parser de `findstr`, así un flag nuevo que
/// mueve el patrón se agrega en un solo lugar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// `-e`/`--regexp`, `-Pattern` o `/c:`: todos los posicionales son rutas.
    Flags(Vec<String>),
    /// El primer posicional es el patrón.
    Positional(Vec<String>),
    /// `-f`/`--file` o `/g:`: el patrón está en un archivo; los posicionales son rutas.
    File,
    /// `rg --files`, o no escribió ninguno.
    Absent,
}

/// De dónde sale el patrón de `rg`, `grep`, `git grep`, `Select-String` o `findstr`; `Absent`
/// en cualquier otra herramienta.
pub fn written(tool: Tool, parsed: &[Arg]) -> Written {
    let first = || args::positionals(parsed).first().map(|p| p.to_string());
    match tool {
        Tool::Rg | Tool::Grep | Tool::GitGrep => {
            if tool == Tool::Rg && args::has(parsed, &["--files"]) {
                return Written::Absent;
            }
            if args::has(parsed, &["-f", "--file"]) {
                return Written::File;
            }
            let e = args::values(parsed, &["-e", "--regexp"]);
            if !e.is_empty() {
                return Written::Flags(e.into_iter().map(str::to_owned).collect());
            }
            first().map_or(Written::Absent, |p| Written::Positional(vec![p]))
        }
        Tool::SelectString => {
            let p: Vec<String> = args::values_ci(parsed, &["-pattern"])
                .into_iter()
                .flat_map(split_ps_list)
                .collect();
            if !p.is_empty() {
                return Written::Flags(p);
            }
            match first().map(|p| split_ps_list(&p)) {
                Some(p) if !p.is_empty() => Written::Positional(p),
                _ => Written::Absent,
            }
        }
        Tool::Findstr => {
            if args::has(parsed, &["/g"]) {
                return Written::File;
            }
            let c = args::values(parsed, &["/c"]);
            if !c.is_empty() {
                return Written::Flags(c.into_iter().map(str::to_owned).collect());
            }
            first().map_or(Written::Absent, |p| Written::Positional(vec![p]))
        }
        _ => Written::Absent,
    }
}

#[derive(Debug, Default)]
struct Search {
    /// El patrón está en un archivo (`-f`): el motor interno no lo lee, pero el alcance sí vale.
    from_file: bool,
    patterns: Vec<String>,
    paths: Vec<String>,
    ignore_case: bool,
    smart_case: bool,
    word: bool,
    fixed: bool,
    invert: bool,
    /// grep sin `-E`/`-P`/`-F`: regex básica (`\|` es alternativa, `|` es literal).
    basic: bool,
    files_with: bool,
    files_without: bool,
    count: bool,
    list_files: bool,
    before: usize,
    after: usize,
    max_count: Option<usize>,
    /// `-g` de rg (con `!` para excluir), en orden.
    globs: Vec<String>,
    types: Vec<String>,
    types_not: Vec<String>,
    /// `--include`/`--exclude`/`--exclude-dir` de grep, o `-Include`/`-Exclude` de Select-String.
    include: Vec<String>,
    exclude: Vec<String>,
    exclude_dir: Vec<String>,
    hidden: bool,
    no_ignore: bool,
    /// Respeta `.gitignore` (rg sí; grep y Select-String no).
    gitignore: bool,
    /// Recorre subcarpetas (rg siempre; grep con `-r`; Select-String nunca).
    recursive: bool,
    /// Select-String: solo la primera coincidencia por archivo (`-List`).
    first_only: bool,
}

impl Search {
    /// `-S` de rg ignora mayúsculas solo si ningún patrón las tiene.
    fn case_insensitive(&self) -> bool {
        let lower = self
            .patterns
            .iter()
            .all(|p| p.chars().all(|c| !c.is_uppercase()));
        self.ignore_case || (self.smart_case && lower)
    }
}

fn search_spec(tool: Tool, parsed: &[Arg], notes: &mut Vec<String>) -> Result<Search> {
    let mut s = Search {
        gitignore: tool == Tool::Rg,
        recursive: tool == Tool::Rg,
        basic: tool == Tool::Grep,
        ignore_case: tool == Tool::SelectString,
        ..Search::default()
    };
    match tool {
        Tool::Rg | Tool::Grep => rg_grep_spec(tool, parsed, &mut s, notes)?,
        Tool::SelectString => select_string_spec(parsed, &mut s, notes)?,
        _ => unreachable!("búsqueda de contenido"),
    }
    if s.paths.is_empty() {
        s.paths.push(".".into());
    }
    Ok(s)
}

/// Pone en `s` los patrones de [`written`] y devuelve los posicionales que quedan como rutas.
fn patterns_and_paths(tool: Tool, parsed: &[Arg], s: &mut Search) -> Vec<String> {
    let mut positional: Vec<String> = args::positionals(parsed)
        .into_iter()
        .map(str::to_owned)
        .collect();
    match written(tool, parsed) {
        Written::Flags(p) => s.patterns = p,
        Written::Positional(p) => {
            s.patterns = p;
            positional.remove(0);
        }
        Written::File => s.from_file = true,
        Written::Absent => {}
    }
    positional
}

fn rg_grep_spec(tool: Tool, parsed: &[Arg], s: &mut Search, notes: &mut Vec<String>) -> Result<()> {
    for a in parsed {
        let Arg::Flag(name, value) = a else { continue };
        let v = value.as_deref();
        match (tool, name.as_str()) {
            // el patrón lo lee `written`
            (_, "-e" | "--regexp" | "-f" | "--file") => {}
            (_, "-i" | "--ignore-case") => s.ignore_case = true,
            (Tool::Rg, "-S" | "--smart-case") => s.smart_case = true,
            (_, "-s" | "--case-sensitive" | "--no-ignore-case") if tool == Tool::Rg => {
                s.ignore_case = false
            }
            (_, "-w" | "--word-regexp") => s.word = true,
            (_, "-F" | "--fixed-strings") => s.fixed = true,
            (Tool::Grep, "-E" | "--extended-regexp" | "-P" | "--perl-regexp") => s.basic = false,
            (Tool::Grep, "-G" | "--basic-regexp") => s.basic = true,
            (_, "-v" | "--invert-match") => s.invert = true,
            (_, "-l" | "--files-with-matches") => s.files_with = true,
            (_, "-L" | "--files-without-match") => s.files_without = true,
            (_, "-c" | "--count" | "--count-matches") => s.count = true,
            (Tool::Rg, "--files") => s.list_files = true,
            (_, "-A" | "--after-context") => s.after = parse_num(v).unwrap_or(0),
            (_, "-B" | "--before-context") => s.before = parse_num(v).unwrap_or(0),
            (_, "-C" | "--context" | "-NUM") => {
                let n = parse_num(v).unwrap_or(0);
                (s.before, s.after) = (n, n);
            }
            (_, "-m" | "--max-count") => s.max_count = parse_num(v),
            (Tool::Rg, "-g" | "--glob" | "--iglob") => s.globs.extend(v.map(str::to_owned)),
            (Tool::Rg, "-t" | "--type") => s.types.extend(v.map(str::to_owned)),
            (Tool::Rg, "-T" | "--type-not") => s.types_not.extend(v.map(str::to_owned)),
            (Tool::Rg, "--hidden" | "-.") => s.hidden = true,
            (Tool::Rg, "--no-ignore" | "-u" | "-uu" | "-uuu") => s.no_ignore = true,
            (Tool::Grep, "--include") => s.include.extend(v.map(str::to_owned)),
            (Tool::Grep, "--exclude") => s.exclude.extend(v.map(str::to_owned)),
            (Tool::Grep, "--exclude-dir") => s.exclude_dir.extend(v.map(str::to_owned)),
            (Tool::Grep, "-r" | "-R" | "--recursive" | "--dereference-recursive") => {
                s.recursive = true
            }
            // formato: Unicorn ya da ruta y número de línea
            (
                _,
                "-n" | "--line-number" | "-H" | "--with-filename" | "--no-heading" | "--color"
                | "--colour" | "-N" | "--no-line-number" | "-h" | "--no-filename" | "-0" | "--null"
                | "-Z" | "-I" | "--binary-files" | "--column" | "-o" | "--only-matching" | "-s"
                | "--no-messages" | "--heading" | "-p" | "--pretty" | "--sort" | "-j" | "--threads",
            ) => {}
            _ => notes.push(ignored(name, tool)),
        }
    }
    s.paths = patterns_and_paths(tool, parsed, s);
    if s.patterns.is_empty() && !s.list_files && !s.from_file {
        bail!("{}: missing pattern", tool.name());
    }
    Ok(())
}

fn select_string_spec(parsed: &[Arg], s: &mut Search, notes: &mut Vec<String>) -> Result<()> {
    for a in parsed {
        let Arg::Flag(name, value) = a else { continue };
        let v = value.as_deref();
        match name.to_lowercase().as_str() {
            // el patrón lo lee `written`
            "-pattern" => {}
            "-path" | "-literalpath" => s.paths.extend(v.map(split_ps_list).unwrap_or_default()),
            "-simplematch" => s.fixed = true,
            "-casesensitive" => s.ignore_case = false,
            "-notmatch" => s.invert = true,
            "-list" => s.first_only = true,
            "-include" => s.include.extend(v.map(split_ps_list).unwrap_or_default()),
            "-exclude" => s.exclude.extend(v.map(split_ps_list).unwrap_or_default()),
            "-context" => {
                let parts: Vec<usize> = v
                    .unwrap_or("0")
                    .split(',')
                    .filter_map(|n| n.trim().parse().ok())
                    .collect();
                s.before = parts.first().copied().unwrap_or(0);
                s.after = parts.get(1).copied().unwrap_or(s.before);
            }
            "-allmatches" | "-quiet" | "-raw" | "-noemphasis" | "-encoding" => {}
            _ => notes.push(ignored(name, Tool::SelectString)),
        }
    }
    let rest = patterns_and_paths(Tool::SelectString, parsed, s);
    s.paths.extend(rest.iter().flat_map(|p| split_ps_list(p)));
    if s.patterns.is_empty() {
        bail!("Select-String: missing -Pattern");
    }
    if s.paths.is_empty() {
        bail!("Select-String: missing -Path (Unicorn does not read from a pipe)");
    }
    Ok(())
}

fn matcher(s: &Search) -> Result<Regex> {
    let parts: Vec<String> = s
        .patterns
        .iter()
        .map(|p| {
            if s.fixed {
                regex::escape(p)
            } else if s.basic {
                basic_to_extended(p)
            } else {
                p.clone()
            }
        })
        .collect();
    let mut re = parts
        .iter()
        .map(|p| format!("(?:{p})"))
        .collect::<Vec<_>>()
        .join("|");
    if s.word {
        re = format!(r"\b(?:{re})\b");
    }
    Ok(RegexBuilder::new(&re)
        .case_insensitive(s.case_insensitive())
        .build()?)
}

/// Archivos a buscar, en orden de ruta.
fn search_files(
    s: &Search,
    cwd: &Path,
    tool: Tool,
    exclusions: &Exclusions,
    notes: &mut Vec<String>,
) -> Result<Vec<PathBuf>> {
    let mut files = BTreeSet::new();
    let name_ok = name_filter(s, tool);
    let entry_ok = entry_filter(s, cwd, &name_ok)?;
    let mut named: Vec<PathBuf> = vec![];
    for raw in &s.paths {
        // Select-String: `src\*.rs` = comodín en una carpeta, sin recorrer subcarpetas
        if glob::is_glob(raw) {
            let raw = raw.replace('\\', "/");
            let (dir, pat) = raw.rsplit_once('/').unwrap_or((".", &raw));
            let dir = cwd.join(if dir.is_empty() { "/" } else { dir });
            let re = glob::to_regex(pat, false, cfg!(windows) || tool == Tool::SelectString);
            if let Some(re) = re {
                let matches = |p: &Path| re.is_match(&file_name(p)) && name_ok(p);
                files.extend(files_in(&dir, matches).unwrap_or_default());
            }
            continue;
        }
        let root = cwd.join(raw);
        if let Target::Entry { archive, name } = content::resolve(&root) {
            files.extend(archive_files(&archive, &name, &entry_ok));
        } else if root.is_file() {
            named.push(root.clone());
            files.insert(root);
        } else if !root.exists() {
            notes.push(format!("{}: {raw}: No such file or directory", tool.name()));
        } else if !s.recursive && tool != Tool::Grep {
            // Select-String sobre una carpeta: solo sus archivos
            files.extend(files_in(&root, &name_ok)?);
        } else {
            let walked = walk(s, &root, exclusions)?;
            files.extend(walked.into_iter().filter(|p| name_ok(p)));
        }
    }
    add_archive_entries(&mut files, &named, &entry_ok);
    Ok(files.into_iter().collect())
}

/// Los archivos de `dir` que pasan `keep`, sin entrar a sus subcarpetas.
fn files_in(dir: &Path, keep: impl Fn(&Path) -> bool) -> std::io::Result<Vec<PathBuf>> {
    let entries = std::fs::read_dir(dir)?.flatten().map(|e| e.path());
    Ok(entries.filter(|p| p.is_file() && keep(p)).collect())
}

/// Los archivos bajo `root` con lo que pidió la IA: ocultos, `.gitignore`, `-g`, `-t` y
/// `--exclude-dir`, y sin lo de `[search] exclude`. Recorre varias carpetas a la vez: llegan sin
/// orden.
fn walk(s: &Search, root: &Path, exclusions: &Exclusions) -> Result<Vec<PathBuf>> {
    let ignore_files = s.gitignore && !s.no_ignore;
    let mut walk = WalkBuilder::new(root);
    walk.hidden(!s.hidden)
        .git_ignore(ignore_files)
        .git_exclude(ignore_files)
        .git_global(ignore_files)
        .ignore(ignore_files)
        .parents(ignore_files)
        .require_git(false)
        .overrides(glob_rules(s, root)?)
        .types(type_rules(s)?);
    let exclude_dir = exclude_dirs(s);
    let exclusions = exclusions.clone();
    walk.filter_entry(move |e| {
        let is_dir = e.file_type().is_some_and(|t| t.is_dir());
        let excluded = e.depth() > 0 && exclusions.hides(e.path(), is_dir);
        let name = e.file_name().to_string_lossy();
        !excluded && !(is_dir && exclude_dir.iter().any(|r| r.is_match(&name)))
    });
    let (found, files) = mpsc::channel();
    walk.build_parallel().run(|| {
        let found = found.clone();
        Box::new(move |entry| {
            if let Ok(entry) = entry
                && entry.file_type().is_some_and(|t| t.is_file())
            {
                let _ = found.send(entry.into_path());
            }
            WalkState::Continue
        })
    });
    drop(found);
    Ok(files.into_iter().collect())
}

/// Los archivos a buscar cuando ya se sabe cuáles son (los documentos y comprimidos que juntó
/// un recorrido rápido): los mismos filtros de nombre, `-g`, `-t` y `--exclude-dir`, sin volver
/// a recorrer el árbol.
fn candidate_files(
    s: &Search,
    cwd: &Path,
    tool: Tool,
    candidates: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let name_ok = name_filter(s, tool);
    let entry_ok = entry_filter(s, cwd, &name_ok)?;
    let exclude_dir = exclude_dirs(s);
    let in_excluded_dir = |p: &Path| {
        let rel = p.strip_prefix(cwd).unwrap_or(p);
        rel.parent().is_some_and(|dir| {
            dir.components().any(|c| {
                let name = c.as_os_str().to_string_lossy();
                exclude_dir.iter().any(|r| r.is_match(&name))
            })
        })
    };
    let mut files: BTreeSet<PathBuf> = candidates
        .iter()
        .filter(|p| entry_ok(p) && !in_excluded_dir(p))
        .cloned()
        .collect();
    add_archive_entries(&mut files, &[], &entry_ok);
    Ok(files.into_iter().collect())
}

/// Los comprimidos de `files` suman sus entradas, como una carpeta más; los de `named` (la IA los
/// nombró) se abren aunque sean grandes.
fn add_archive_entries(
    files: &mut BTreeSet<PathBuf>,
    named: &[PathBuf],
    entry_ok: &dyn Fn(&Path) -> bool,
) {
    let archives: Vec<PathBuf> = files
        .iter()
        .filter(|f| {
            let name = f.to_string_lossy();
            // el tamaño se pide solo si es un comprimido: hacerlo con cada archivo es caro
            archive::Format::of(&name).is_some() && {
                let size = std::fs::metadata(f).map_or(0, |m| m.len());
                archive::expands(&name, size, named.contains(f))
            }
        })
        .cloned()
        .collect();
    for a in archives {
        files.extend(archive_files(&a, "", entry_ok));
    }
}

fn file_name(p: &Path) -> std::borrow::Cow<'_, str> {
    p.file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default()
}

/// `--include`/`--exclude` (grep) e `-Include`/`-Exclude` (Select-String) sobre el nombre.
fn name_filter(s: &Search, tool: Tool) -> impl Fn(&Path) -> bool + use<> {
    let globs = |list: &[String]| -> Vec<Regex> {
        list.iter()
            .filter_map(|g| glob::to_regex(g, false, tool == Tool::SelectString))
            .collect()
    };
    let (include, exclude) = (globs(&s.include), globs(&s.exclude));
    move |p: &Path| {
        let name = file_name(p);
        (include.is_empty() || include.iter().any(|r| r.is_match(&name)))
            && !exclude.iter().any(|r| r.is_match(&name))
    }
}

/// `--exclude-dir` de grep.
fn exclude_dirs(s: &Search) -> Vec<Regex> {
    s.exclude_dir
        .iter()
        .filter_map(|g| glob::to_regex(g, false, false))
        .collect()
}

/// `-g` de rg, con las rutas relativas a `base`.
fn glob_rules(s: &Search, base: &Path) -> Result<Override> {
    let mut rules = OverrideBuilder::new(base);
    for g in &s.globs {
        rules.add(g)?;
    }
    Ok(rules.build()?)
}

/// `-t` y `-T` de rg.
fn type_rules(s: &Search) -> Result<Types> {
    let mut rules = TypesBuilder::new();
    rules.add_defaults();
    for t in &s.types {
        rules.select(t);
    }
    for t in &s.types_not {
        rules.negate(t);
    }
    Ok(rules.build()?)
}

/// Filtro de una entrada de un comprimido: el de nombre más `-g` y `-t`, como un archivo real.
fn entry_filter<'a>(
    s: &Search,
    cwd: &Path,
    name_ok: &'a dyn Fn(&Path) -> bool,
) -> Result<impl Fn(&Path) -> bool + 'a> {
    let globs = glob_rules(s, cwd)?;
    let types = type_rules(s)?;
    Ok(move |p: &Path| {
        name_ok(p) && !globs.matched(p, false).is_ignore() && !types.matched(p, false).is_ignore()
    })
}

/// Entradas legibles de `archive` bajo `prefix` que pasan `keep`, como rutas virtuales.
fn archive_files(archive: &Path, prefix: &str, keep: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
    let Ok(listing) = archive::list(archive) else {
        return vec![];
    };
    if listing.names_only {
        return vec![];
    }
    listing
        .under(prefix)
        .map(|e| archive.join(&e.name))
        .filter(|p| keep(p))
        .collect()
}

fn shown(path: &Path, cwd: &Path) -> String {
    tidy_path(&path.to_string_lossy(), cwd)
}

/// El único patrón de una búsqueda que lista coincidencias y si ignora mayúsculas, con las
/// reglas del motor interno: proteger una definición exige igualar lo que igualó la herramienta.
pub fn single_pattern(tool: Tool, parsed: &[Arg]) -> Option<(String, bool)> {
    let s = search_spec(tool, parsed, &mut vec![]).ok()?;
    if s.from_file || s.invert || s.list_files || s.files_with || s.files_without || s.count {
        return None;
    }
    let insensitive = s.case_insensitive();
    let [pattern] = <[String; 1]>::try_from(s.patterns).ok()?;
    Some((pattern, insensitive))
}

/// `rg`, `grep` o `Select-String` con el motor interno.
pub fn search(
    tool: Tool,
    parsed: &[Arg],
    cwd: &Path,
    run: &Run,
    exclusions: &Exclusions,
    intent: &Intent,
) -> Result<Output> {
    search_in(tool, parsed, cwd, run, Reach::Walk(exclusions), intent)
}

/// La misma búsqueda, solo en `opaque` (los documentos y comprimidos del alcance, que la
/// herramienta real no lee) y lo que hay dentro de los comprimidos: se suma a la salida de la
/// real. `None` si terminó sin encontrar nada o la herramienta no tiene motor interno.
pub fn search_opaque(
    tool: Tool,
    parsed: &[Arg],
    cwd: &Path,
    run: &Run,
    opaque: &[PathBuf],
    intent: &Intent,
) -> Option<Output> {
    if !matches!(tool, Tool::Rg | Tool::Grep | Tool::SelectString) {
        return None;
    }
    let out = search_in(tool, parsed, cwd, run, Reach::Only(opaque), intent).ok()?;
    (!out.found.is_empty() || out.cut.is_some()).then_some(out)
}

/// Qué recorre una búsqueda (raíces `.` si no nombra ninguna); `None` sin motor interno.
pub fn search_scope(tool: Tool, parsed: &[Arg]) -> Option<Scope> {
    if !matches!(tool, Tool::Rg | Tool::Grep | Tool::SelectString) {
        return None;
    }
    let s = search_spec(tool, parsed, &mut vec![]).ok()?;
    Some(Scope {
        hidden: s.hidden,
        ignore: s.gitignore && !s.no_ignore,
        // Select-String sobre una carpeta mira solo sus archivos
        max_depth: (!s.recursive && tool == Tool::SelectString).then_some(1),
        roots: s.paths,
    })
}

/// Archivos que se leen a la vez antes de mirar los topes. Más aprovecha mejor los hilos y menos
/// lee de más al llegar a uno.
const BATCH: usize = 128;

/// `files` en lotes, en su orden. Lo que está dentro de un comprimido va de a uno: un tar o un 7z
/// se descomprime entero y solo se recuerda el último, así que dos a la vez se pisarían.
fn batches(files: &[PathBuf]) -> impl Iterator<Item = &[PathBuf]> {
    let inside = |f: &PathBuf| archive::split(&f.to_string_lossy()).is_some();
    files
        .chunk_by(move |a, b| inside(a) == inside(b))
        .flat_map(move |run| run.chunks(if inside(&run[0]) { 1 } else { BATCH }))
}

/// Pone primero lo que más promete por su ruta: si se llega a un tope, queda afuera lo demás. Las
/// entradas de un comprimido siguen juntas (ver [`batches`]): prometen lo que él.
fn most_promising_first(files: &mut [PathBuf], cwd: &Path, intent: &Intent) {
    files.sort_by_cached_key(|f| {
        let path = shown(f, cwd);
        let path = archive::split(&path).map_or(path.as_str(), |(archive, _)| archive);
        Reverse(intent.promise(path, ""))
    });
}

/// Lo que aporta un archivo a la búsqueda.
struct FileMatches {
    path: String,
    /// Líneas que coinciden.
    total: u64,
    /// Esas líneas y su contexto; vacío si se piden solo archivos o conteos.
    lines: Vec<Hit>,
}

/// Busca en un archivo; `None` si no aporta nada. Los grandes, binarios e ilegibles se saltan,
/// como hace rg.
fn match_file(file: &Path, cwd: &Path, s: &Search, re: &Regex) -> Option<FileMatches> {
    let text = content::read_text(file).ok()?.text;
    let lines: Vec<&str> = text.lines().collect();
    let matched: BTreeSet<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| re.is_match(l) != s.invert)
        .map(|(i, _)| i)
        .take(s.max_count.unwrap_or(usize::MAX))
        .take(if s.first_only { 1 } else { usize::MAX })
        .collect();
    if matched.is_empty() != s.files_without {
        return None;
    }
    let path = shown(file, cwd);
    let mut with_context = BTreeSet::new();
    if !(s.files_with || s.files_without || s.count) {
        for &m in &matched {
            let to = (m + s.after).min(lines.len().saturating_sub(1));
            with_context.extend(m.saturating_sub(s.before)..=to);
        }
    }
    let hit = |i: usize| Hit {
        path: path.clone(),
        line: i as u32 + 1,
        text: lines[i].to_owned(),
        context: !matched.contains(&i),
    };
    Some(FileMatches {
        total: matched.len() as u64,
        lines: with_context.into_iter().map(hit).collect(),
        path,
    })
}

fn search_in(
    tool: Tool,
    parsed: &[Arg],
    cwd: &Path,
    run: &Run,
    reach: Reach,
    intent: &Intent,
) -> Result<Output> {
    let mut notes = vec![];
    let s = search_spec(tool, parsed, &mut notes)?;
    if s.from_file {
        // sin `cwd` al leer los flags no se abre el archivo; el motor interno solo corre como
        // respaldo o para documentos, y es mejor un error claro que buscar otra cosa
        bail!("{}: -f is only read by the real tool", tool.name());
    }
    let deadline = Instant::now() + run.timeout;
    let mut files = match reach {
        Reach::Only(c) => candidate_files(&s, cwd, tool, c)?,
        Reach::Walk(exclusions) => search_files(&s, cwd, tool, exclusions, &mut notes)?,
    };
    if s.list_files {
        let list = files.iter().map(|f| shown(f, cwd)).collect();
        let mut out = Output::new(Found::Files(list), engine(tool));
        out.notes = notes;
        return Ok(out);
    }
    most_promising_first(&mut files, cwd, intent);
    let re = matcher(&s)?;
    let mut hits = vec![];
    let mut listed = vec![];
    let mut counts = vec![];
    let mut cut = None;
    'reading: for batch in batches(&files) {
        let read: Vec<_> = batch
            .par_iter()
            // cada hilo con su copia: una regex compartida los hace esperar entre sí
            .map_init(
                || re.clone(),
                |re, f| (Instant::now() < deadline).then(|| match_file(f, cwd, &s, re)),
            )
            .collect();
        // se junta en el orden de lectura: los topes cortan igual que leyendo de a uno
        for file in read {
            if hits.len() >= run.max_lines {
                cut = Some(Cut::Lines(run.max_lines));
                break 'reading;
            }
            let Some(found) = file else {
                cut = Some(Cut::Time(run.timeout));
                break 'reading;
            };
            let Some(FileMatches { path, total, lines }) = found else {
                continue;
            };
            if s.files_with || s.files_without {
                listed.push(path);
            } else if s.count {
                counts.push((path, total));
            } else {
                hits.extend(lines);
            }
        }
    }
    let found = if s.files_with || s.files_without {
        Found::Files(listed)
    } else if s.count {
        Found::Counts(counts)
    } else {
        Found::Lines(hits)
    };
    let mut out = Output::new(found, engine(tool));
    out.cut = cut;
    out.notes = notes;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_entries_stay_together_and_are_read_one_by_one() {
        let mut files: Vec<PathBuf> = [
            "a.rs",
            "a.tar/opacity.rs",
            "a.tar/x.rs",
            "b.tar/opacity.rs",
            "b.tar/x.rs",
            "c.rs",
            "opacity.rs",
        ]
        .map(PathBuf::from)
        .into();
        let intent = Intent::new(&[], &["opacity".to_owned()], &[]);
        most_promising_first(&mut files, Path::new("."), &intent);
        let sizes: Vec<usize> = batches(&files).map(<[_]>::len).collect();
        let order: Vec<_> = files.iter().map(|f| shown(f, Path::new("."))).collect();
        assert_eq!(
            order,
            [
                "opacity.rs",
                "a.rs",
                "a.tar/opacity.rs",
                "a.tar/x.rs",
                "b.tar/opacity.rs",
                "b.tar/x.rs",
                "c.rs",
            ]
        );
        assert_eq!(sizes, [2, 1, 1, 1, 1, 1]);
    }
}
