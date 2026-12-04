//! `unicorn memory …` (oculto): la memoria de archivos para el Manager. Responde en JSON; el
//! Manager nunca abre la base, así el formato es solo de `unicorn-core`.
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Subcommand;
use serde_json::json;
use unicorn_core::memory::{self, explore, store};

#[derive(clap::Args)]
pub struct MemoryArgs {
    #[command(subcommand)]
    command: MemoryCommand,
}

#[derive(Subcommand)]
enum MemoryCommand {
    /// Lee historiales y Git, aprende relaciones y limpia lo que ya no existe (lenta).
    Explore,
    /// Proyectos, tamaño, tope y exploración en curso.
    Status,
    /// Archivos de un proyecto con sus relaciones, filtrados y por páginas.
    List {
        #[arg(long)]
        project: String,
        #[arg(long, default_value = "")]
        filter: String,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
    /// Borra un proyecto, un archivo con sus relaciones, una relación, o todo (`--all`).
    Forget {
        #[arg(long, required_unless_present = "all")]
        project: Option<String>,
        #[arg(long, conflicts_with = "pair")]
        file: Option<String>,
        #[arg(long, num_args = 2, value_names = ["A", "B"])]
        pair: Option<Vec<String>>,
        #[arg(long, conflicts_with_all = ["project", "file", "pair"])]
        all: bool,
    },
    /// Excluye un proyecto (borra lo aprendido y no aprende más) o lo vuelve a incluir.
    Exclude {
        #[arg(long)]
        project: String,
        #[arg(long)]
        undo: bool,
    },
}

pub fn run(args: MemoryArgs) -> Result<String> {
    let dir = memory::dir().context("no user folder for Unicorn")?;
    let out = match args.command {
        MemoryCommand::Explore => {
            let summary = explore::explore(&dir, &home()?, budget_mb())?;
            serde_json::to_value(summary)?
        }
        MemoryCommand::Status => status(&dir)?,
        MemoryCommand::List {
            project,
            filter,
            offset,
            limit,
        } => match open(&dir)? {
            Some(s) => {
                serde_json::to_value(store::list(s.conn(), &project, &filter, offset, limit)?)?
            }
            None => json!({"total": 0, "files": []}),
        },
        MemoryCommand::Forget {
            project,
            file,
            pair,
            all,
        } => {
            not_while_exploring(&dir)?;
            if all {
                forget_all(&dir);
                json!({"forgotten": true})
            } else {
                let project = project.unwrap_or_default();
                let Some(mut s) = open(&dir)? else {
                    return Ok(json!({"forgotten": false}).to_string());
                };
                let done = s.write(|c| match (&file, &pair) {
                    (Some(f), _) => store::forget_file(c, &project, f),
                    (_, Some(p)) => store::forget_pair(c, &project, &p[0], &p[1]),
                    _ => store::forget_project(c, &project),
                })?;
                json!({"forgotten": done})
            }
        }
        MemoryCommand::Exclude { project, undo } => {
            not_while_exploring(&dir)?;
            let mut s = store::Store::open(&memory::db_path(&dir))?;
            s.write(|c| store::set_excluded(c, &project, !undo))?;
            json!({"excluded": !undo})
        }
    };
    Ok(format!("{out}\n"))
}

fn status(dir: &Path) -> Result<serde_json::Value> {
    let (projects, size) = match open(dir)? {
        Some(s) => (store::projects(s.conn())?, store::size_bytes(s.conn())?),
        None => (vec![], 0),
    };
    Ok(json!({
        "projects": projects,
        "size_bytes": size,
        "budget_mb": budget_mb(),
        "running": explore::running(dir),
        "progress": explore::progress(dir),
    }))
}

/// La base si existe (sin crearla).
fn open(dir: &Path) -> Result<Option<store::Store>> {
    let path = memory::db_path(dir);
    if !path.is_file() {
        return Ok(None);
    }
    Ok(Some(store::Store::open(&path)?))
}

/// Vaciar: la base y los eventos pendientes. La memoria sigue activa y vuelve a aprender.
fn forget_all(dir: &Path) {
    store::remove_db(&memory::db_path(dir));
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.filter_map(std::result::Result::ok) {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("events") && name.ends_with(".jsonl") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

fn not_while_exploring(dir: &Path) -> Result<()> {
    if let Some(pid) = explore::running(dir) {
        bail!("an exploration is running (pid {pid}); cancel it first");
    }
    Ok(())
}

/// Tope de la configuración del usuario.
fn budget_mb() -> u64 {
    unicorn_core::index::user_dir()
        .and_then(|d| unicorn_core::config::Config::load(&d).ok())
        .unwrap_or_default()
        .memory
        .relations_mb
}

/// Carpeta personal, donde están los historiales de los agentes.
fn home() -> Result<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .context("no home folder")
}
