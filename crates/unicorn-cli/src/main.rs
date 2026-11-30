mod catalog;
mod mcp;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use unicorn_core::eval::{
    EvalFile, QueryReport, hits_for, metrics as eval_metrics, render_report_compact,
    render_report_json, resolve_relevant, summarize,
};
use unicorn_core::index::{self, DIR_NAME};
use unicorn_core::memory::Memory;
use unicorn_core::neural::{self, NeuralOptions};
use unicorn_core::sources::{self, LocalSource, Read, Target};
use unicorn_core::{
    DEFAULT_MAX_TOKENS, Detail, Limits, Mode, Query, QueryExpansion, Response, build_context,
    build_map, render_compact, render_json, render_map_compact, render_map_json,
};

/// Unicorn: contexto compacto y verificable del proyecto para agentes de IA.
#[derive(Parser)]
#[command(name = "unicorn", version)]
struct Cli {
    /// Directorio del índice en lugar de `.unicorn/` del proyecto (para pruebas y benchmarks).
    #[arg(
        long,
        global = true,
        hide = true,
        env = "UNICORN_INDEX_DIR",
        value_name = "DIR"
    )]
    index_dir: Option<PathBuf>,
    #[command(flatten)]
    models: ModelArgs,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Busca en el proyecto y devuelve fragmentos dentro de un presupuesto.
    Search(SearchArgs),
    /// Crea o actualiza el índice `.unicorn/index.db` (solo reprocesa lo que cambió).
    Index(IndexArgs),
    /// Estado del índice: archivos, fragmentos, obsoletos, tamaño y lenguajes.
    Status(StatusArgs),
    /// Lee una página web, un archivo o un recurso MCP y devuelve solo lo relevante.
    Read(ReadArgs),
    /// Fuentes externas que se pueden nombrar en `search`, con las desactivadas y su motivo.
    Sources(catalog::SourcesArgs),
    /// Árbol compacto del proyecto (directorios, conteos, lenguajes).
    Map(MapArgs),
    /// Mide la recuperación (Recall, Precision, MRR, nDCG) con un archivo de consultas.
    Eval(EvalArgs),
    /// Servidor MCP por stdio con las herramientas search, map, status e index (y read si hay fuentes).
    Mcp,
}

#[derive(clap::Args)]
struct IndexArgs {
    /// Raíz del proyecto a indexar.
    #[arg(long = "path", value_name = "P", default_value = ".")]
    path: PathBuf,
}

#[derive(clap::Args)]
struct StatusArgs {
    /// Proyecto cuyo índice se consulta (se busca `.unicorn/index.db` desde aquí hacia arriba).
    #[arg(long = "path", value_name = "P", default_value = ".")]
    path: PathBuf,
}

fn index_cmd(a: IndexArgs, index_dir: Option<&Path>) -> Result<String> {
    if neural::installation_home().is_some_and(|home| index::absolute(&a.path) == home)
        && index_dir.is_none()
    {
        bail!("selecciona un proyecto fuera del directorio de instalación");
    }
    let report = index::update(&a.path, index_dir)?;
    Ok(index::render_update(&report))
}

fn status_cmd(a: StatusArgs, index_dir: Option<&Path>) -> Result<String> {
    let db = match index_dir {
        Some(dir) => Some(index::db_path(dir)),
        None => index::find_from(&a.path),
    };
    // El motor semántico se informa siempre: la skill pide consultarlo aunque
    // el proyecto no tenga índice.
    let mut out = match db {
        Some(db) => index::render_status(&index::index_status(&db)?),
        None => format!(
            "INDEX: none (sin {DIR_NAME}/index.db desde {}; `unicorn index` lo crea)\n",
            a.path.display()
        ),
    };
    out.push_str(&neural::semantic_status());
    out.push_str(&catalog::summary(&a.path)?);
    Ok(out)
}

#[derive(clap::Args)]
struct MapArgs {
    /// No recorrer archivos ni carpetas ocultos.
    #[arg(long)]
    no_hidden: bool,
    /// Directorio raíz del mapa.
    #[arg(long = "path", value_name = "P", default_value = ".")]
    path: String,
    /// Profundidad de directorios mostrados.
    #[arg(long, default_value_t = 2)]
    depth: usize,
    /// Glob de archivos a incluir (repetible).
    #[arg(long = "include", value_name = "G")]
    include: Vec<String>,
    /// Glob de archivos a excluir (repetible).
    #[arg(long = "exclude", value_name = "G")]
    exclude: Vec<String>,
    /// Formato de salida.
    #[arg(long, value_enum, default_value = "compact")]
    format: FormatArg,
}

fn map(a: MapArgs) -> Result<String> {
    let mut q = Query::new("");
    q.paths = vec![PathBuf::from(a.path)];
    q.include = a.include;
    q.exclude = a.exclude;
    q.hidden = !a.no_hidden;
    let m = build_map(&q, a.depth)?;
    Ok(match a.format {
        FormatArg::Compact => render_map_compact(&m),
        FormatArg::Json => render_map_json(&m) + "\n",
    })
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Text,
    Regex,
    Symbol,
    Semantic,
    Hybrid,
}

impl ModeArg {
    fn lexical(self) -> Option<Mode> {
        match self {
            Self::Text | Self::Hybrid => Some(Mode::Text),
            Self::Regex => Some(Mode::Regex),
            Self::Symbol => Some(Mode::Symbol),
            Self::Semantic => None,
        }
    }
}

#[derive(clap::Args)]
struct ModelArgs {
    /// Modelo de embeddings (desarrollo): archivo GGUF (qwen) o carpeta potion.
    #[arg(long, global = true)]
    embed_model: Option<PathBuf>,
    /// Ruta al GGUF del reranker (desarrollo).
    #[arg(long, global = true)]
    rerank_model: Option<PathBuf>,
    /// Reevalúa los mejores candidatos (semantic_candidates) con el reranker local.
    #[arg(long, global = true, conflicts_with = "no_rerank")]
    rerank: bool,
    /// Desactiva el reranker incluso si está configurado.
    #[arg(long, global = true)]
    no_rerank: bool,
}

impl ModelArgs {
    fn options(&self, mode: Option<ModeArg>) -> NeuralOptions {
        NeuralOptions {
            semantic_only: matches!(mode, Some(ModeArg::Semantic)),
            hybrid: matches!(mode, Some(ModeArg::Hybrid)),
            embed_model: self.embed_model.clone(),
            rerank_model: self.rerank_model.clone(),
            rerank: if self.no_rerank {
                Some(false)
            } else {
                self.rerank.then_some(true)
            },
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum DetailArg {
    Auto,
    Refs,
    Fragments,
    Full,
}

#[derive(Clone, Copy, ValueEnum)]
enum FormatArg {
    Compact,
    Json,
}

#[derive(clap::Args)]
struct ExpansionArgs {
    /// Buscar también formas flexionadas en inglés y español (Snowball).
    #[arg(long)]
    stem: bool,
    /// Sinónimos de código y equivalencias inglés/español (activos por defecto; medido en el paso 13).
    #[arg(long, hide = true, overrides_with = "no_synonyms")]
    synonyms: bool,
    /// Desactiva los sinónimos de código y las equivalencias inglés/español.
    #[arg(long, overrides_with = "synonyms")]
    no_synonyms: bool,
    /// Expandir consultas de texto con términos de los mejores fragmentos de la primera pasada.
    #[arg(long)]
    prf: bool,
}

impl From<ExpansionArgs> for QueryExpansion {
    fn from(a: ExpansionArgs) -> Self {
        Self {
            stem: a.stem,
            // `--synonyms` se mantiene por compatibilidad; el último de los dos gana.
            synonyms: a.synonyms || !a.no_synonyms,
            prf: a.prf,
        }
    }
}

#[derive(clap::Args)]
struct SearchArgs {
    /// No recorrer archivos ni carpetas ocultos.
    #[arg(long)]
    no_hidden: bool,
    /// Términos de búsqueda (o patrón con --mode regex).
    query: String,
    /// Directorio o archivo donde buscar (repetible). Sin --web ni --mcp, por defecto `.`.
    #[arg(long = "path", value_name = "P")]
    paths: Vec<String>,
    /// Fuentes web donde buscar, separadas por comas. Con ellas, solo se busca en lo nombrado.
    #[arg(long, value_name = "NAMES", value_delimiter = ',')]
    web: Vec<String>,
    /// Servidores MCP donde buscar, separados por comas. Con ellos, solo se busca en lo nombrado.
    #[arg(long, value_name = "NAMES", value_delimiter = ',')]
    mcp: Vec<String>,
    /// Glob de archivos a incluir (repetible).
    #[arg(long = "include", value_name = "G")]
    include: Vec<String>,
    /// Glob de archivos a excluir (repetible).
    #[arg(long = "exclude", value_name = "G")]
    exclude: Vec<String>,
    /// Modo de búsqueda; sin él, la consulta se rutea sola (símbolo exacto o texto).
    #[arg(long, value_enum)]
    mode: Option<ModeArg>,
    /// Términos extra de baja ponderación (no se exigen en coincidencias).
    #[arg(long, value_name = "TEXT")]
    context: Option<String>,
    #[command(flatten)]
    expansion: ExpansionArgs,
    /// Máximo de archivos distintos.
    #[arg(long, default_value_t = 6)]
    max_files: usize,
    /// Máximo de fragmentos.
    #[arg(long, default_value_t = 8)]
    max_fragments: usize,
    /// Máximo de líneas por fragmento.
    #[arg(long, default_value_t = 80)]
    max_fragment_lines: usize,
    /// Presupuesto de tokens estimados (ceil(chars/2.4)) de toda la salida.
    #[arg(long, default_value_t = DEFAULT_MAX_TOKENS)]
    max_tokens: usize,
    /// Presupuesto de caracteres de toda la salida (se aplica el más restrictivo).
    #[arg(long, value_name = "N")]
    max_chars: Option<usize>,
    /// Puntuación mínima (0..1); por debajo se descartan y se cuentan en LOW. 0 = sin filtro.
    #[arg(long, value_name = "F", default_value_t = 0.5)]
    min_score: f32,
    /// Detalle: auto (contenido de los 3 primeros, resto refs), refs, fragments o full.
    #[arg(long, value_enum, default_value = "auto")]
    detail: DetailArg,
    /// Formato de salida.
    #[arg(long, value_enum, default_value = "compact")]
    format: FormatArg,
    /// No usar el índice aunque exista (búsqueda directa).
    #[arg(long)]
    no_index: bool,
    /// Salta los N primeros resultados de la lista ordenada.
    #[arg(long, value_name = "N", default_value_t = 0)]
    offset: usize,
    /// Ignora la memoria de la búsqueda idéntica y empieza de cero.
    #[arg(long)]
    fresh: bool,
}

fn search(a: SearchArgs, index_dir: Option<&Path>, models: &ModelArgs) -> Result<String> {
    let options = models.options(a.mode);
    let memory_key = format!("{options:?}");
    let format = a.format;
    let fresh = a.fresh;
    let mut q = build_query(a, index_dir)?;
    let mut retrieved = catalog::registry(&q)?.retrieve(&q, Arc::new(LocalSource::new(options)))?;
    // repetir exactamente la misma búsqueda sigue donde quedó (sin memoria, búsqueda normal)
    let memory = Memory::open(&q, &memory_key, &retrieved.ranked, fresh).ok();
    let remembered = memory.as_ref().map_or(0, |m| m.delivered);
    q.offset += remembered;
    retrieved.skip(q.offset);
    let response = build_context(&q, retrieved);
    if let Some(memory) = memory {
        let _ = memory.record(remembered + response.fragments_count.delivered);
    }
    Ok(render_search(&response, format))
}

#[derive(clap::Args)]
struct ReadArgs {
    /// `web:<url>` o una URL http(s), `mcp:<servidor>:<id>` o la ruta de un archivo.
    reference: String,
    /// Entrega solo las secciones que responden a esta consulta (sin ella, las primeras).
    #[arg(long, value_name = "Q")]
    query: Option<String>,
    /// Presupuesto de tokens estimados (ceil(chars/2.4)) de toda la salida.
    #[arg(long, default_value_t = DEFAULT_MAX_TOKENS)]
    max_tokens: usize,
    /// Formato de salida.
    #[arg(long, value_enum, default_value = "compact")]
    format: FormatArg,
}

fn read(a: ReadArgs) -> Result<String> {
    let opened = match Target::parse(&a.reference)? {
        Target::File(path) => sources::open_file(&path)?,
        Target::Web(url) => catalog::open_web(&url)?,
        Target::Mcp { server, id } => {
            catalog::build(Path::new("."), false, true)?.open_mcp(&server, &id)?
        }
    };
    let read = Read::new(a.query.as_deref(), a.max_tokens, &opened);
    Ok(match a.format {
        FormatArg::Compact => read.render_compact(),
        FormatArg::Json => {
            read.render_json()
                + "
"
        }
    })
}

fn render_search(response: &Response, format: FormatArg) -> String {
    match format {
        FormatArg::Compact => render_compact(response),
        FormatArg::Json => render_json(response) + "\n",
    }
}

fn build_query(a: SearchArgs, index_dir: Option<&Path>) -> Result<Query> {
    if a.query.trim().is_empty() {
        bail!("la consulta no puede estar vacía");
    }
    // sin rutas, el proyecto solo se busca si no se nombró ninguna otra fuente
    let paths = if a.paths.is_empty() && a.web.is_empty() && a.mcp.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        a.paths.into_iter().map(PathBuf::from).collect()
    };
    Ok(Query {
        text: a.query,
        mode: a.mode.and_then(ModeArg::lexical),
        paths,
        web: a.web,
        mcp: a.mcp,
        include: a.include,
        exclude: a.exclude,
        context: a.context,
        expansion: a.expansion.into(),
        hidden: !a.no_hidden,
        use_index: !a.no_index,
        index_dir: index_dir.map(Path::to_path_buf),
        offset: a.offset,
        limits: Limits {
            max_files: a.max_files,
            max_fragments: a.max_fragments,
            max_fragment_lines: a.max_fragment_lines,
            max_tokens: a.max_tokens,
            max_chars: a.max_chars,
            min_score: (a.min_score > 0.0).then_some(a.min_score),
            detail: match a.detail {
                DetailArg::Auto => Detail::Auto,
                DetailArg::Refs => Detail::Refs,
                DetailArg::Fragments => Detail::Fragments,
                DetailArg::Full => Detail::Full,
            },
        },
    })
}

#[derive(clap::Args)]
struct EvalArgs {
    /// Fuerza el modo de recuperación para todas las consultas.
    #[arg(long, value_enum)]
    mode: Option<ModeArg>,
    /// Archivo JSON de consultas (ver `bench/`).
    queries: PathBuf,
    /// Corte de Recall/Precision/nDCG.
    #[arg(long, default_value_t = 10)]
    k: usize,
    /// Formato de salida.
    #[arg(long, value_enum, default_value = "compact")]
    format: FormatArg,
    /// No usar el índice aunque exista (búsqueda directa).
    #[arg(long)]
    no_index: bool,
    #[command(flatten)]
    expansion: ExpansionArgs,
}

/// Envoltorio para reutilizar el parser de `search` con los `args` de cada consulta.
#[derive(Parser)]
#[command(name = "search")]
struct SearchOnly {
    #[command(flatten)]
    args: SearchArgs,
}

/// Milisegundos desde `since`.
fn ms_since(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn eval(a: EvalArgs, index_dir: Option<&Path>, models: &ModelArgs) -> Result<String> {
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
    let root_str = root.to_string_lossy().into_owned();
    let mut reports = Vec::new();
    for eq in &file.queries {
        let mut argv: Vec<String> = vec!["search".into(), "--path".into(), root_str.clone()];
        argv.extend(eq.args.iter().cloned());
        argv.push("--".into());
        argv.push(eq.query.clone());
        let mut parsed = SearchOnly::try_parse_from(&argv)
            .map_err(|e| anyhow::anyhow!("consulta {}: args inválidos: {e}", eq.id))?;
        parsed.args.mode = a.mode.or(parsed.args.mode);
        let options = models.options(parsed.args.mode);
        let format = parsed.args.format;
        let mut q = build_query(parsed.args, index_dir)?;
        q.use_index &= !a.no_index;
        q.expansion.stem |= a.expansion.stem;
        q.expansion.synonyms &= !a.expansion.no_synonyms;
        q.expansion.prf |= a.expansion.prf;
        let relevant = resolve_relevant(&root, &eq.relevant);
        let start = Instant::now();
        let mut retrieved = neural::retrieve(&q, &options)?;
        let retrieve_ms = ms_since(start);
        retrieved.skip(q.offset);
        // métricas sobre la lista completa, antes de los límites de build_context
        let metrics_start = Instant::now();
        let hits = hits_for(&retrieved.ranked, &relevant);
        let candidates = retrieved.ranked.len();
        let metrics = eval_metrics(&hits, relevant.len(), a.k);
        let ranking_ms = retrieve_ms + ms_since(metrics_start);
        // `search` tal como se ejecuta: recuperar, aplicar límites y renderizar
        let context_start = Instant::now();
        let response = build_context(&q, retrieved);
        std::hint::black_box(render_search(&response, format));
        let latency_ms = retrieve_ms + ms_since(context_start);
        reports.push(QueryReport {
            id: eq.id.clone(),
            query: eq.query.clone(),
            relevant: relevant.len(),
            metrics,
            first_hit_rank: hits.iter().position(|h| !h.is_empty()).map(|i| i + 1),
            candidates,
            tokens: response.tokens.used,
            latency_ms,
            ranking_ms,
        });
    }
    let report = summarize(reports, a.k);
    let out = match a.format {
        FormatArg::Compact => render_report_compact(&report),
        FormatArg::Json => render_report_json(&report) + "\n",
    };
    Ok(out)
}

/// Ejecuta un comando y devuelve su salida; la CLI la imprime y el MCP la entrega.
fn run(cli: Cli) -> Result<String> {
    let dir = cli.index_dir.as_deref();
    match cli.command {
        Command::Search(a) => search(a, dir, &cli.models),
        Command::Index(a) => index_cmd(a, dir),
        Command::Status(a) => status_cmd(a, dir),
        Command::Map(a) => map(a),
        Command::Read(a) => read(a),
        Command::Sources(a) => catalog::sources_cmd(a),
        Command::Eval(a) => eval(a, dir, &cli.models),
        Command::Mcp => bail!("`mcp` no se ejecuta como comando de una sola vez"),
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse(); // errores de uso: clap sale con código 2
    let result = match cli.command {
        Command::Mcp => mcp::serve(),
        _ => run(cli).map(|out| print!("{out}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}
