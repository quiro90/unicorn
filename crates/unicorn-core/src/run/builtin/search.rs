//! Búsqueda de contenido: `rg`, `grep` y `Select-String`.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Result, bail};
use ignore::WalkBuilder;
use ignore::overrides::OverrideBuilder;
use regex::{Regex, RegexBuilder};

use super::super::args::{self, Arg};
use super::super::found::{Found, Hit, Output, tidy_path};
use super::super::glob;
use super::super::tool::Tool;
use super::{basic_to_extended, engine, ignored, is_binary, parse_num, split_ps_list};
use crate::config::Run;

/// Archivos más grandes que esto no se leen al buscar.
const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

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

fn rg_grep_spec(tool: Tool, parsed: &[Arg], s: &mut Search, notes: &mut Vec<String>) -> Result<()> {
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
    let mut positional = args::positionals(parsed).into_iter().map(str::to_owned);
    if s.patterns.is_empty() && !s.list_files {
        s.patterns.extend(positional.next());
    }
    s.paths = positional.collect();
    if s.patterns.is_empty() && !s.list_files {
        bail!("{}: falta el patrón", tool.name());
    }
    Ok(())
}

fn select_string_spec(parsed: &[Arg], s: &mut Search, notes: &mut Vec<String>) -> Result<()> {
    for a in parsed {
        let Arg::Flag(name, value) = a else { continue };
        let v = value.as_deref();
        match name.to_lowercase().as_str() {
            "-pattern" => s.patterns.extend(v.map(split_ps_list).unwrap_or_default()),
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
    let ignore_files = s.gitignore && !s.no_ignore;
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
            .git_ignore(ignore_files)
            .git_exclude(ignore_files)
            .git_global(ignore_files)
            .ignore(ignore_files)
            .parents(ignore_files)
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
    let insensitive = s.case_insensitive();
    let [pattern] = <[String; 1]>::try_from(s.patterns).ok()?;
    Some((pattern, insensitive))
}

/// `rg`, `grep` o `Select-String` con el motor interno.
pub fn search(tool: Tool, parsed: &[Arg], cwd: &Path, run: &Run) -> Result<Output> {
    let mut notes = vec![];
    let s = search_spec(tool, parsed, &mut notes)?;
    let deadline = Instant::now() + run.timeout;
    let files = search_files(&s, cwd, tool, &mut notes)?;
    if s.list_files {
        let list = files.iter().map(|f| shown(f, cwd)).collect();
        let mut out = Output::new(Found::Files(list), engine(tool));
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
    let mut out = Output::new(found, engine(tool));
    out.cut = cut;
    out.notes = notes;
    Ok(out)
}
