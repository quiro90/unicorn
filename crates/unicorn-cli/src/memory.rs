//! `unicorn memory …` (oculto): la memoria de archivos (relación de archivos) para el Manager.
//! Responde en JSON; el Manager nunca abre la base, así el formato es solo de `unicorn-core`.
use std::path::Path;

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
    /// Borra uno o varios proyectos, un archivo con sus relaciones, una relación, o todo (`--all`).
    Forget {
        #[arg(long, required_unless_present = "all")]
        project: Vec<String>,
        #[arg(long, conflicts_with = "pair")]
        file: Option<String>,
        #[arg(long, num_args = 2, value_names = ["A", "B"])]
        pair: Option<Vec<String>>,
        #[arg(long, conflicts_with_all = ["project", "file", "pair"])]
        all: bool,
    },
    /// Excluye proyectos (borra lo aprendido y no aprende más) o los vuelve a incluir.
    Exclude {
        #[arg(long, required = true)]
        project: Vec<String>,
        #[arg(long)]
        undo: bool,
    },
}

pub fn run(args: MemoryArgs) -> Result<String> {
    let dir = memory::dir().context("no user folder for Unicorn")?;
    let out = match args.command {
        MemoryCommand::Explore => {
            let summary = explore::explore(
                &dir,
                &unicorn_core::index::os_home().context("no home folder")?,
                budget_mb(),
            )?;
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
                memory::forget_all(&dir);
                json!({"forgotten": true})
            } else {
                let Some(mut s) = open(&dir)? else {
                    return Ok(json!({"forgotten": false}).to_string());
                };
                let done = s.write(|c| match (&file, &pair, &project[..]) {
                    (None, None, projects) => {
                        any_forgotten(projects, |p| store::forget_project(c, p))
                    }
                    (Some(f), _, [project]) => store::forget_file(c, project, f),
                    (_, Some(p), [project]) => store::forget_pair(c, project, &p[0], &p[1]),
                    _ => bail!("--file and --pair take a single --project"),
                })?;
                json!({"forgotten": done})
            }
        }
        MemoryCommand::Exclude { project, undo } => {
            not_while_exploring(&dir)?;
            let mut s = store::Store::open(&memory::db_path(&dir))?;
            s.write(|c| {
                project
                    .iter()
                    .try_for_each(|p| store::set_excluded(c, p, !undo))
            })?;
            json!({"excluded": !undo})
        }
    };
    Ok(format!("{out}\n"))
}

/// Borra cada proyecto y dice si había algo que borrar en alguno. Va dentro de una sola
/// escritura: si uno falla, no se borra ninguno.
fn any_forgotten(projects: &[String], forget: impl Fn(&str) -> Result<bool>) -> Result<bool> {
    projects
        .iter()
        .try_fold(false, |any, project| Ok(forget(project)? || any))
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
