//! La herramienta real: se le suman los flags mínimos para que su salida sea legible y estable
//! (`rg -n --no-heading --with-filename -0`, `grep -H -n --null`) sin cambiar lo que pidió la IA, se
//! ejecuta sin shell y se lee. Si no está instalada, responde el respaldo interno.
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::args::{self, Arg};
use super::builtin;
use super::exec::{self, Ran, is_ps_parameter, ps_quote};
use super::found::{Found, Output, parse_counts, parse_files, parse_null_lines};
use super::tool::{Family, Tool};
use crate::config::Run;

/// Cómo leer la salida de una búsqueda según sus flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Lines,
    Files,
    Counts,
    /// `-q`, `--json` u otros: el texto tal cual, sin rankear.
    Raw,
}

fn search_shape(tool: Tool, parsed: &[Arg]) -> Shape {
    let has = |n: &[&str]| args::has(parsed, n);
    if has(&[
        "-q",
        "--quiet",
        "--json",
        "--stats",
        "--type-list",
        "--files-without-match",
        "-L",
    ]) {
        return if has(&["-L", "--files-without-match"]) {
            Shape::Files
        } else {
            Shape::Raw
        };
    }
    if has(&["-l", "--files-with-matches"]) || (tool == Tool::Rg && has(&["--files"])) {
        return Shape::Files;
    }
    if has(&["-c", "--count", "--count-matches"]) {
        return Shape::Counts;
    }
    Shape::Lines
}

/// PowerShell: `pwsh` o, si no está, `powershell`.
fn powershell() -> Option<PathBuf> {
    exec::locate("pwsh").or_else(|| exec::locate("powershell"))
}

/// El comando de PowerShell con cada argumento de la IA como literal: los nombres de parámetro
/// se validan y los valores van entre comillas simples (nunca se interpretan).
pub(super) fn ps_command(tool: Tool, parsed: &[Arg]) -> Option<String> {
    let mut cmd = tool.name().to_owned();
    for a in parsed {
        match a {
            Arg::Flag(name, value) => {
                if !is_ps_parameter(name) {
                    return None;
                }
                cmd.push(' ');
                cmd.push_str(name);
                if let Some(v) = value {
                    cmd.push(' ');
                    cmd.push_str(&ps_value(name, v));
                }
            }
            Arg::Positional(p) => {
                cmd.push(' ');
                cmd.push_str(&ps_quote(p));
            }
        }
    }
    let tail = match tool {
        Tool::SelectString => {
            " | ForEach-Object { $m = $_; $n = $m.LineNumber; \
             if ($m.Context) { $i = $n - $m.Context.PreContext.Count; foreach ($l in $m.Context.PreContext) { $m.Path + [char]0 + $i + '-' + $l; $i++ } }; \
             $m.Path + [char]0 + $n + ':' + $m.Line; \
             if ($m.Context) { $i = $n + 1; foreach ($l in $m.Context.PostContext) { $m.Path + [char]0 + $i + '-' + $l; $i++ } } }"
        }
        Tool::GetChildItem => {
            " | ForEach-Object { if ($_ -is [string]) { $_ } elseif ($_.PSIsContainer) { $_.FullName + '/' } else { $_.FullName } }"
        }
        _ => "",
    };
    Some(cmd + tail)
}

/// Un valor de parámetro: números, listas de números y `$true`/`$false` van tal cual; listas
/// con coma de `-Include`/`-Exclude`/`-Path` como arreglo; lo demás, literal.
fn ps_value(name: &str, v: &str) -> String {
    if v.chars().all(|c| c.is_ascii_digit() || c == ',') && !v.is_empty() {
        return v.to_owned();
    }
    if v.eq_ignore_ascii_case("$true") || v.eq_ignore_ascii_case("$false") {
        return v.to_lowercase();
    }
    let lower = name.to_lowercase();
    if matches!(
        lower.as_str(),
        "-include" | "-exclude" | "-path" | "-literalpath"
    ) && v.contains(',')
    {
        return builtin::split_ps_list(v)
            .iter()
            .map(|p| ps_quote(p))
            .collect::<Vec<_>>()
            .join(",");
    }
    ps_quote(v)
}

/// Parámetros que el respaldo resuelve igual que PowerShell (evita arrancar `pwsh`, 300–500 ms).
fn ps_is_simple(tool: Tool, parsed: &[Arg]) -> bool {
    let simple: &[&str] = match tool {
        Tool::SelectString => &[
            "-pattern",
            "-path",
            "-literalpath",
            "-simplematch",
            "-casesensitive",
            "-context",
            "-include",
            "-exclude",
            "-notmatch",
            "-list",
        ],
        Tool::GetChildItem => &[
            "-path",
            "-literalpath",
            "-filter",
            "-include",
            "-exclude",
            "-recurse",
            "-depth",
            "-file",
            "-directory",
            "-name",
            "-force",
        ],
        Tool::GetContent => &[
            "-path",
            "-literalpath",
            "-totalcount",
            "-head",
            "-first",
            "-tail",
            "-last",
        ],
        _ => return false,
    };
    parsed.iter().all(|a| match a {
        Arg::Flag(n, _) => simple.contains(&n.to_lowercase().as_str()),
        Arg::Positional(_) => true,
    })
}

/// Ejecuta `tool` (real o respaldo) y devuelve su salida normalizada.
pub fn run(tool: Tool, argv: &[String], cwd: &Path, limits: &Run) -> Result<Output> {
    let parsed = tool.scan(argv);
    if tool.is_powershell() {
        return run_powershell(tool, &parsed, cwd, limits);
    }
    let Some(program) = exec::locate(tool.name()) else {
        return fallback(tool, &parsed, cwd, limits);
    };
    match tool.family() {
        Family::Search => {
            let shape = search_shape(tool, &parsed);
            let mut real: Vec<String> = match (tool, shape) {
                (Tool::Rg, Shape::Lines) => [
                    "-n",
                    "--no-heading",
                    "--with-filename",
                    "--null",
                    "--color",
                    "never",
                ]
                .map(String::from)
                .to_vec(),
                (Tool::Rg, Shape::Counts) => ["--with-filename", "--null", "--color", "never"]
                    .map(String::from)
                    .to_vec(),
                // `--null` y no `-Z`: en el grep de BSD (macOS) `-Z` es descomprimir
                (Tool::Grep, Shape::Lines) => ["-H", "-n", "--null", "--color=never"]
                    .map(String::from)
                    .to_vec(),
                (Tool::Grep, Shape::Counts) => ["-H", "--null"].map(String::from).to_vec(),
                (Tool::Rg, _) => vec!["--color".into(), "never".into()],
                _ => vec![],
            };
            real.extend(argv.iter().cloned());
            let ran = exec::run(&program, &real, cwd, limits.max_lines, limits.timeout)?;
            let found = match shape {
                Shape::Lines => Found::Lines(parse_null_lines(&ran.lines, cwd)),
                Shape::Files => Found::Files(parse_files(&ran.lines, cwd)),
                Shape::Counts => Found::Counts(parse_counts(&ran.lines, cwd)),
                Shape::Raw => raw_content(&ran),
            };
            Ok(finish(found, ran, tool, search_failed))
        }
        Family::Files => {
            let ran = exec::run(&program, argv, cwd, limits.max_lines, limits.timeout)?;
            let found = Found::Files(listing(tool, &ran.lines, cwd));
            Ok(finish(found, ran, tool, |code, _| {
                code.is_some_and(|c| c != 0)
            }))
        }
        Family::Read => {
            let ran = exec::run(&program, argv, cwd, limits.max_lines, limits.timeout)?;
            let mut notes = vec![];
            let slices = builtin::read_slices(tool, &parsed, &mut notes).unwrap_or_default();
            let mut found = raw_content(&ran);
            if let (Found::Content(c), [only]) = (&mut found, slices.as_slice()) {
                c.path = Some(only.path.clone());
                let total = builtin::read_text(&cwd.join(&only.path))
                    .map(|t| t.lines().count())
                    .ok();
                c.total_lines = total.map(|t| t as u32);
                c.first_line = match (only.last, total) {
                    (Some(n), Some(t)) => (t.saturating_sub(n) + 1) as u32,
                    _ => only.from as u32,
                };
            }
            Ok(finish(found, ran, tool, |code, _| {
                code.is_some_and(|c| c != 0)
            }))
        }
        Family::Web | Family::Fetch => unreachable!("web no pasa por aquí"),
    }
}

/// `ls -l` y similares: la ruta es el último campo; `ls` de una carpeta da nombres sueltos.
fn listing(tool: Tool, lines: &[String], cwd: &Path) -> Vec<String> {
    if tool != Tool::Ls {
        return parse_files(lines, cwd);
    }
    lines
        .iter()
        .filter(|l| !l.is_empty() && !l.starts_with("total "))
        .map(|l| {
            let long = l.len() > 10
                && l.as_bytes()[0].is_ascii_alphabetic()
                && l.contains(' ')
                && l.chars().nth(1).is_some_and(|c| matches!(c, 'r' | '-'));
            if long {
                l.split_whitespace().last().unwrap_or(l).to_owned()
            } else {
                l.clone()
            }
        })
        .collect()
}

/// Lo que no es lectura (`sed -i`, `find -delete`…): la herramienta real tal cual, sin flags
/// agregados ni ranking. Sin la herramienta no hay respaldo: el motor interno no escribe.
pub fn direct(program_name: &str, argv: &[String], cwd: &Path, limits: &Run) -> Result<Ran> {
    // `locate` descarta System32: su `find.exe` busca texto
    let Some(program) = exec::locate(program_name) else {
        anyhow::bail!(
            "{program_name} is not installed: unicorn does not emulate this, run it directly"
        );
    };
    exec::run(&program, argv, cwd, limits.max_lines, limits.timeout)
}

fn raw_content(ran: &Ran) -> Found {
    Found::Content(super::found::Content {
        path: None,
        first_line: 1,
        lines: ran.lines.clone(),
        total_lines: None,
    })
}

/// `rg`/`grep` salen con 1 cuando no hay coincidencias: no es un error.
fn search_failed(code: Option<i32>, stderr: &str) -> bool {
    code.is_some_and(|c| c >= 2) || (code == Some(1) && !stderr.trim().is_empty())
}

fn finish(
    found: Found,
    ran: Ran,
    tool: Tool,
    failed: impl Fn(Option<i32>, &str) -> bool,
) -> Output {
    let mut out = Output::new(found, tool.name());
    out.cut = ran.cut || ran.timed_out;
    if failed(ran.code, &ran.stderr) {
        out.error = Some(ran.stderr.trim().to_owned()).filter(|e| !e.is_empty());
        if out.error.is_none() {
            out.error = Some(format!(
                "{} exited with code {}",
                tool.name(),
                ran.code.unwrap_or(-1)
            ));
        }
    } else if !ran.stderr.trim().is_empty() {
        // avisos de la herramienta (archivos sin permiso…): primeras líneas
        out.notes.extend(
            ran.stderr
                .lines()
                .take(3)
                .map(|l| format!("{}: {l}", tool.name())),
        );
    }
    if ran.timed_out {
        out.notes
            .push("NOTE: time limit reached; output is partial".into());
    }
    out
}

fn fallback(tool: Tool, parsed: &[Arg], cwd: &Path, limits: &Run) -> Result<Output> {
    match tool.family() {
        Family::Search => builtin::search(tool, parsed, cwd, limits),
        Family::Files => builtin::files(tool, parsed, cwd, limits),
        Family::Read => builtin::read(tool, parsed, cwd),
        Family::Web | Family::Fetch => unreachable!("web no pasa por aquí"),
    }
}

fn run_powershell(tool: Tool, parsed: &[Arg], cwd: &Path, limits: &Run) -> Result<Output> {
    let shell = powershell();
    let command = ps_command(tool, parsed);
    let (Some(shell), Some(command), false) = (shell, command, ps_is_simple(tool, parsed)) else {
        return fallback(tool, parsed, cwd, limits);
    };
    let argv = vec![
        "-NoProfile".to_owned(),
        "-NonInteractive".to_owned(),
        "-Command".to_owned(),
        command,
    ];
    let ran = exec::run(&shell, &argv, cwd, limits.max_lines, limits.timeout)?;
    let found = match tool {
        Tool::SelectString => Found::Lines(parse_null_lines(&ran.lines, cwd)),
        Tool::GetChildItem => Found::Files(parse_files(&ran.lines, cwd)),
        _ => raw_content(&ran),
    };
    let mut out = finish(found, ran, tool, |code, err| {
        code.is_some_and(|c| c != 0) && !err.trim().is_empty()
    });
    if let Found::Content(c) = &mut out.found {
        let mut notes = vec![];
        if let Ok(slices) = builtin::read_slices(tool, parsed, &mut notes)
            && let [only] = slices.as_slice()
        {
            c.path = Some(only.path.clone());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn powershell_arguments_never_become_code() {
        let parsed =
            Tool::SelectString.scan(&s(&["-Pattern", "x'; Remove-Item *; '", "-Path", "a.rs"]));
        let cmd = ps_command(Tool::SelectString, &parsed).unwrap();
        assert!(cmd.starts_with("Select-String -Pattern 'x''; Remove-Item *; ''' -Path 'a.rs'"));
        let bad = Tool::GetChildItem.scan(&s(&["-Path;Remove-Item", "x"]));
        assert!(ps_command(Tool::GetChildItem, &bad).is_none());
    }

    #[test]
    fn shapes_follow_the_flags() {
        let shape = |a: &[&str]| search_shape(Tool::Rg, &Tool::Rg.scan(&s(a)));
        assert_eq!(shape(&["-l", "x"]), Shape::Files);
        assert_eq!(shape(&["-c", "x"]), Shape::Counts);
        assert_eq!(shape(&["--files"]), Shape::Files);
        assert_eq!(shape(&["-i", "x"]), Shape::Lines);
    }
}
