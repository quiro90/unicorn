//! Listado de archivos: `find`, `ls` y `Get-ChildItem`.
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Result;
use ignore::WalkBuilder;
use regex::{Regex, RegexBuilder};

use super::super::args::{self, Arg};
use super::super::found::{Cut, Found, Output, tidy_path};
use super::super::glob;
use super::super::tool::Tool;
use super::{Reach, Scope, engine, ignored, parse_num, split_ps_list};
use crate::config::Run;
use crate::content::{self, Target, archive};
use crate::exclude::Exclusions;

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
        let any: Vec<String> = includes
            .iter()
            .filter_map(|g| glob::to_regex(g, false, true))
            .map(|r| format!("(?:{})", r.as_str()))
            .collect();
        let name = RegexBuilder::new(&any.join("|"))
            .case_insensitive(true)
            .build()?;
        l.groups[0].push(Pred::Name(name));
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

/// Una entrada del recorrido: real o dentro de un comprimido.
struct Visit {
    path: PathBuf,
    depth: usize,
    is_dir: bool,
}

/// El recorrido del disco; cada comprimido suma sus entradas justo después de él.
fn disk_visits(
    root: &Path,
    l: &Listing,
    exclusions: &Exclusions,
) -> Box<dyn Iterator<Item = Visit>> {
    let mut walk = WalkBuilder::new(root);
    walk.standard_filters(false)
        .hidden(!l.hidden)
        .sort_by_file_path(|a, b| a.cmp(b))
        .max_depth(l.max_depth);
    let exclusions = exclusions.clone();
    walk.filter_entry(move |e| {
        let is_dir = e.file_type().is_some_and(|t| t.is_dir());
        e.depth() == 0 || !exclusions.hides(e.path(), is_dir)
    });
    Box::new(walk.build().flatten().flat_map(|e| {
        let is_dir = e.file_type().is_some_and(|t| t.is_dir());
        let size = e.metadata().map_or(0, |m| m.len());
        let mut out = vec![Visit {
            path: e.path().to_path_buf(),
            depth: e.depth(),
            is_dir,
        }];
        if !is_dir && archive::expands(&e.path().to_string_lossy(), size, e.depth() == 0) {
            out.extend(archive_visits(e.path(), "", e.path(), e.depth()));
        }
        out
    }))
}

/// Las visitas de `candidates` bajo `root`, sin recorrer el disco: cada archivo con sus carpetas
/// (así `-prune` y la profundidad funcionan igual) y, si es un comprimido, sus entradas.
fn candidate_visits(root: &Path, candidates: &[PathBuf]) -> Vec<Visit> {
    let mut visits: std::collections::BTreeMap<PathBuf, Visit> = Default::default();
    for c in candidates {
        let Ok(rel) = c.strip_prefix(root) else {
            continue;
        };
        let parts: Vec<_> = rel.components().collect();
        let mut dir = root.to_path_buf();
        for (depth, part) in parts.iter().enumerate().take(parts.len().saturating_sub(1)) {
            dir.push(part);
            visits.entry(dir.clone()).or_insert(Visit {
                path: dir.clone(),
                depth: depth + 1,
                is_dir: true,
            });
        }
        let depth = parts.len();
        visits.insert(
            c.clone(),
            Visit {
                path: c.clone(),
                depth,
                is_dir: false,
            },
        );
        let size = std::fs::metadata(c).map_or(0, |m| m.len());
        if archive::expands(&c.to_string_lossy(), size, depth == 0) {
            for v in archive_visits(c, "", c, depth) {
                visits.insert(v.path.clone(), v);
            }
        }
    }
    visits.into_values().collect()
}

/// Carpetas y archivos de `archive` bajo `prefix`, con la profundidad que tendrían colgando de
/// `base` (que está a `depth`).
fn archive_visits(archive: &Path, prefix: &str, base: &Path, depth: usize) -> Vec<Visit> {
    let Ok(listing) = archive::list(archive) else {
        return vec![];
    };
    archive::tree(&listing, prefix)
        .into_iter()
        .map(|(rel, is_dir)| Visit {
            depth: depth + 1 + rel.matches('/').count(),
            path: base.join(rel),
            is_dir,
        })
        .collect()
}

/// `find`, `ls` o `Get-ChildItem` con el motor interno.
pub fn files(
    tool: Tool,
    parsed: &[Arg],
    cwd: &Path,
    run: &Run,
    exclusions: &Exclusions,
) -> Result<Output> {
    files_in(tool, parsed, cwd, run, Reach::Walk(exclusions))
}

/// El mismo listado, solo con lo que hay dentro de los comprimidos de `opaque` (los documentos
/// y comprimidos del alcance, ya juntados): se suma a la salida de la herramienta real, que
/// lista lo demás. `None` si terminó sin encontrar nada o la herramienta no tiene motor interno.
pub fn files_opaque(
    tool: Tool,
    parsed: &[Arg],
    cwd: &Path,
    run: &Run,
    opaque: &[PathBuf],
) -> Option<Output> {
    if !matches!(tool, Tool::Find | Tool::Ls | Tool::GetChildItem) {
        return None;
    }
    let out = files_in(tool, parsed, cwd, run, Reach::Only(opaque)).ok()?;
    (!out.found.is_empty() || out.cut.is_some()).then_some(out)
}

/// Qué recorre un listado (raíces `.` si no nombra ninguna); `None` sin motor interno. Los
/// listados no respetan `.gitignore`, como `find` y `ls`.
pub fn files_scope(tool: Tool, parsed: &[Arg]) -> Option<Scope> {
    let l = match tool {
        Tool::Find => find_spec(parsed, &mut vec![]),
        Tool::GetChildItem => gci_spec(parsed, &mut vec![]).ok()?,
        Tool::Ls => ls_spec(parsed, &mut vec![]),
        _ => return None,
    };
    Some(Scope {
        roots: l.roots,
        hidden: l.hidden,
        ignore: false,
        max_depth: l.max_depth,
    })
}

/// El listado del alcance o, con [`Reach::Only`], solo lo que hay dentro de esos comprimidos.
fn files_in(tool: Tool, parsed: &[Arg], cwd: &Path, run: &Run, reach: Reach) -> Result<Output> {
    let everything = matches!(reach, Reach::Walk(_));
    let keep = |p: &Path| everything || archive::split(&p.to_string_lossy()).is_some();
    let mut notes = vec![];
    let l = match tool {
        Tool::Find => find_spec(parsed, &mut notes),
        Tool::GetChildItem => gci_spec(parsed, &mut notes)?,
        Tool::Ls => ls_spec(parsed, &mut notes),
        _ => unreachable!("listado de archivos"),
    };
    let deadline = Instant::now() + run.timeout;
    let mut out_paths = vec![];
    let mut cut = None;
    'roots: for root in &l.roots {
        let root_path = cwd.join(root);
        let visits: Box<dyn Iterator<Item = Visit>> = match content::resolve(&root_path) {
            Target::Missing => {
                notes.push(format!(
                    "{}: {root}: No such file or directory",
                    tool.name()
                ));
                continue;
            }
            // dentro de un comprimido: sus entradas, como una carpeta
            Target::Entry { archive, name } => {
                Box::new(archive_visits(&archive, &name, &root_path, 0).into_iter())
            }
            Target::Disk(_) => match reach {
                Reach::Only(c) => Box::new(candidate_visits(&root_path, c).into_iter()),
                Reach::Walk(exclusions) => disk_visits(&root_path, &l, exclusions),
            },
        };
        let mut pruned: Vec<PathBuf> = vec![];
        for v in visits {
            if out_paths.len() >= run.max_lines {
                cut = Some(Cut::Lines(run.max_lines));
                break 'roots;
            }
            if Instant::now() >= deadline {
                cut = Some(Cut::Time(run.timeout));
                break 'roots;
            }
            let too_deep = l.max_depth.is_some_and(|m| v.depth > m);
            if too_deep || v.depth < l.min_depth || pruned.iter().any(|p| v.path.starts_with(p)) {
                continue;
            }
            let is_dir = v.is_dir;
            let rel = v.path.strip_prefix(&root_path).unwrap_or(&v.path);
            let rel = rel.to_string_lossy().replace('\\', "/");
            let shown = match tool {
                Tool::Find if rel.is_empty() => root.clone(),
                Tool::Find => format!("{}/{rel}", root.trim_end_matches('/')),
                _ if l.names_only => rel.clone(),
                _ => tidy_path(&v.path.to_string_lossy(), cwd),
            };
            let name = v
                .path
                .file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default();
            let ok = l
                .groups
                .iter()
                .any(|g| g.iter().all(|p| p.holds(&name, &shown, is_dir)));
            let prunes = l.groups.iter().any(|g| {
                g.iter().any(|p| matches!(p, Pred::Prune))
                    && g.iter().all(|p| p.holds(&name, &shown, is_dir))
            });
            if prunes {
                pruned.push(v.path.clone());
                continue;
            }
            if ok && keep(&v.path) {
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
