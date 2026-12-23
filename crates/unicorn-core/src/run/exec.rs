//! Ejecuta la herramienta real sin shell: el programa recibe los argumentos uno por uno, así que
//! `;`, `|`, `&&` o `$( )` no hacen nada. La salida se lee con tope de líneas y de tiempo.
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::found::Cut;
use super::split::SINGLE_QUOTES;

/// Lo que devolvió el programa.
#[derive(Debug, Default)]
pub struct Ran {
    /// Líneas de la salida estándar, hasta el tope.
    pub lines: Vec<String>,
    pub stderr: String,
    /// Código de salida; `None` si se cortó.
    pub code: Option<i32>,
    /// El tope que lo cortó.
    pub cut: Option<Cut>,
}

/// Programa `name` en el `PATH` (con las extensiones de `PATHEXT` en Windows). En Windows se
/// descartan los de `System32`: su `find.exe` busca texto y `sort.exe` es otro programa.
pub fn locate(name: &str) -> Option<PathBuf> {
    search_path(name, true)
}

/// Como [`locate`], sin descartar `System32` (allí está `findstr`).
pub fn locate_any(name: &str) -> Option<PathBuf> {
    search_path(name, false)
}

fn search_path(name: &str, skip_system: bool) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into())
            .split(';')
            .map(|e| e.to_lowercase())
            .filter(|e| !e.is_empty())
            .collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&path)
        // una entrada vacía o relativa del PATH es la carpeta de trabajo: un proyecto ajeno podría
        // traer su propio `rg`
        .filter(|dir| dir.is_absolute() && !(skip_system && is_windows_system(dir)))
        .find_map(|dir| {
            exts.iter()
                .map(|e| dir.join(format!("{name}{e}")))
                .find(|p| is_program(p))
        })
}

/// Un archivo que se puede ejecutar (en Unix, con algún bit de ejecución).
fn is_program(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

fn is_windows_system(dir: &Path) -> bool {
    cfg!(windows) && {
        let d = dir.to_string_lossy().to_lowercase().replace('/', "\\");
        d.ends_with("\\system32") || d.ends_with("\\syswow64")
    }
}

/// Ejecuta `program` con `args` en `cwd`. Lee hasta `max_lines` líneas y espera hasta `timeout`;
/// si se pasa, mata el proceso y devuelve lo leído.
pub fn run(
    program: &Path,
    args: &[String],
    cwd: &Path,
    max_lines: usize,
    timeout: Duration,
) -> Result<Ran> {
    let mut command = Command::new(program);
    // las herramientas de Git para Windows (MSYS/Cygwin) expanden los comodines de sus
    // argumentos al arrancar: `find src -name l*` buscaría `lib` si existe en la carpeta
    if cfg!(windows) {
        for var in ["MSYS", "CYGWIN"] {
            let current = std::env::var(var).unwrap_or_default();
            command.env(var, format!("{current} noglob").trim_start());
        }
    }
    let mut child = command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("cannot run {}", program.display()))?;
    let stdout = child.stdout.take().context("no standard output")?;
    let mut stderr = child.stderr.take().context("no error output")?;
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut buf = vec![];
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if tx.send(buf.clone()).is_err() {
                        break;
                    }
                }
            }
        }
    });
    let err_reader = std::thread::spawn(move || {
        let mut raw = vec![];
        let _ = stderr.read_to_end(&mut raw);
        String::from_utf8_lossy(&raw).into_owned()
    });
    let deadline = Instant::now() + timeout;
    let mut ran = Ran::default();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(raw) => {
                if ran.lines.len() >= max_lines {
                    ran.cut = Some(Cut::Lines(max_lines));
                    break;
                }
                let line = String::from_utf8_lossy(&raw);
                ran.lines
                    .push(line.trim_end_matches(['\n', '\r']).to_owned());
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                ran.cut = Some(Cut::Time(timeout));
                break;
            }
        }
    }
    if ran.cut.is_some() {
        let _ = child.kill();
        let _ = child.wait();
    } else {
        ran.code = child.wait().ok().and_then(|s| s.code());
    }
    ran.stderr = err_reader.join().unwrap_or_default();
    Ok(ran)
}

/// PowerShell: `pwsh` o, si no está, `powershell`.
pub fn powershell() -> Option<PathBuf> {
    locate("pwsh").or_else(|| locate("powershell"))
}

/// Argumentos para correr `command` en PowerShell sin perfil ni preguntas.
pub fn ps_args(command: String) -> Vec<String> {
    vec![
        "-NoProfile".to_owned(),
        "-NonInteractive".to_owned(),
        "-Command".to_owned(),
        command,
    ]
}

/// Comillas simples de PowerShell: el valor llega literal (sin variables ni subexpresiones). Las
/// tipográficas también cierran la cadena, así que todas van duplicadas.
pub fn ps_quote(value: &str) -> String {
    let mut out = String::from("'");
    for c in value.chars() {
        if SINGLE_QUOTES.contains(&c) {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

/// Un nombre de parámetro de PowerShell válido (`-Path`, `-Recurse`, `-Context:2`).
pub fn is_ps_parameter(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next() == Some('-')
        && chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && name[1..].chars().all(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powershell_values_stay_literal() {
        assert_eq!(ps_quote("a'b; $(rm x)"), "'a''b; $(rm x)'");
        assert_eq!(ps_quote("x’; rm y; ‘"), "'x’’; rm y; ‘‘'");
        assert!(is_ps_parameter("-Recurse"));
        assert!(!is_ps_parameter("-Path;rm"));
        assert!(!is_ps_parameter("-"));
    }
}
