//! `unicorn admin index|status|eval|page|similar|stats|memory-eval|sessions-eval`: mantenimiento. No está en
//! la skill.
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use clap::{Subcommand, ValueEnum};
use unicorn_core::eval::{
    EvalFile, EvalQuery, QueryReport, hits_for, metrics as eval_metrics, render_report_compact,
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
    /// Resume una página HTML guardada como `web URL "pregunta"`, sin red (mediciones).
    Page(PageArgs),
    /// Similitud de una consulta con los candidatos léxicos de una ruta o con los bloques de una
    /// página guardada (calibración de umbrales).
    Similar(SimilarArgs),
    /// Estadísticas locales de uso, por proyecto o globales (`--all`); `--reset` las borra.
    Stats(crate::stats_view::StatsArgs),
    /// Mide la memoria de archivos con los historiales locales: aprende de lo anterior a hace
    /// `--days` días y prueba con lo posterior. Solo números.
    #[command(name = "memory-eval")]
    MemoryEval {
        #[arg(long, default_value_t = 7)]
        days: u64,
    },
    /// Prototipo de la memoria de sesiones (paso 00): corre una variante de modelo sobre
    /// historiales reales y escribe el reporte en una carpeta aparte, sin tocar ninguna base.
    #[command(name = "sessions-eval")]
    SessionsEval(Box<crate::sessions_eval::SessionsEvalArgs>),
}

#[derive(clap::Args)]
struct PathArgs {
    /// Raíz del proyecto.
    #[arg(default_value = ".")]
    path: PathBuf,
}

/// URL de una página guardada en disco: solo arma los enlaces y la cabecera.
const SAVED_PAGE_URL: &str = "https://example.com/";

#[derive(clap::Args)]
struct PageArgs {
    /// Archivo HTML.
    file: PathBuf,
    /// Pregunta (vacía: resumen por secciones).
    #[arg(default_value = "")]
    question: String,
    /// URL de la página (para los enlaces y la cabecera).
    #[arg(long, default_value = SAVED_PAGE_URL)]
    url: String,
}

#[derive(clap::Args)]
struct SimilarArgs {
    /// Consulta (como `--words`).
    query: String,
    /// Raíz donde buscar los candidatos léxicos.
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Página HTML guardada: se miden sus bloques en lugar de los candidatos.
    #[arg(long)]
    page: Option<PathBuf>,
    /// Candidatos léxicos que se miden.
    #[arg(long, default_value_t = 90)]
    candidates: usize,
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Text,
    Symbol,
    Semantic,
    Hybrid,
}

impl ModeArg {
    /// Qué motores corren: `text` es la línea de base léxica; `hybrid`, texto con Blink.
    fn options(mode: Option<ModeArg>) -> NeuralOptions {
        NeuralOptions {
            semantic_only: matches!(mode, Some(ModeArg::Semantic)),
            lexical_only: matches!(mode, Some(ModeArg::Text)),
            ..Default::default()
        }
    }

    /// Modo de la consulta; sin modo, el que elija la recuperación.
    fn query_mode(mode: Option<ModeArg>) -> Option<Mode> {
        match mode {
            Some(ModeArg::Symbol) => Some(Mode::Symbol),
            Some(ModeArg::Text | ModeArg::Hybrid) => Some(Mode::Text),
            _ => None,
        }
    }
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
}

pub fn run(a: AdminArgs) -> Result<String> {
    let dir = a.index_dir.as_deref();
    match a.command {
        AdminCommand::Index(p) => index_cmd(&p.path, dir),
        AdminCommand::Status(p) => status_cmd(&p.path, dir),
        AdminCommand::Eval(e) => eval(e, dir),
        AdminCommand::Page(p) => page_cmd(&p),
        AdminCommand::Similar(a) => similar_cmd(&a),
        AdminCommand::Stats(s) => crate::stats_view::run(s),
        AdminCommand::MemoryEval { days } => memory_eval(days),
        AdminCommand::SessionsEval(a) => crate::sessions_eval::run(*a),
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
    out.push_str(&neural::engine_status());
    Ok(out)
}

fn page_cmd(p: &PageArgs) -> Result<String> {
    let html = std::fs::read_to_string(&p.file)
        .with_context(|| format!("no se pudo leer {}", p.file.display()))?;
    let cwd = std::env::current_dir()?;
    let config = unicorn_core::config::Config::load(&cwd)?;
    Ok(unicorn_core::run::web::saved_page(
        &p.url,
        html,
        &p.question,
        &config,
    ))
}

/// Una línea `similitud<TAB>modelo<TAB>etiqueta` por texto, de mayor a menor. Los candidatos
/// de una ruta van cada uno con el modelo de su tipo; los bloques de una página, con el de texto.
/// Similitud medida, modelo y etiqueta de lo medido.
type SimilarRow = (Option<f32>, neural::Model, String);

fn similar_cmd(a: &SimilarArgs) -> Result<String> {
    let rows = match &a.page {
        Some(file) => page_similarities(file, &a.query)?,
        None => path_similarities(a)?,
    };
    let mut rows: Vec<(f32, neural::Model, String)> = rows
        .into_iter()
        .filter_map(|(s, m, l)| s.map(|s| (s, m, l)))
        .collect();
    if rows.is_empty() {
        bail!("sin similitudes (faltan los modelos o no hay candidatos)");
    }
    rows.sort_by(|x, y| y.0.total_cmp(&x.0));
    Ok(rows
        .iter()
        .map(|(s, m, l)| format!("{s:.3}\t{}\t{l}\n", m.name()))
        .collect())
}

/// Bloques de una página HTML guardada contra la consulta (modelo de texto).
fn page_similarities(file: &Path, query: &str) -> Result<Vec<SimilarRow>> {
    let html = std::fs::read_to_string(file)
        .with_context(|| format!("no se pudo leer {}", file.display()))?;
    let blocks = unicorn_core::run::web::saved_page_blocks(SAVED_PAGE_URL, html);
    let Some(sims) = neural::similarities(neural::Model::Text, query, &blocks) else {
        bail!("sin modelo de texto (falta o venció el tope)");
    };
    Ok(blocks
        .iter()
        .zip(sims)
        .enumerate()
        .map(|(i, (t, s))| {
            let head: String = t.chars().take(60).collect();
            let label = format!("block {i}: {}", head.replace('\n', " "));
            (s, neural::Model::Text, label)
        })
        .collect())
}

/// Los primeros candidatos léxicos de `a.path` contra la consulta, cada uno con su modelo.
fn path_similarities(a: &SimilarArgs) -> Result<Vec<SimilarRow>> {
    let mut q = Query::new(a.query.clone());
    q.mode = Some(Mode::Text);
    q.paths = vec![a.path.clone()];
    q.limits.min_score = None;
    let options = NeuralOptions {
        lexical_only: true,
        ..Default::default()
    };
    let ranked = neural::retrieve(&q, &options)?.ranked;
    let candidates: Vec<_> = ranked
        .into_iter()
        .take(a.candidates)
        .map(|r| r.candidate)
        .collect();
    Ok(neural::candidate_similarities(&a.query, &candidates)
        .into_iter()
        .zip(&candidates)
        .map(|((m, s), c)| {
            let label = format!("{}:{}-{}", c.origin.path(), c.start_line(), c.end_line());
            (s, m, label)
        })
        .collect())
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
    let options = ModeArg::options(a.mode);
    let mut reports = Vec::new();
    for eq in &file.queries {
        let q = eval_query(eq, &root, &a, index_dir);
        let relevant = resolve_relevant(&root, &eq.relevant);
        reports.push(measure(eq, &q, &relevant, &options, a.k)?);
    }
    let report = summarize(reports, a.k);
    Ok(match a.format {
        FormatArg::Compact => render_report_compact(&report),
        FormatArg::Json => render_report_json(&report) + "\n",
    })
}

/// La consulta de una entrada del archivo de evaluación, con las opciones de la línea de comandos.
fn eval_query(eq: &EvalQuery, root: &Path, a: &EvalArgs, index_dir: Option<&Path>) -> Query {
    let mut q = Query::new(eq.query.clone());
    q.paths = vec![root.to_path_buf()];
    q.include = eq.include.clone();
    q.exclude = eq.exclude.clone();
    q.mode = ModeArg::query_mode(a.mode);
    q.use_index = !a.no_index;
    q.proximity = !a.no_proximity;
    q.index_dir = index_dir.map(Path::to_path_buf);
    q.expansion = QueryExpansion {
        stem: a.stem,
        synonyms: !a.no_synonyms,
        prf: a.prf,
    };
    q
}

/// Corre una consulta y mide calidad y tiempos. Las métricas van sobre la lista completa,
/// antes de los límites de `build_context`.
fn measure(
    eq: &EvalQuery,
    q: &Query,
    relevant: &[(String, Option<[u32; 2]>)],
    options: &NeuralOptions,
    k: usize,
) -> Result<QueryReport> {
    let start = Instant::now();
    let retrieved = neural::retrieve(q, options)?;
    let retrieve_ms = ms_since(start);
    let metrics_start = Instant::now();
    let hits = hits_for(&retrieved.ranked, relevant);
    let candidates = retrieved.ranked.len();
    let metrics = eval_metrics(&hits, relevant.len(), k);
    let ranking_ms = retrieve_ms + ms_since(metrics_start);
    let context_start = Instant::now();
    let response = build_context(q, retrieved);
    let latency_ms = retrieve_ms + ms_since(context_start);
    Ok(QueryReport {
        id: eq.id.clone(),
        query: eq.query.clone(),
        relevant: relevant.len(),
        metrics,
        first_hit_rank: hits.iter().position(|h| !h.is_empty()).map(|i| i + 1),
        candidates,
        tokens: tokens_for(response.chars.used),
        latency_ms,
        ranking_ms,
    })
}

/// `admin memory-eval`: una línea por variante.
fn memory_eval(days: u64) -> Result<String> {
    let home = index::os_home().context("no home folder")?;
    let cutoff = unicorn_core::walk::unix_now().saturating_sub(days * 24 * 60 * 60);
    let work = index::temp_state_dir().join("memory-eval");
    let reports = unicorn_core::memory::eval::evaluate(&home, cutoff, &work)?;
    Ok(unicorn_core::memory::eval::render(&reports, days))
}
