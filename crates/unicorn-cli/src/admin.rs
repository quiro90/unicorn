//! `unicorn admin index|status|eval`: mantenimiento. No está en la skill.
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use clap::{Subcommand, ValueEnum};
use unicorn_core::eval::{
    EvalFile, QueryReport, hits_for, metrics as eval_metrics, render_report_compact,
    render_report_json, resolve_relevant, summarize,
};
use unicorn_core::index::{self, DIR_NAME};
use unicorn_core::neural::{self, NeuralOptions};
use unicorn_core::tokens::tokens_for;
use unicorn_core::{Mode, Query, QueryExpansion, build_context};

#[derive(clap::Args)]
pub struct AdminArgs {
    /// Directorio del índice en lugar de `.unicorn/` del proyecto (pruebas y benchmarks).
    #[arg(
        long,
        global = true,
        hide = true,
        env = "UNICORN_INDEX_DIR",
        value_name = "DIR"
    )]
    index_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: AdminCommand,
}

#[derive(Subcommand)]
enum AdminCommand {
    /// Crea o actualiza el índice `.unicorn/index.db` (solo reprocesa lo que cambió).
    Index(PathArgs),
    /// Estado del índice y del motor semántico.
    Status(PathArgs),
    /// Mide la recuperación (Recall, Precision, MRR, nDCG) con un archivo de consultas.
    Eval(EvalArgs),
    /// Estadísticas locales de uso, por proyecto o globales (`--all`); `--reset` las borra.
    Stats(crate::stats_view::StatsArgs),
}

#[derive(clap::Args)]
struct PathArgs {
    /// Raíz del proyecto.
    #[arg(default_value = ".")]
    path: PathBuf,
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Text,
    Symbol,
    Semantic,
    Hybrid,
}

#[derive(Clone, Copy, ValueEnum)]
enum FormatArg {
    Compact,
    Json,
}

#[derive(clap::Args)]
struct EvalArgs {
    /// Archivo JSON de consultas (ejemplo: `tests/fixtures/basic-queries.json`).
    queries: PathBuf,
    /// Corte de Recall/Precision/nDCG.
    #[arg(long, default_value_t = 10)]
    k: usize,
    /// Fuerza el modo de recuperación para todas las consultas.
    #[arg(long, value_enum)]
    mode: Option<ModeArg>,
    #[arg(long, value_enum, default_value = "compact")]
    format: FormatArg,
    /// No usar el índice aunque exista.
    #[arg(long)]
    no_index: bool,
    /// Formas flexionadas (Snowball).
    #[arg(long)]
    stem: bool,
    /// Sin sinónimos de código ni equivalencias inglés/español.
    #[arg(long)]
    no_synonyms: bool,
    /// Sin el bono de proximidad (para medirlo aparte).
    #[arg(long)]
    no_proximity: bool,
    /// Expansión con los mejores fragmentos de la primera pasada.
    #[arg(long)]
    prf: bool,
    /// Modelo de embeddings: archivo GGUF (qwen) o carpeta potion.
    #[arg(long)]
    embed_model: Option<PathBuf>,
    /// GGUF del reranker (qwen).
    #[arg(long)]
    rerank_model: Option<PathBuf>,
    /// Reevalúa los mejores candidatos con el reranker.
    #[arg(long, conflicts_with = "no_rerank")]
    rerank: bool,
    /// Sin reranker aunque esté configurado.
    #[arg(long)]
    no_rerank: bool,
}

pub fn run(a: AdminArgs) -> Result<String> {
    let dir = a.index_dir.as_deref();
    match a.command {
        AdminCommand::Index(p) => index_cmd(&p.path, dir),
        AdminCommand::Status(p) => status_cmd(&p.path, dir),
        AdminCommand::Eval(e) => eval(e, dir),
        AdminCommand::Stats(s) => crate::stats_view::run(s),
    }
}

fn index_cmd(path: &Path, index_dir: Option<&Path>) -> Result<String> {
    if neural::installation_home().is_some_and(|home| index::absolute(path) == home)
        && index_dir.is_none()
    {
        bail!("selecciona un proyecto fuera del directorio de instalación");
    }
    let report = index::update(path, index_dir)?;
    unicorn_core::stats::record_index(
        &unicorn_core::stats::project_root(path),
        report.elapsed.as_millis() as u64,
    );
    Ok(index::render_update(&report))
}

fn status_cmd(path: &Path, index_dir: Option<&Path>) -> Result<String> {
    let db = match index_dir {
        Some(dir) => Some(index::db_path(dir)),
        None => index::find_from(path),
    };
    let mut out = match db {
        Some(db) => index::render_status(&index::index_status(&db)?),
        None => format!(
            "INDEX: none (sin {DIR_NAME}/index.db desde {}; `unicorn admin index` lo crea)\n",
            path.display()
        ),
    };
    out.push_str(&neural::semantic_status());
    Ok(out)
}

fn ms_since(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn eval(a: EvalArgs, index_dir: Option<&Path>) -> Result<String> {
    if a.k == 0 {
        bail!("--k debe ser mayor que 0");
    }
    let text = std::fs::read_to_string(&a.queries)
        .with_context(|| format!("no se pudo leer {}", a.queries.display()))?;
    let file: EvalFile = serde_json::from_str(&text)
        .with_context(|| format!("JSON inválido en {}", a.queries.display()))?;
    let base = a.queries.parent().map(PathBuf::from).unwrap_or_default();
    let root = if Path::new(&file.root).is_absolute() {
        PathBuf::from(&file.root)
    } else {
        base.join(&file.root)
    };
    let options = NeuralOptions {
        semantic_only: matches!(a.mode, Some(ModeArg::Semantic)),
        hybrid: matches!(a.mode, Some(ModeArg::Hybrid)),
        embed_model: a.embed_model.clone(),
        rerank_model: a.rerank_model.clone(),
        rerank: if a.no_rerank {
            Some(false)
        } else {
            a.rerank.then_some(true)
        },
        ..Default::default()
    };
    let mut reports = Vec::new();
    for eq in &file.queries {
        let mut q = Query::new(eq.query.clone());
        q.paths = vec![root.clone()];
        q.include = eq.include.clone();
        q.exclude = eq.exclude.clone();
        q.mode = match a.mode {
            Some(ModeArg::Symbol) => Some(Mode::Symbol),
            Some(ModeArg::Text | ModeArg::Hybrid) => Some(Mode::Text),
            _ => None,
        };
        q.use_index = !a.no_index;
        q.proximity = !a.no_proximity;
        q.index_dir = index_dir.map(Path::to_path_buf);
        q.expansion = QueryExpansion {
            stem: a.stem,
            synonyms: !a.no_synonyms,
            prf: a.prf,
        };
        let relevant = resolve_relevant(&root, &eq.relevant);
        let start = Instant::now();
        let retrieved = neural::retrieve(&q, &options)?;
        let retrieve_ms = ms_since(start);
        // métricas sobre la lista completa, antes de los límites de build_context
        let metrics_start = Instant::now();
        let hits = hits_for(&retrieved.ranked, &relevant);
        let candidates = retrieved.ranked.len();
        let metrics = eval_metrics(&hits, relevant.len(), a.k);
        let ranking_ms = retrieve_ms + ms_since(metrics_start);
        let context_start = Instant::now();
        let response = build_context(&q, retrieved);
        let latency_ms = retrieve_ms + ms_since(context_start);
        reports.push(QueryReport {
            id: eq.id.clone(),
            query: eq.query.clone(),
            relevant: relevant.len(),
            metrics,
            first_hit_rank: hits.iter().position(|h| !h.is_empty()).map(|i| i + 1),
            candidates,
            tokens: tokens_for(response.chars.used),
            latency_ms,
            ranking_ms,
        });
    }
    let report = summarize(reports, a.k);
    Ok(match a.format {
        FormatArg::Compact => render_report_compact(&report),
        FormatArg::Json => render_report_json(&report) + "\n",
    })
}
