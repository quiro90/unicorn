//! La herramienta real: se le suman los flags mínimos para que su salida sea legible y estable
//! (`rg -n --no-heading --with-filename -0`, `grep -H -n --null`) sin cambiar lo que pidió la IA, se
//! ejecuta sin shell y se lee. Si no está instalada, responde el respaldo interno.
use std::path::Path;

use anyhow::Result;

use super::args::{self, Arg};
use super::builtin;
use super::exec::{self, Ran, is_ps_parameter, ps_quote};
use super::found::{Found, Hit, Output, parse_counts, parse_files, parse_null_lines, tidy_path};
use super::tool::{Family, Tool};
use crate::config::Run;
use crate::content;
use crate::exclude::Exclusions;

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
    if tool == Tool::Findstr {
        return if has(&["/m"]) {
            Shape::Files
        } else {
            Shape::Lines
        };
    }
    if has(&["-l", "--files-with-matches", "--name-only"])
        || (tool == Tool::Rg && has(&["--files"]))
    {
        return Shape::Files;
    }
    if has(&["-c", "--count", "--count-matches"]) {
        return Shape::Counts;
    }
    Shape::Lines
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

/// Ejecuta `tool` (real o respaldo) y devuelve su salida normalizada. Las herramientas reales no
/// leen documentos: si el comando los nombra responde el motor interno, y una búsqueda real suma
/// lo que el motor interno encuentra en los documentos del alcance.
pub fn run(
    tool: Tool,
    argv: &[String],
    cwd: &Path,
    limits: &Run,
    exclusions: &Exclusions,
) -> Result<Output> {
    let parsed = tool.scan(argv);
    if names_opaque(tool, &parsed) {
        return fallback(tool, &parsed, cwd, limits, exclusions);
    }
    let out = run_tool(tool, argv, &parsed, cwd, limits, exclusions)?;
    if out.engine.starts_with("built-in") {
        return Ok(out);
    }
    Ok(with_opaque(out, tool, &parsed, cwd, limits, exclusions))
}

/// El comando nombra un documento, un comprimido o una ruta dentro de uno.
fn names_opaque(tool: Tool, parsed: &[Arg]) -> bool {
    let paths: Vec<String> = match tool.family() {
        Family::Read => builtin::read_slices(tool, parsed, &mut vec![])
            .into_iter()
            .map(|s| s.path)
            .collect(),
        Family::Search | Family::Files => scope(tool, parsed).map_or_else(Vec::new, |s| s.roots),
        Family::Web | Family::Fetch => vec![],
    };
    paths.iter().any(|p| content::is_opaque(p))
}

fn scope(tool: Tool, parsed: &[Arg]) -> Option<builtin::Scope> {
    match tool.family() {
        Family::Search => builtin::search_scope(tool, parsed),
        Family::Files => builtin::files_scope(tool, parsed),
        _ => None,
    }
}

/// Suma a la salida de una búsqueda o un listado real lo que el motor interno encuentra en
/// documentos y dentro de comprimidos.
fn with_opaque(
    mut out: Output,
    tool: Tool,
    parsed: &[Arg],
    cwd: &Path,
    limits: &Run,
    exclusions: &Exclusions,
) -> Output {
    // un recorrido rápido junta los documentos y comprimidos del alcance; sin ninguno no hay
    // nada que sumar, y con alguno el motor interno trabaja solo sobre ellos
    let Some(s) = scope(tool, parsed) else {
        return out;
    };
    let roots: Vec<std::path::PathBuf> = s.roots.iter().map(|r| cwd.join(r)).collect();
    let opaque = crate::walk::opaque_files(&roots, s.hidden, s.ignore, s.max_depth, exclusions);
    if opaque.is_empty() {
        return out;
    }
    let extra = match tool.family() {
        Family::Search => builtin::search_opaque(tool, parsed, cwd, limits, &opaque),
        Family::Files => builtin::files_opaque(tool, parsed, cwd, limits, &opaque),
        _ => None,
    };
    let Some(extra) = extra else {
        return out;
    };
    match (&mut out.found, extra.found) {
        (Found::Lines(a), Found::Lines(b)) => a.extend(b),
        (Found::Files(a), Found::Files(b)) => a.extend(b),
        (Found::Counts(a), Found::Counts(b)) => a.extend(b),
        _ => {}
    }
    out
}

fn run_tool(
    tool: Tool,
    argv: &[String],
    parsed: &[Arg],
    cwd: &Path,
    limits: &Run,
    exclusions: &Exclusions,
) -> Result<Output> {
    if tool.is_powershell() {
        return run_powershell(tool, parsed, cwd, limits, exclusions);
    }
    let Some(program) = program(tool) else {
        return fallback(tool, parsed, cwd, limits, exclusions);
    };
    // `git grep`: el subcomando va antes de todo lo demás
    let sub: Vec<String> = match tool {
        Tool::GitGrep => vec!["grep".into()],
        _ => vec![],
    };
    match tool.family() {
        Family::Search => {
            let shape = search_shape(tool, parsed);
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
                // `-z` de git grep separa con `\0` el nombre y el número de línea
                (Tool::GitGrep, Shape::Lines) => {
                    ["-n", "-z", "--no-color"].map(String::from).to_vec()
                }
                (Tool::GitGrep, Shape::Counts) => vec!["-z".into()],
                (Tool::Findstr, Shape::Lines) => vec!["/N".into()],
                (Tool::Rg, _) => vec!["--color".into(), "never".into()],
                _ => vec![],
            };
            real.extend(argv.iter().cloned());
            let real = [sub, real].concat();
            let ran = exec::run(&program, &real, cwd, limits.max_lines, limits.timeout)?;
            let found = match shape {
                Shape::Lines if tool == Tool::Findstr => {
                    Found::Lines(parse_findstr(&ran.lines, parsed, cwd))
                }
                Shape::Lines => Found::Lines(parse_null_lines(&ran.lines, cwd)),
                Shape::Files => Found::Files(parse_files(&ran.lines, cwd)),
                Shape::Counts => Found::Counts(parse_counts(&ran.lines, cwd)),
                Shape::Raw => raw_content(&ran),
            };
            Ok(finish(found, ran, tool, search_failed))
        }
        Family::Files => {
            let real = [listing_flags(tool), argv.to_vec()].concat();
            let ran = exec::run(&program, &real, cwd, limits.max_lines, limits.timeout)?;
            let found = Found::Files(listing(tool, &ran.lines, cwd));
            Ok(finish(found, ran, tool, |code, _| {
                code.is_some_and(|c| c != 0)
            }))
        }
        Family::Read => {
            let ran = exec::run(&program, argv, cwd, limits.max_lines, limits.timeout)?;
            let mut notes = vec![];
            let slices = builtin::read_slices(tool, parsed, &mut notes);
            let mut found = raw_content(&ran);
            if let (Found::Content(c), [only]) = (&mut found, slices.as_slice()) {
                c.path = Some(only.path.clone());
                let total = crate::content::read_text(&cwd.join(&only.path))
                    .map(|t| t.text.lines().count())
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

/// El programa de la herramienta. `locate` descarta System32: el `tree.com` de Windows tiene
/// otro formato y no se usa; `findstr` solo existe ahí.
fn program(tool: Tool) -> Option<std::path::PathBuf> {
    match tool {
        Tool::Fd => exec::locate("fd").or_else(|| exec::locate("fdfind")),
        Tool::GitGrep => exec::locate("git"),
        Tool::Findstr => exec::locate_any("findstr"),
        _ => exec::locate(tool.name()),
    }
}

/// Flags que dejan una ruta por línea: `fd` sin color; `tree` con la ruta entera, sin sangría,
/// sin color ni el resumen final.
fn listing_flags(tool: Tool) -> Vec<String> {
    let flags: &[&str] = match tool {
        Tool::Fd => &["--color", "never"],
        Tool::Tree => &["-f", "-i", "-n", "--noreport"],
        _ => &[],
    };
    flags.iter().map(|f| f.to_string()).collect()
}

/// `findstr /N`: `archivo:línea:texto`, o `línea:texto` cuando busca en un solo archivo sin
/// comodines ni `/S`. Una ruta absoluta de Windows lleva `:` en la segunda posición.
fn parse_findstr(lines: &[String], parsed: &[Arg], cwd: &Path) -> Vec<Hit> {
    // con `/C:texto` el patrón no es posicional: todos los posicionales son archivos
    let skip = usize::from(matches!(
        builtin::written(Tool::Findstr, parsed),
        builtin::Written::Positional(_)
    ));
    let files: Vec<&str> = args::positionals(parsed).into_iter().skip(skip).collect();
    let single = match files.as_slice() {
        [only] if !only.contains(['*', '?']) && !args::has(parsed, &["/s"]) => Some(*only),
        _ => None,
    };
    lines
        .iter()
        .filter_map(|l| {
            let (path, rest) = match single {
                Some(only) => (only, l.as_str()),
                None => {
                    let skip = if l.as_bytes().get(1) == Some(&b':') {
                        2
                    } else {
                        0
                    };
                    let at = l[skip..].find(':')? + skip;
                    (&l[..at], &l[at + 1..])
                }
            };
            let (n, text) = rest.split_once(':')?;
            Some(Hit {
                path: tidy_path(path, cwd),
                line: n.parse().ok()?,
                text: text.to_owned(),
                context: false,
            })
        })
        .collect()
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

fn fallback(
    tool: Tool,
    parsed: &[Arg],
    cwd: &Path,
    limits: &Run,
    exclusions: &Exclusions,
) -> Result<Output> {
    // sin respaldo interno: el motor no imita su formato ni sus reglas (git, Windows)
    if matches!(tool, Tool::Fd | Tool::Tree | Tool::GitGrep | Tool::Findstr) {
        anyhow::bail!("{} is not installed", tool.name());
    }
    match tool.family() {
        Family::Search => builtin::search(tool, parsed, cwd, limits, exclusions),
        Family::Files => builtin::files(tool, parsed, cwd, limits, exclusions),
        Family::Read => builtin::read(tool, parsed, cwd),
        Family::Web | Family::Fetch => unreachable!("web no pasa por aquí"),
    }
}

fn run_powershell(
    tool: Tool,
    parsed: &[Arg],
    cwd: &Path,
    limits: &Run,
    exclusions: &Exclusions,
) -> Result<Output> {
    let shell = exec::powershell();
    let command = ps_command(tool, parsed);
    let (Some(shell), Some(command), false) = (shell, command, ps_is_simple(tool, parsed)) else {
        return fallback(tool, parsed, cwd, limits, exclusions);
    };
    let ran = exec::run(
        &shell,
        &exec::ps_args(command),
        cwd,
        limits.max_lines,
        limits.timeout,
    )?;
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
        if let [only] = builtin::read_slices(tool, parsed, &mut notes).as_slice() {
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
    fn findstr_lines_with_and_without_file_name() {
        let cwd = Path::new(".");
        let many = Tool::Findstr.scan(&s(&["/S", "/N", "decode", "*.rs"]));
        let hits = parse_findstr(
            &s(&["src\\a.rs:12:fn decode()", "C:\\x\\b.rs:3:decode(1)"]),
            &many,
            cwd,
        );
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[0].line, hits[0].text.as_str()), (12, "fn decode()"));
        assert!(hits[1].path.ends_with("b.rs"), "{}", hits[1].path);
        assert_eq!(hits[1].line, 3);
        // un solo archivo: findstr no escribe el nombre
        let one = Tool::Findstr.scan(&s(&["/N", "/C:fn decode", "a.rs"]));
        let hits = parse_findstr(&s(&["7:pub fn decode() {"]), &one, cwd);
        assert_eq!(hits[0].path, "a.rs");
        assert_eq!(
            (hits[0].line, hits[0].text.as_str()),
            (7, "pub fn decode() {")
        );
        assert_eq!(
            search_shape(Tool::Findstr, &Tool::Findstr.scan(&s(&["/M", "x", "*"]))),
            Shape::Files
        );
    }

    #[test]
    fn git_grep_runs_as_a_search() {
        if exec::locate("git").is_none() {
            return;
        }
        let cwd = Path::new(env!("CARGO_MANIFEST_DIR"));
        let argv = s(&["-n", "fn join_subcommand", "--", "src/run/tool.rs"]);
        let out = run(
            Tool::GitGrep,
            &argv,
            cwd,
            &Run::default(),
            &Exclusions::defaults(),
        )
        .unwrap();
        let Found::Lines(hits) = &out.found else {
            panic!("{:?}", out.found);
        };
        assert!(
            hits.iter()
                .any(|h| h.path.ends_with("tool.rs") && h.text.contains("join_subcommand"))
        );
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
