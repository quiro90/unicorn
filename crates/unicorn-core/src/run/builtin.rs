//! Respaldo interno: cuando la herramienta no está instalada (Windows sin `rg`, `grep`, `find` de
//! Unix, `cat`…), Unicorn responde con su propio motor, con los flags comunes. Un flag que no
//! entiende se ignora con un aviso.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Result, bail};
use ignore::WalkBuilder;
use ignore::overrides::OverrideBuilder;
use regex::{Regex, RegexBuilder};

use super::args::{self, Arg};
use super::found::{Content, Found, Hit, Output, tidy_path};
use super::glob;
use super::tool::Tool;
use crate::config::Run;

/// Archivos más grandes que esto no se leen al buscar.
const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

/// Un flag que el respaldo no entiende.
fn ignored(flag: &str, tool: Tool) -> String {
    format!("NOTE: {flag} ignored (built-in {})", tool.name())
}

// ---------------------------------------------------------------- búsqueda de contenido

#[derive(Debug, Default)]
struct Search {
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

fn parse_num(v: Option<&str>) -> Option<usize> {
    v.and_then(|v| v.trim().parse().ok())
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
        Tool::Rg | Tool::Grep => {
            for a in parsed {
                let Arg::Flag(name, value) = a else { continue };
                let v = value.as_deref();
                match (tool, name.as_str()) {
                    (_, "-e" | "--regexp") => s.patterns.extend(v.map(str::to_owned)),
                    (_, "-i" | "--ignore-case") => s.ignore_case = true,
                    (Tool::Rg, "-S" | "--smart-case") => s.smart_case = true,
                    (_, "-s" | "--case-sensitive" | "--no-ignore-case") if tool == Tool::Rg => {
                        s.ignore_case = false
                    }
                    (_, "-w" | "--word-regexp") => s.word = true,
                    (_, "-F" | "--fixed-strings") => s.fixed = true,
                    (Tool::Grep, "-E" | "--extended-regexp" | "-P" | "--perl-regexp") => {
                        s.basic = false
                    }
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
                        "-n" | "--line-number" | "-H" | "--with-filename" | "--no-heading"
                        | "--color" | "--colour" | "-N" | "--no-line-number" | "-h"
                        | "--no-filename" | "-0" | "--null" | "-Z" | "-I" | "--binary-files"
                        | "--column" | "-o" | "--only-matching" | "-s" | "--no-messages"
                        | "--heading" | "-p" | "--pretty" | "--sort" | "-j" | "--threads",
                    ) => {}
                    _ => notes.push(ignored(name, tool)),
                }
            }
            let mut positional = args::positionals(parsed).into_iter().map(str::to_owned);
            if s.patterns.is_empty() && !s.list_files {
                s.patterns.extend(positional.next());
            }
            s.paths = positional.collect();
            if s.patterns.is_empty() && !s.list_files {
                bail!("{}: falta el patrón", tool.name());
            }
        }
        Tool::SelectString => {
            for a in parsed {
                let Arg::Flag(name, value) = a else { continue };
                let v = value.as_deref();
                match name.to_lowercase().as_str() {
                    "-pattern" => s.patterns.extend(v.map(split_ps_list).unwrap_or_default()),
                    "-path" | "-literalpath" => {
                        s.paths.extend(v.map(split_ps_list).unwrap_or_default())
                    }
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
                    _ => notes.push(ignored(name, tool)),
                }
            }
            let mut positional = args::positionals(parsed).into_iter().map(str::to_owned);
            if s.patterns.is_empty() {
                s.patterns.extend(
                    positional
                        .next()
                        .map(|p| split_ps_list(&p))
                        .unwrap_or_default(),
                );
            }
            s.paths.extend(positional.flat_map(|p| split_ps_list(&p)));
            if s.patterns.is_empty() {
                bail!("Select-String: falta -Pattern");
            }
            if s.paths.is_empty() {
                bail!("Select-String: falta -Path (Unicorn no lee de una tubería)");
            }
        }
        _ => unreachable!("búsqueda de contenido"),
    }
    if s.paths.is_empty() {
        s.paths.push(".".into());
    }
    Ok(s)
}

/// `a,b` de PowerShell como lista.
pub fn split_ps_list(v: &str) -> Vec<String> {
    v.split(',')
        .map(|p| p.trim().trim_matches(['\'', '"']).to_owned())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Regex básica de grep a la sintaxis de `regex`: `\|`, `\(`, `\)`, `\{`, `\}`, `\+`, `\?` son
/// operadores; sus formas sin barra son literales.
fn basic_to_extended(p: &str) -> String {
    let mut out = String::new();
    let mut chars = p.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(o @ ('|' | '(' | ')' | '{' | '}' | '+' | '?')) => out.push(o),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push_str(r"\\"),
            },
            '|' | '(' | ')' | '{' | '}' | '+' | '?' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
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
    let lower = s
        .patterns
        .iter()
        .all(|p| p.chars().all(|c| !c.is_uppercase()));
    Ok(RegexBuilder::new(&re)
        .case_insensitive(s.ignore_case || (s.smart_case && lower))
        .build()?)
}

/// Archivos a buscar, en orden de ruta.
fn search_files(
    s: &Search,
    cwd: &Path,
    tool: Tool,
    notes: &mut Vec<String>,
) -> Result<Vec<PathBuf>> {
    let mut files = BTreeSet::new();
    let include: Vec<Regex> = s
        .include
        .iter()
        .filter_map(|g| glob::to_regex(g, false, tool == Tool::SelectString))
        .collect();
    let exclude: Vec<Regex> = s
        .exclude
        .iter()
        .filter_map(|g| glob::to_regex(g, false, tool == Tool::SelectString))
        .collect();
    let exclude_dir: Vec<Regex> = s
        .exclude_dir
        .iter()
        .filter_map(|g| glob::to_regex(g, false, false))
        .collect();
    let name_ok = |p: &Path| {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default();
        (include.is_empty() || include.iter().any(|r| r.is_match(&name)))
            && !exclude.iter().any(|r| r.is_match(&name))
    };
    for raw in &s.paths {
        // Select-String: `src\*.rs` = comodín en una carpeta, sin recorrer subcarpetas
        if glob::is_glob(raw) {
            let raw = raw.replace('\\', "/");
            let (dir, pat) = raw.rsplit_once('/').unwrap_or((".", &raw));
            let dir_path = cwd.join(if dir.is_empty() { "/" } else { dir });
            let re = glob::to_regex(pat, false, cfg!(windows) || tool == Tool::SelectString);
            if let (Ok(entries), Some(re)) = (std::fs::read_dir(&dir_path), re) {
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_file() && re.is_match(&e.file_name().to_string_lossy()) && name_ok(&p) {
                        files.insert(p);
                    }
                }
            }
            continue;
        }
        let root = cwd.join(raw);
        if root.is_file() {
            files.insert(root);
            continue;
        }
        if !root.exists() {
            notes.push(format!("{}: {raw}: No such file or directory", tool.name()));
            continue;
        }
        if !s.recursive && tool != Tool::Grep {
            // Select-String sobre una carpeta: solo sus archivos
            for e in std::fs::read_dir(&root)?.flatten() {
                let p = e.path();
                if p.is_file() && name_ok(&p) {
                    files.insert(p);
                }
            }
            continue;
        }
        let mut walk = WalkBuilder::new(&root);
        walk.hidden(!s.hidden)
            .git_ignore(s.gitignore && !s.no_ignore)
            .git_exclude(s.gitignore && !s.no_ignore)
            .git_global(s.gitignore && !s.no_ignore)
            .ignore(s.gitignore && !s.no_ignore)
            .parents(s.gitignore && !s.no_ignore)
            .require_git(false)
            .sort_by_file_path(|a, b| a.cmp(b));
        if !s.globs.is_empty() {
            let mut ob = OverrideBuilder::new(&root);
            for g in &s.globs {
                ob.add(g)?;
            }
            walk.overrides(ob.build()?);
        }
        if !s.types.is_empty() || !s.types_not.is_empty() {
            let mut tb = ignore::types::TypesBuilder::new();
            tb.add_defaults();
            for t in &s.types {
                tb.select(t);
            }
            for t in &s.types_not {
                tb.negate(t);
            }
            walk.types(tb.build()?);
        }
        let dirs = exclude_dir.clone();
        walk.filter_entry(move |e| {
            let name = e.file_name().to_string_lossy();
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            !(is_dir && (name == ".git" || dirs.iter().any(|r| r.is_match(&name))))
        });
        for e in walk.build().flatten() {
            if e.file_type().is_some_and(|t| t.is_file()) && name_ok(e.path()) {
                files.insert(e.into_path());
            }
        }
    }
    Ok(files.into_iter().collect())
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(8192)].contains(&0)
}

fn shown(path: &Path, cwd: &Path) -> String {
    tidy_path(&path.to_string_lossy(), cwd)
}

/// El único patrón de una búsqueda que lista coincidencias y si ignora mayúsculas, con las
/// reglas del motor interno: proteger una definición exige igualar lo que igualó la herramienta.
pub fn single_pattern(tool: Tool, parsed: &[Arg]) -> Option<(String, bool)> {
    // `-f` lee los patrones de un archivo: el posicional ya no es el patrón
    if args::has(parsed, &["-f", "--file"]) {
        return None;
    }
    let s = search_spec(tool, parsed, &mut vec![]).ok()?;
    if s.invert || s.list_files || s.files_with || s.files_without || s.count {
        return None;
    }
    let [pattern] = <[String; 1]>::try_from(s.patterns).ok()?;
    let lower = !pattern.chars().any(char::is_uppercase);
    Some((pattern, s.ignore_case || (s.smart_case && lower)))
}

/// `rg`, `grep` o `Select-String` con el motor interno.
pub fn search(tool: Tool, parsed: &[Arg], cwd: &Path, run: &Run) -> Result<Output> {
    let mut notes = vec![];
    let s = search_spec(tool, parsed, &mut notes)?;
    let deadline = Instant::now() + run.timeout;
    let files = search_files(&s, cwd, tool, &mut notes)?;
    if s.list_files {
        let list = files.iter().map(|f| shown(f, cwd)).collect();
        let mut out = Output::new(Found::Files(list), format!("built-in {}", tool.name()));
        out.notes = notes;
        return Ok(out);
    }
    let re = matcher(&s)?;
    let mut hits = vec![];
    let mut listed = vec![];
    let mut counts = vec![];
    let mut cut = false;
    for f in &files {
        if Instant::now() >= deadline || hits.len() >= run.max_lines {
            cut = true;
            break;
        }
        if std::fs::metadata(f).is_ok_and(|m| m.len() > MAX_FILE_BYTES) {
            continue;
        }
        let Ok(bytes) = std::fs::read(f) else {
            continue;
        };
        if is_binary(&bytes) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = text.lines().collect();
        let matched: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| re.is_match(l) != s.invert)
            .map(|(i, _)| i)
            .take(s.max_count.unwrap_or(usize::MAX))
            .take(if s.first_only { 1 } else { usize::MAX })
            .collect();
        let path = shown(f, cwd);
        if s.files_without {
            if matched.is_empty() {
                listed.push(path);
            }
            continue;
        }
        if matched.is_empty() {
            continue;
        }
        if s.files_with {
            listed.push(path);
            continue;
        }
        if s.count {
            counts.push((path, matched.len() as u64));
            continue;
        }
        let mut shown_lines = BTreeSet::new();
        for &m in &matched {
            let from = m.saturating_sub(s.before);
            let to = (m + s.after).min(lines.len().saturating_sub(1));
            shown_lines.extend(from..=to);
        }
        let matched: BTreeSet<usize> = matched.into_iter().collect();
        for i in shown_lines {
            hits.push(Hit {
                path: path.clone(),
                line: i as u32 + 1,
                text: lines[i].to_owned(),
                context: !matched.contains(&i),
            });
        }
    }
    let found = if s.files_with || s.files_without {
        Found::Files(listed)
    } else if s.count {
        Found::Counts(counts)
    } else {
        Found::Lines(hits)
    };
    let mut out = Output::new(found, format!("built-in {}", tool.name()));
    out.cut = cut;
    out.notes = notes;
    Ok(out)
}

// ---------------------------------------------------------------- archivos

/// Una condición de `find`.
#[derive(Debug)]
enum Pred {
    Name(Regex),
    Path(Regex),
    Type(char),
    Prune,
    Not(Box<Pred>),
}

impl Pred {
    fn holds(&self, name: &str, shown: &str, is_dir: bool) -> bool {
        match self {
            Pred::Name(r) => r.is_match(name),
            Pred::Path(r) => r.is_match(shown),
            Pred::Type(t) => (*t == 'd') == is_dir,
            Pred::Prune => true,
            Pred::Not(p) => !p.holds(name, shown, is_dir),
        }
    }
}

struct Listing {
    roots: Vec<String>,
    /// Alternativas (`-o`) de condiciones que se cumplen todas.
    groups: Vec<Vec<Pred>>,
    min_depth: usize,
    max_depth: Option<usize>,
    hidden: bool,
    /// Rutas como `find` (`./src/a.rs`) o relativas a la raíz (`Get-ChildItem -Name`).
    names_only: bool,
}

fn find_spec(parsed: &[Arg], notes: &mut Vec<String>) -> Result<Listing> {
    let mut l = Listing {
        roots: vec![],
        groups: vec![vec![]],
        min_depth: 0,
        max_depth: None,
        hidden: true,
        names_only: false,
    };
    let mut negate = false;
    let mut expressions = false;
    for a in parsed {
        let pred = match a {
            Arg::Positional(p) if !expressions && p != "!" && p != "(" && p != ")" => {
                l.roots.push(p.clone());
                continue;
            }
            Arg::Positional(p) if p == "!" => {
                expressions = true;
                negate = true;
                continue;
            }
            Arg::Positional(_) => {
                expressions = true;
                continue;
            }
            Arg::Flag(name, value) => {
                expressions = true;
                let v = value.as_deref().unwrap_or("");
                match name.as_str() {
                    "-name" => glob::to_regex(v, false, false).map(Pred::Name),
                    "-iname" => glob::to_regex(v, false, true).map(Pred::Name),
                    "-path" | "-wholename" => glob::to_regex(v, true, false).map(Pred::Path),
                    "-ipath" | "-iwholename" => glob::to_regex(v, true, true).map(Pred::Path),
                    "-regex" => Regex::new(&format!("^(?:{v})$")).ok().map(Pred::Path),
                    "-iregex" => RegexBuilder::new(&format!("^(?:{v})$"))
                        .case_insensitive(true)
                        .build()
                        .ok()
                        .map(Pred::Path),
                    "-type" => v.chars().next().map(Pred::Type),
                    "-maxdepth" => {
                        l.max_depth = parse_num(Some(v));
                        continue;
                    }
                    "-mindepth" => {
                        l.min_depth = parse_num(Some(v)).unwrap_or(0);
                        continue;
                    }
                    "-prune" => Some(Pred::Prune),
                    "-not" => {
                        negate = true;
                        continue;
                    }
                    "-o" | "-or" => {
                        l.groups.push(vec![]);
                        continue;
                    }
                    "-a" | "-and" | "-print" | "-print0" | "-L" | "-P" | "-H" => continue,
                    _ => {
                        notes.push(ignored(name, Tool::Find));
                        continue;
                    }
                }
            }
        };
        if let Some(p) = pred {
            let p = if negate { Pred::Not(Box::new(p)) } else { p };
            negate = false;
            l.groups.last_mut().expect("siempre hay un grupo").push(p);
        }
    }
    if l.roots.is_empty() {
        l.roots.push(".".into());
    }
    Ok(l)
}

fn gci_spec(parsed: &[Arg], notes: &mut Vec<String>) -> Result<Listing> {
    let mut l = Listing {
        roots: vec![],
        groups: vec![vec![]],
        min_depth: 1,
        max_depth: Some(1),
        hidden: false,
        names_only: false,
    };
    let (mut recurse, mut depth) = (false, None);
    let mut includes = vec![];
    for a in parsed {
        match a {
            Arg::Positional(p) => l.roots.extend(split_ps_list(p)),
            Arg::Flag(name, value) => {
                let v = value.as_deref().unwrap_or("");
                match name.to_lowercase().as_str() {
                    "-path" | "-literalpath" => l.roots.extend(split_ps_list(v)),
                    "-filter" => includes.push(v.to_owned()),
                    "-include" => includes.extend(split_ps_list(v)),
                    "-exclude" => {
                        for g in split_ps_list(v) {
                            if let Some(r) = glob::to_regex(&g, false, true) {
                                l.groups[0].push(Pred::Not(Box::new(Pred::Name(r))));
                            }
                        }
                    }
                    "-recurse" | "-r" | "-s" => recurse = true,
                    "-depth" => depth = parse_num(Some(v)),
                    "-file" | "-af" => l.groups[0].push(Pred::Type('f')),
                    "-directory" | "-ad" => l.groups[0].push(Pred::Type('d')),
                    "-name" => l.names_only = true,
                    "-force" | "-hidden" | "-h" => l.hidden = true,
                    "-erroraction" | "-ea" => {}
                    _ => notes.push(ignored(name, Tool::GetChildItem)),
                }
            }
        }
    }
    // `Get-ChildItem src\*.rs`: el comodín de la ruta es un filtro de nombre
    let mut roots = vec![];
    for r in std::mem::take(&mut l.roots) {
        let r = r.replace('\\', "/");
        match r.rsplit_once('/').filter(|_| glob::is_glob(&r)) {
            Some((dir, pat)) => {
                roots.push(if dir.is_empty() {
                    "/".into()
                } else {
                    dir.to_owned()
                });
                includes.push(pat.to_owned());
            }
            None if glob::is_glob(&r) => {
                roots.push(".".into());
                includes.push(r);
            }
            None => roots.push(r),
        }
    }
    l.roots = if roots.is_empty() {
        vec![".".into()]
    } else {
        roots
    };
    if !includes.is_empty() {
        let any: Vec<Regex> = includes
            .iter()
            .filter_map(|g| glob::to_regex(g, false, true))
            .collect();
        let re = Regex::new(
            &any.iter()
                .map(|r| format!("(?:{})", r.as_str()))
                .collect::<Vec<_>>()
                .join("|"),
        )?;
        let ci = RegexBuilder::new(re.as_str())
            .case_insensitive(true)
            .build()?;
        l.groups[0].push(Pred::Name(ci));
    }
    if recurse || depth.is_some() {
        l.max_depth = depth.map(|d| d + 1);
    }
    Ok(l)
}

fn ls_spec(parsed: &[Arg], notes: &mut Vec<String>) -> Listing {
    let mut l = Listing {
        roots: args::positionals(parsed)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        groups: vec![vec![]],
        min_depth: 1,
        max_depth: Some(1),
        hidden: false,
        names_only: false,
    };
    for a in parsed {
        if let Arg::Flag(name, _) = a {
            for c in name.trim_start_matches('-').chars() {
                match c {
                    'R' => l.max_depth = None,
                    'a' | 'A' => l.hidden = true,
                    'l' | '1' | 'h' | 'F' | 'p' | 't' | 'r' | 'S' | 'G' | 'C' => {}
                    _ => notes.push(ignored(&format!("-{c}"), Tool::Ls)),
                }
            }
        }
    }
    if l.roots.is_empty() {
        l.roots.push(".".into());
    }
    l
}

/// `find`, `ls` o `Get-ChildItem` con el motor interno.
pub fn files(tool: Tool, parsed: &[Arg], cwd: &Path, run: &Run) -> Result<Output> {
    let mut notes = vec![];
    let l = match tool {
        Tool::Find => find_spec(parsed, &mut notes)?,
        Tool::GetChildItem => gci_spec(parsed, &mut notes)?,
        Tool::Ls => ls_spec(parsed, &mut notes),
        _ => unreachable!("listado de archivos"),
    };
    let deadline = Instant::now() + run.timeout;
    let mut out_paths = vec![];
    let mut cut = false;
    'roots: for root in &l.roots {
        let root_path = cwd.join(root);
        if !root_path.exists() {
            notes.push(format!(
                "{}: {root}: No such file or directory",
                tool.name()
            ));
            continue;
        }
        let mut walk = WalkBuilder::new(&root_path);
        walk.standard_filters(false)
            .hidden(!l.hidden)
            .sort_by_file_path(|a, b| a.cmp(b))
            .max_depth(l.max_depth);
        walk.filter_entry(|e| e.file_name() != ".git" && e.file_name() != ".unicorn");
        let mut pruned: Vec<PathBuf> = vec![];
        for e in walk.build().flatten() {
            if Instant::now() >= deadline || out_paths.len() >= run.max_lines {
                cut = true;
                break 'roots;
            }
            if e.depth() < l.min_depth || pruned.iter().any(|p| e.path().starts_with(p)) {
                continue;
            }
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            let rel = e.path().strip_prefix(&root_path).unwrap_or(e.path());
            let rel = rel.to_string_lossy().replace('\\', "/");
            let shown = match tool {
                Tool::Find if rel.is_empty() => root.clone(),
                Tool::Find => format!("{}/{rel}", root.trim_end_matches('/')),
                _ if l.names_only => rel.clone(),
                _ => tidy_path(&e.path().to_string_lossy(), cwd),
            };
            let name = e.file_name().to_string_lossy();
            let ok = l
                .groups
                .iter()
                .any(|g| g.iter().all(|p| p.holds(&name, &shown, is_dir)));
            let prunes = l.groups.iter().any(|g| {
                g.iter().any(|p| matches!(p, Pred::Prune))
                    && g.iter().all(|p| p.holds(&name, &shown, is_dir))
            });
            if prunes {
                pruned.push(e.path().to_path_buf());
                continue;
            }
            if ok {
                let shown = tidy_path(&shown, cwd);
                out_paths.push(if is_dir && tool != Tool::Find {
                    format!("{shown}/")
                } else {
                    shown
                });
            }
        }
    }
    out_paths.retain(|p| p != "." && !p.is_empty());
    let mut out = Output::new(Found::Files(out_paths), format!("built-in {}", tool.name()));
    out.cut = cut;
    out.notes = notes;
    Ok(out)
}

// ---------------------------------------------------------------- lectura

/// Qué parte de un archivo pidió la IA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slice {
    pub path: String,
    /// Primera línea (1-based) y última (inclusive); `None` = hasta el final.
    pub from: usize,
    pub to: Option<usize>,
    /// Desde el final: las últimas N líneas (`tail -n N`).
    pub last: Option<usize>,
    /// `sed -n '/re/p'`: solo las líneas que coinciden (regex ya en sintaxis extendida).
    pub matching: Option<String>,
    /// `cat -n`: líneas numeradas como cat.
    pub numbered: bool,
}

impl Slice {
    /// El archivo entero.
    fn whole(path: String) -> Self {
        Slice {
            path,
            from: 1,
            to: None,
            last: None,
            matching: None,
            numbered: false,
        }
    }
}

/// Archivo y rango de un comando de lectura (sirve con la herramienta real y con el respaldo).
pub fn read_slices(tool: Tool, parsed: &[Arg], notes: &mut Vec<String>) -> Result<Vec<Slice>> {
    let files: Vec<String> = args::positionals(parsed)
        .into_iter()
        .map(str::to_owned)
        .collect();
    Ok(match tool {
        Tool::Cat => {
            let numbered = args::has(parsed, &["-n", "--number"]);
            files
                .into_iter()
                .map(|p| Slice {
                    numbered,
                    ..Slice::whole(p)
                })
                .collect()
        }
        Tool::Head => {
            let (n, _) = line_count(parsed);
            files
                .into_iter()
                .map(|p| Slice {
                    to: Some(n),
                    ..Slice::whole(p)
                })
                .collect()
        }
        Tool::Tail => tail_slices(parsed, files),
        Tool::Sed => sed_slices(parsed, files),
        Tool::GetContent => get_content_slices(tool, parsed, files, notes),
        _ => unreachable!("lectura"),
    })
}

/// Cantidad de líneas de `head`/`tail` (por defecto 10) y si venía como `+N` (desde la línea N).
fn line_count(parsed: &[Arg]) -> (usize, bool) {
    let raw = args::value(parsed, &["-n", "--lines", "-NUM"]).unwrap_or("");
    match raw.strip_prefix('+') {
        Some(n) => (n.parse().unwrap_or(1), true),
        None => (raw.parse().unwrap_or(10), false),
    }
}

/// `tail -n N` (las últimas N) o `tail -n +N` (desde la línea N).
fn tail_slices(parsed: &[Arg], files: Vec<String>) -> Vec<Slice> {
    let (n, from_start) = line_count(parsed);
    files
        .into_iter()
        .map(|p| {
            if from_start {
                Slice {
                    from: n.max(1),
                    ..Slice::whole(p)
                }
            } else {
                Slice {
                    last: Some(n),
                    ..Slice::whole(p)
                }
            }
        })
        .collect()
}

/// `sed -n 'A,Bp'`, `'Np'`, `'A,$p'` y `'/re/p'`, con varios scripts (`-e` o `;`).
fn sed_slices(parsed: &[Arg], mut files: Vec<String>) -> Vec<Slice> {
    let mut scripts: Vec<String> = args::values(parsed, &["-e", "--expression"])
        .into_iter()
        .map(str::to_owned)
        .collect();
    // sin `-e`, el primer posicional es el script
    if scripts.is_empty() && !files.is_empty() {
        scripts.push(files.remove(0));
    }
    let extended = args::has(parsed, &["-E", "-r", "--regexp-extended"]);
    let mut out = vec![];
    for f in files {
        for script in scripts.iter().flat_map(|s| s.split(';')) {
            out.push(sed_address(script, extended, Slice::whole(f.clone())));
        }
    }
    out
}

/// Un script de `sed` (`/re/p`, `A,Bp`, `A,$p`, `Np`) aplicado a `base`.
fn sed_address(script: &str, extended: bool, base: Slice) -> Slice {
    let addr = script.trim().trim_end_matches('p');
    if let Some(re) = addr.strip_prefix('/').and_then(|a| a.strip_suffix('/')) {
        let re = if extended {
            re.to_owned()
        } else {
            basic_to_extended(re)
        };
        return Slice {
            matching: Some(re),
            ..base
        };
    }
    let (a, b) = addr.split_once(',').unwrap_or((addr, addr));
    let from = a.parse().unwrap_or(1);
    let to = if b == "$" {
        None
    } else {
        Some(b.parse().unwrap_or(from))
    };
    Slice { from, to, ..base }
}

/// Flags de `Get-Content` que se entienden; el resto se avisa como ignorado.
const GET_CONTENT_KNOWN: &[&str] = &[
    "-path",
    "-literalpath",
    "-totalcount",
    "-head",
    "-first",
    "-tail",
    "-last",
    "-encoding",
    "-raw",
    "-erroraction",
    "-ea",
];

/// `Get-Content -Path … [-TotalCount N | -Tail N]`.
fn get_content_slices(
    tool: Tool,
    parsed: &[Arg],
    files: Vec<String>,
    notes: &mut Vec<String>,
) -> Vec<Slice> {
    let mut paths = args::values_ci(parsed, &["-path", "-literalpath"])
        .into_iter()
        .flat_map(split_ps_list)
        .collect::<Vec<_>>();
    paths.extend(files);
    let first = |names: &[&str]| parse_num(args::values_ci(parsed, names).first().copied());
    let head = first(&["-totalcount", "-head", "-first"]);
    let tail = first(&["-tail", "-last"]);
    for a in parsed {
        if let Arg::Flag(n, _) = a
            && !GET_CONTENT_KNOWN.contains(&n.to_lowercase().as_str())
        {
            notes.push(ignored(n, tool));
        }
    }
    paths
        .into_iter()
        .map(|p| Slice {
            to: head,
            last: tail,
            ..Slice::whole(p)
        })
        .collect()
}

/// Lee un archivo de texto entero; los binarios se avisan.
pub fn read_text(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    if is_binary(&bytes) {
        bail!("{}: binary file", path.display());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Aplica un `Slice` al texto del archivo.
pub fn apply_slice(text: &str, slice: &Slice) -> Result<Content> {
    let all: Vec<&str> = text.lines().collect();
    let total = all.len();
    let (from, to) = match slice.last {
        Some(n) => (total.saturating_sub(n) + 1, total),
        None => (slice.from.max(1), slice.to.unwrap_or(total).min(total)),
    };
    let mut lines = vec![];
    let mut first_line = from as u32;
    if let Some(re) = &slice.matching {
        let re = Regex::new(re)?;
        let mut first = None;
        for (i, l) in all.iter().enumerate() {
            if re.is_match(l) {
                first.get_or_insert(i as u32 + 1);
                lines.push((*l).to_owned());
            }
        }
        first_line = first.unwrap_or(1);
    } else if from <= to {
        lines = all[from - 1..to].iter().map(|l| (*l).to_owned()).collect();
    }
    if slice.numbered {
        lines = lines
            .iter()
            .enumerate()
            .map(|(i, l)| format!("{:6}\t{l}", first_line as usize + i))
            .collect();
    }
    Ok(Content {
        path: Some(slice.path.clone()),
        first_line,
        lines,
        total_lines: Some(total as u32),
    })
}

/// `cat`, `head`, `tail`, `sed -n` o `Get-Content` con el motor interno.
pub fn read(tool: Tool, parsed: &[Arg], cwd: &Path) -> Result<Output> {
    let mut notes = vec![];
    let slices = read_slices(tool, parsed, &mut notes)?;
    if slices.is_empty() {
        bail!(
            "{}: falta el archivo (Unicorn no lee de una tubería)",
            tool.name()
        );
    }
    let mut merged: Option<Content> = None;
    for s in &slices {
        let text = read_text(&cwd.join(&s.path))
            .map_err(|e| anyhow::anyhow!("{}: {}: {e}", tool.name(), s.path))?;
        let c = apply_slice(&text, s)?;
        merged = Some(match merged {
            None => c,
            Some(mut m) => {
                // varios archivos: como `cat a b` (sin rangos por archivo)
                m.lines.extend(c.lines);
                m.path = None;
                m.total_lines = None;
                m
            }
        });
    }
    let mut out = Output::new(
        Found::Content(merged.expect("al menos un archivo")),
        format!("built-in {}", tool.name()),
    );
    out.notes = notes;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grep_basic_regex_alternation() {
        assert_eq!(basic_to_extended(r"foo\|bar(x)"), r"foo|bar\(x\)");
        assert_eq!(basic_to_extended(r"a\.b"), r"a\.b");
    }

    #[test]
    fn slices_cut_like_the_tools() {
        let text = "1\n2\n3\n4\n5";
        let s = |from, to, last| Slice {
            path: "f".into(),
            from,
            to,
            last,
            matching: None,
            numbered: false,
        };
        assert_eq!(
            apply_slice(text, &s(2, Some(3), None)).unwrap().lines,
            ["2", "3"]
        );
        let tail = apply_slice(text, &s(1, None, Some(2))).unwrap();
        assert_eq!(
            (tail.first_line, tail.lines),
            (4, vec!["4".to_owned(), "5".to_owned()])
        );
        assert_eq!(
            apply_slice(text, &s(4, None, None)).unwrap().lines,
            ["4", "5"]
        );
    }

    #[test]
    fn sed_regex_follows_its_syntax() {
        let matching = |argv: &[&str]| {
            let argv: Vec<String> = argv.iter().map(|x| x.to_string()).collect();
            let parsed = Tool::Sed.scan(&argv);
            let slices = read_slices(Tool::Sed, &parsed, &mut vec![]).unwrap();
            slices[0].matching.clone().unwrap()
        };
        // con -E la alternancia es `|`; sin -E, `|` es literal y `\|` alterna
        assert_eq!(matching(&["-nE", "/a|c/p", "f"]), "a|c");
        assert_eq!(matching(&["-n", "/a|c/p", "f"]), r"a\|c");
        assert_eq!(matching(&["-n", r"/a\|c/p", "f"]), "a|c");
    }
}
