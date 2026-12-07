//! `unicorn recall "tema"`: lo que se habló en sesiones anteriores del proyecto, desde la
//! memoria de sesiones (sin LLM; solo lee la base).
use std::path::PathBuf;

use anyhow::{Context, Result};
use unicorn_core::memory::sessions::recall::{Query, recall};
use unicorn_core::neural::{Model, embed};

#[derive(clap::Args)]
pub struct RecallArgs {
    /// Qué recordar (un tema, una decisión, una pregunta).
    query: String,
    /// Proyecto donde buscar (por defecto, el de la carpeta actual).
    #[arg(long, conflicts_with = "all")]
    project: Option<PathBuf>,
    /// Buscar en todos los proyectos.
    #[arg(long)]
    all: bool,
    /// Mostrar también lo que fue reemplazado.
    #[arg(long)]
    history: bool,
}

pub fn run(a: RecallArgs) -> Result<String> {
    if !crate::memory::sessions_config().enabled {
        return Ok("session memory is off\n".into());
    }
    let dir = unicorn_core::memory::dir().context("no user folder for Unicorn")?;
    let start = match a.project {
        Some(p) => p,
        None => std::env::current_dir()?,
    };
    let root = unicorn_core::stats::project_root(&start)
        .to_string_lossy()
        .to_string();
    let now = unicorn_core::walk::unix_now();
    // el CLI no conoce la sesión del agente: un día cuenta como una sesión para el interés
    let session = format!("cli-{}", now / 86_400);
    let vector = |q: &str| {
        embed(Model::Text, "", &[q.to_string()])
            .and_then(|e| e.vectors.into_iter().next().flatten())
    };
    let config = unicorn_core::config::Config::load(&start).unwrap_or_default();
    let query = Query {
        text: &a.query,
        project: (!a.all).then_some(root.as_str()),
        history: a.history,
        session: &session,
        limits: config.recall,
        output: config.output,
    };
    Ok(recall(&dir, &query, &vector, now))
}
