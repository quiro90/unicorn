//! Historia de Git: qué archivos cambiaron juntos. Es la base de la memoria desde el primer
//! día, también para agentes sin historial legible.
use std::path::Path;
use std::process::Command;

use anyhow::{Result, bail};

/// La primera vez se leen como mucho estos commits (los más nuevos).
pub const FIRST_RUN_COMMITS: usize = 5_000;
/// Un commit con más archivos es formato, renombres o una importación: no relaciona nada.
pub const MAX_FILES: usize = 50;

/// Commits nuevos de `root` desde `since` (o los últimos `FIRST_RUN_COMMITS`), del más nuevo
/// al más viejo, con sus archivos que todavía existen. Devuelve también el commit más nuevo.
/// `until` (segundos) corta en una fecha: solo lo usa la medición. `None` si no hay `git` o no
/// es un repositorio.
pub fn commits(
    root: &Path,
    since: Option<&str>,
    until: Option<u64>,
) -> Result<Option<(Vec<Vec<String>>, String)>> {
    let Some(head) = run(root, &["rev-parse", "HEAD"])? else {
        return Ok(None);
    };
    let head = head.trim().to_owned();
    if since == Some(head.as_str()) {
        return Ok(Some((vec![], head)));
    }
    let limit = format!("-n{FIRST_RUN_COMMITS}");
    let mut args = vec![
        "log",
        "--name-only",
        "--no-merges",
        "--no-renames",
        "--format=%x00%H",
        &limit,
    ];
    // si el último commit visto ya no existe (rebase, otra rama), se vuelve a leer desde HEAD
    let range = since
        .filter(|c| run(root, &["cat-file", "-e", c]).ok().flatten().is_some())
        .map(|c| format!("{c}..HEAD"));
    if let Some(range) = &range {
        args.push(range);
    }
    let until = until.map(|secs| format!("--until={secs} +0000"));
    if let Some(until) = &until {
        args.push(until);
    }
    let Some(log) = run(root, &args)? else {
        return Ok(None);
    };
    Ok(Some((parse(root, &log), head)))
}

/// Archivos de cada commit de la salida de `git log --format=%x00%H --name-only`.
fn parse(root: &Path, log: &str) -> Vec<Vec<String>> {
    log.split('\0')
        .filter_map(|record| {
            let files: Vec<String> = record
                .lines()
                .skip(1) // el hash
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect();
            (files.len() <= MAX_FILES).then_some(files)
        })
        .map(|files| {
            files
                .into_iter()
                .filter(|f| root.join(f).is_file())
                .collect::<Vec<_>>()
        })
        .filter(|files| files.len() >= 2)
        .collect()
}

/// Corre `git -C root args`; `None` si git no está o falla.
fn run(root: &Path, args: &[&str]) -> Result<Option<String>> {
    let mut command = Command::new("git");
    command.arg("-C").arg(root).args(args);
    command.stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // la exploración corre sin consola: git no debe abrir una ventana
        command.creation_flags(0x0800_0000);
    }
    let output = match command.output() {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => bail!("git: {e}"),
    };
    if !output.status.success() {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    #[test]
    fn parse_keeps_existing_files_and_skips_big_commits() {
        let tmp = TempPath::new("mem-git-parse");
        std::fs::create_dir_all(tmp.join("src")).unwrap();
        for f in ["src/a.rs", "src/b.rs"] {
            std::fs::write(tmp.join(f), "x").unwrap();
        }
        let big: String = (0..=MAX_FILES).map(|i| format!("f{i}\n")).collect();
        let log = format!("\0abc\n\nsrc/a.rs\nsrc/b.rs\ngone.rs\n\0def\n\n{big}");
        let commits = parse(&tmp, &log);
        assert_eq!(
            commits,
            vec![vec!["src/a.rs".to_owned(), "src/b.rs".to_owned()]]
        );
    }

    #[test]
    fn a_real_repo_gives_its_commits_and_then_nothing_new() {
        let tmp = TempPath::new("mem-git-repo");
        std::fs::create_dir_all(&*tmp).unwrap();
        let git = |args: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(&*tmp)
                .args(args)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        };
        if !git(&["init", "-q"]) {
            return; // sin git en el sistema no hay nada que probar
        }
        for f in ["a.rs", "b.rs"] {
            std::fs::write(tmp.join(f), f).unwrap();
        }
        git(&["add", "."]);
        git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "uno",
        ]);
        let (found, head) = commits(&tmp, None, None).unwrap().unwrap();
        assert_eq!(found, vec![vec!["a.rs".to_owned(), "b.rs".to_owned()]]);
        let (again, _) = commits(&tmp, Some(&head), None).unwrap().unwrap();
        assert!(again.is_empty());
    }
}
