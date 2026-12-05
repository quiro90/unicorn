//! Listado de archivos: `find`, `ls` y `Get-ChildItem`.
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Result;
use ignore::WalkBuilder;
use regex::{Regex, RegexBuilder};

use super::super::args::{self, Arg};
use super::super::found::{Found, Output, tidy_path};
use super::super::glob;
use super::super::tool::Tool;
use super::{engine, ignored, parse_num, split_ps_list};
use crate::config::Run;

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

fn find_spec(parsed: &[Arg], notes: &mut Vec<String>) -> Listing {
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
    l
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
        Tool::Find => find_spec(parsed, &mut notes),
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
    let mut out = Output::new(Found::Files(out_paths), engine(tool));
    out.cut = cut;
    out.notes = notes;
    Ok(out)
}
