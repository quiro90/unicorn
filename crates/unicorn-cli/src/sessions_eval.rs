//! `unicorn admin sessions-eval`: mide la memoria de sesiones sobre historiales reales con un
//! modelo (paso 00 y 07): el mismo camino que la corrida, con la base en una carpeta aparte.
//! No toca ninguna base real.
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use unicorn_core::memory::sessions::eval::{self, Options};
use unicorn_core::memory::sessions::llm::Chat;
use unicorn_core::memory::sessions::server::{Launch, Server};
use unicorn_core::neural::{self, Model};

/// Tokens de salida y tiempo por bloque, como en la corrida.
const MAX_TOKENS: usize = 1_536;
const TIMEOUT_SECS: u64 = 900;

#[derive(clap::Args)]
pub struct SessionsEvalArgs {
    /// `llama-server` que se lanza para la medición (con `--model`).
    #[arg(long, requires = "model")]
    server: Option<PathBuf>,
    /// Modelo GGUF para `--server`.
    #[arg(long)]
    model: Option<PathBuf>,
    /// Servidor compatible con OpenAI ya corriendo (en lugar de `--server`).
    #[arg(long, conflicts_with = "server")]
    url: Option<String>,
    /// Manda las respuestas de la IA completas (por defecto, las largas se acortan con `distill`).
    #[arg(long)]
    no_distill: bool,
    /// Sesiones por id o una parte (Codex nombra `rollout-<fecha>-<id>`), separadas por coma.
    #[arg(long, value_delimiter = ',')]
    sessions: Vec<String>,
    /// Sin `--sessions`: solo las de este proyecto.
    #[arg(long)]
    project: Option<PathBuf>,
    /// Sin `--sessions`: cuántas de las más recientes.
    #[arg(long, default_value_t = 10)]
    last: usize,
    /// Tokens de contexto de `llama-server`.
    #[arg(long, default_value_t = 16_384)]
    ctx: usize,
    /// Argumentos extra para `llama-server` (uno por flag: `--server-arg=-ngl --server-arg=99`).
    #[arg(long = "server-arg", allow_hyphen_values = true)]
    server_arg: Vec<String>,
    /// Nombre de la medición (carpeta de salida).
    #[arg(long)]
    label: Option<String>,
    /// Carpeta de salida (por defecto `<temporal de Unicorn>/sessions-eval/<nombre>`).
    #[arg(long)]
    out: Option<PathBuf>,
}

pub fn run(a: SessionsEvalArgs) -> Result<String> {
    let label = a.label.clone().unwrap_or_else(|| default_label(&a));
    let out = a.out.clone().unwrap_or_else(|| {
        unicorn_core::index::temp_state_dir()
            .join("sessions-eval")
            .join(&label)
    });
    std::fs::create_dir_all(&out)?;
    let server = match (&a.server, &a.model, &a.url) {
        (Some(binary), Some(model), None) => {
            eprintln!("starting llama-server with {}", model.display());
            Some(Server::start(&Launch {
                binary: binary.clone(),
                model: model.clone(),
                context: a.ctx,
                threads: None,
                extra: a.server_arg.clone(),
                log: out.join("llama-server.log"),
            })?)
        }
        (None, _, Some(_)) => None,
        _ => bail!("give --server and --model, or --url"),
    };
    let base = server
        .as_ref()
        .map(|s| s.base.clone())
        .or(a.url.clone())
        .context("no server")?;
    let chat = Chat::new(
        &base,
        "local",
        MAX_TOKENS,
        std::time::Duration::from_secs(TIMEOUT_SECS),
    );
    let opts = Options {
        home: unicorn_core::index::os_home().context("no home folder")?,
        sessions: a.sessions.clone(),
        project: a.project.clone(),
        last: a.last,
        distill: !a.no_distill,
        out: out.clone(),
    };
    let embed = |q: &str, texts: &[String]| neural::embed(Model::Text, q, texts);
    let summary = eval::evaluate(&opts, &chat, &embed, |line| eprintln!("{line}"))?;
    let peak = server.as_ref().and_then(Server::peak_ram_mib);
    drop(server);
    let report = eval::report(&label, &summary, peak);
    std::fs::write(out.join("report.md"), &report)?;
    Ok(format!("{report}\nout: {}\n", out.display()))
}

/// `gemma-4-e4b-it-q5_k_m-full`, del nombre del modelo y las opciones.
fn default_label(a: &SessionsEvalArgs) -> String {
    let mut label = a
        .model
        .as_ref()
        .and_then(|m| m.file_stem())
        .map_or_else(|| "server".into(), |s| s.to_string_lossy().to_lowercase());
    if a.no_distill {
        label.push_str("-full");
    }
    label
}
