//! Lectura: `cat`, `head`, `tail`, `sed -n` y `Get-Content`.
use std::path::Path;

use anyhow::{Result, bail};
use regex::Regex;

use super::super::args::{self, Arg};
use super::super::found::{Content, Found, Output};
use super::super::tool::Tool;
use super::{basic_to_extended, engine, ignored, parse_num, split_ps_list};
use crate::content::{FileText, read_text};

/// Lo que nombra un atajo de lectura además del archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<'a> {
    /// `ARCHIVO:A-B` o `ARCHIVO:A`, con `from <= to`.
    Lines { from: usize, to: usize },
    /// `ARCHIVO#nombre`: la definición de un símbolo.
    Symbol(&'a str),
}

/// Separa `ARCHIVO:A-B`, `ARCHIVO:A` y `ARCHIVO#nombre`; cualquier otra cosa es solo la ruta.
/// Una sola regla para todos los que leen rutas de comandos: lo que sigue a `:` tiene que ser
/// un número o un rango, así `C:\x\a.rs` sigue siendo una ruta.
pub fn split_target(token: &str) -> (&str, Option<Target<'_>>) {
    if let Some((path, name)) = token.rsplit_once('#')
        && !path.is_empty()
        && !name.is_empty()
    {
        return (path, Some(Target::Symbol(name)));
    }
    let Some((path, range)) = token.rsplit_once(':') else {
        return (token, None);
    };
    let (a, b) = range.split_once('-').unwrap_or((range, range));
    match (a.parse::<usize>(), b.parse::<usize>()) {
        (Ok(a), Ok(b)) if path.len() > 1 => (
            path,
            Some(Target::Lines {
                from: a.min(b),
                to: a.max(b),
            }),
        ),
        _ => (token, None),
    }
}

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
pub fn read_slices(tool: Tool, parsed: &[Arg], notes: &mut Vec<String>) -> Vec<Slice> {
    let files: Vec<String> = args::positionals(parsed)
        .into_iter()
        .map(str::to_owned)
        .collect();
    match tool {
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
    }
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

/// Aviso de que `path` se leyó convertido: las líneas son las del Markdown, no las del archivo.
pub fn converted_note(path: &str, file: &FileText) -> Option<String> {
    let summary = file.converted.as_ref()?;
    Some(format!(
        "NOTE: {path} read as Markdown converted from {summary}; line numbers refer to it"
    ))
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
    let slices = read_slices(tool, parsed, &mut notes);
    if slices.is_empty() {
        bail!(
            "{}: missing file (Unicorn does not read from a pipe)",
            tool.name()
        );
    }
    let mut merged: Option<Content> = None;
    for s in &slices {
        let file = read_text(&cwd.join(&s.path))
            .map_err(|e| anyhow::anyhow!("{}: {}: {e}", tool.name(), s.path))?;
        notes.extend(converted_note(&s.path, &file));
        let c = apply_slice(&file.text, s)?;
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
        engine(tool),
    );
    out.notes = notes;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_splits_lines_and_symbols_but_not_drive_letters() {
        let lines = |from, to| Some(Target::Lines { from, to });
        assert_eq!(split_target("a.rs"), ("a.rs", None));
        assert_eq!(split_target("a.rs:12"), ("a.rs", lines(12, 12)));
        assert_eq!(split_target("a.rs:9-3"), ("a.rs", lines(3, 9)));
        assert_eq!(
            split_target("a.rs#Foo"),
            ("a.rs", Some(Target::Symbol("Foo")))
        );
        assert_eq!(split_target(r"C:\x\a.rs"), (r"C:\x\a.rs", None));
        assert_eq!(split_target(r"C:\x\a.rs:4"), (r"C:\x\a.rs", lines(4, 4)));
        assert_eq!(split_target("a.rs:x"), ("a.rs:x", None));
        assert_eq!(split_target("#"), ("#", None));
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
            let slices = read_slices(Tool::Sed, &parsed, &mut vec![]);
            slices[0].matching.clone().unwrap()
        };
        // con -E la alternancia es `|`; sin -E, `|` es literal y `\|` alterna
        assert_eq!(matching(&["-nE", "/a|c/p", "f"]), "a|c");
        assert_eq!(matching(&["-n", "/a|c/p", "f"]), r"a\|c");
        assert_eq!(matching(&["-n", r"/a\|c/p", "f"]), "a|c");
    }
}
