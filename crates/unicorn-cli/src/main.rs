mod catalog;
mod mcp;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use unicorn_core::eval::{
    EvalFile, QueryReport, hits_for, metrics as eval_metrics, render_report_compact,
    render_report_json, resolve_relevant, summarize,
};
use unicorn_core::files;
use unicorn_core::index::{self, DIR_NAME};
use unicorn_core::memory::Memory;
use unicorn_core::near::Near;
use unicorn_core::neural::{self, NeuralOptions};
use unicorn_core::render::NamesResponse;
use unicorn_core::scope::{Kinds, Terms};
use unicorn_core::sources::{self, LocalSource, Read, ReadOptions, Target};
use unicorn_core::tokens::{chars_for, tokens_for};
use unicorn_core::walk::Prefer;
use unicorn_core::walk::split_list;
use unicorn_core::{
    DEFAULT_MAX_CHARS, Detail, LOCATE_MAX_CHARS, Limits, Mode, Query, QueryExpansion, Response,
    build_context, build_map, render_compact, render_json, render_map_compact, render_map_json,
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
    Search(Box<SearchArgs>),
    /// Dónde se declara un identificador (función, tipo, campo, constante, macro), en cualquier lenguaje.
    Def(SymbolArgs),
    /// Dónde se usa un identificador (palabra completa), sin las líneas que lo declaran.
    Refs(SymbolArgs),
    /// Crea o actualiza el índice `.unicorn/index.db` (solo reprocesa lo que cambió).
    Index(IndexArgs),
    /// Estado del índice: archivos, fragmentos, obsoletos, tamaño y lenguajes.
    Status(StatusArgs),
    /// Archivos por nombre o ruta, de cualquier tipo (también binarios), sin leer contenido.
    Files(FilesArgs),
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
    /// Solo esto: `dir/` = carpeta, `*.md` = patrón de archivos (sintaxis de .gitignore; repetible o con coma).
    #[arg(long = "include", value_name = "G")]
    include: Vec<String>,
    /// Fuera esto: `dir/` = carpeta, `*.md` = patrón de archivos (sintaxis de .gitignore; repetible o con coma).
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
        FormatArg::Json => {
            render_map_json(&m)
                + "
"
        }
    })
}

#[derive(Clone, Copy, ValueEnum)]
enum ModeArg {
    Text,
    #[value(hide = true)]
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
    #[arg(help_heading = "Avanzado", long, global = true)]
    embed_model: Option<PathBuf>,
    /// Ruta al GGUF del reranker (desarrollo).
    #[arg(help_heading = "Avanzado", long, global = true)]
    rerank_model: Option<PathBuf>,
    /// Reevalúa los mejores candidatos (semantic_candidates) con el reranker local.
    #[arg(
        help_heading = "Avanzado",
        long,
        global = true,
        conflicts_with = "no_rerank"
    )]
    rerank: bool,
    /// Desactiva el reranker incluso si está configurado.
    #[arg(help_heading = "Avanzado", long, global = true)]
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

/// Opciones de `--regex` con los nombres de `rg`.
#[derive(clap::Args, Clone, Copy, Default)]
struct RegexFlags {
    /// Con --regex: solo palabras completas (como `rg -w`).
    #[arg(help_heading = "Regex", short = 'w', long = "word")]
    word: bool,
    /// Con --regex: sin distinguir mayúsculas (como `rg -i`).
    #[arg(help_heading = "Regex", short = 'i', long = "ignore-case")]
    ignore_case: bool,
    /// Con --regex: texto literal, sin metacaracteres (como `rg -F`).
    #[arg(help_heading = "Regex", short = 'F', long = "fixed")]
    fixed: bool,
}

impl RegexFlags {
    /// Un solo patrón a partir de los `--regex` (alternativas) y las opciones.
    fn compose(self, patterns: &[String]) -> Result<Option<String>> {
        if patterns.is_empty() {
            if self.word || self.ignore_case || self.fixed {
                bail!("-w, -i y -F acompañan a --regex");
            }
            return Ok(None);
        }
        let parts: Vec<String> = patterns
            .iter()
            .map(|p| {
                if self.fixed {
                    regex::escape(p)
                } else {
                    p.clone()
                }
            })
            .collect();
        let mut re = if parts.len() == 1 {
            parts[0].clone()
        } else {
            format!("(?:{})", parts.join(")|(?:"))
        };
        if self.word {
            // como `rg -w`: sin letra pegada afuera, aunque el patrón termine en `(` o `=`
            re = format!(r"\b{{start-half}}(?:{re})\b{{end-half}}");
        }
        if self.ignore_case {
            re = format!("(?i){re}");
        }
        Ok(Some(re))
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum DetailArg {
    Locate,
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
    #[arg(help_heading = "Avanzado", long)]
    stem: bool,
    /// Sinónimos de código y equivalencias inglés/español (activos por defecto; medido en el paso 13).
    #[arg(
        help_heading = "Avanzado",
        long,
        hide = true,
        overrides_with = "no_synonyms"
    )]
    synonyms: bool,
    /// Desactiva los sinónimos de código y las equivalencias inglés/español.
    #[arg(help_heading = "Avanzado", long, overrides_with = "synonyms")]
    no_synonyms: bool,
    /// Expandir consultas de texto con términos de los mejores fragmentos de la primera pasada.
    #[arg(help_heading = "Avanzado", long)]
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
    /// Palabras a buscar en el contenido (o --query / --regex). Sin comillas también:
    /// `unicorn search temp top_k` = `unicorn search "temp top_k"`.
    query: Option<String>,
    /// Las palabras que siguen, sin comillas.
    #[arg(hide = true, num_args = 0..)]
    more_words: Vec<String>,
    /// Aviso para la respuesta (palabras ignoradas junto a `--regex`).
    #[arg(skip)]
    note: Option<String>,
    /// Lo mismo que las palabras sin flag (`--query "build cache"`).
    #[arg(
        help_heading = "Qué buscar",
        long = "query",
        id = "query_flag",
        value_name = "Q",
        conflicts_with = "query"
    )]
    query_flag: Option<String>,
    /// Patrón regex en lugar de palabras (como `rg -e`; repetible = cualquiera de ellos).
    #[arg(
        help_heading = "Qué buscar",
        long,
        value_name = "P",
        conflicts_with = "query_flag"
    )]
    regex: Vec<String>,
    #[command(flatten)]
    regex_flags: RegexFlags,
    /// Solo fragmentos de estos tipos: fn, type, const, doc, text (repetible o con coma).
    #[arg(help_heading = "Qué buscar", long = "kind", value_name = "KINDS")]
    kind: Vec<String>,
    /// Términos que todo fragmento tiene que contener (repetible o con coma).
    #[arg(help_heading = "Qué buscar", long = "must", value_name = "T")]
    must: Vec<String>,
    /// Términos que descartan el fragmento que los contiene (repetible o con coma).
    #[arg(help_heading = "Qué buscar", long = "not", value_name = "T")]
    not: Vec<String>,
    /// Lo que estás mirando: prioriza lo conectado a ese archivo (y línea).
    #[arg(help_heading = "Qué buscar", long = "near", value_name = "PATH[:LINE]")]
    near: Option<String>,
    /// semantic (por significado) o hybrid, con motor local; sin él, la consulta se rutea sola.
    #[arg(help_heading = "Qué buscar", long, value_enum)]
    mode: Option<ModeArg>,
    /// Directorio o archivo donde buscar (repetible). Sin --web ni --mcp, por defecto `.`.
    #[arg(help_heading = "Dónde buscar", long = "path", value_name = "P")]
    paths: Vec<String>,
    /// Solo esto: `dir/` = carpeta, `*.md` = patrón de archivos (sintaxis de .gitignore; repetible o con coma).
    #[arg(help_heading = "Dónde buscar", long = "include", value_name = "G")]
    include: Vec<String>,
    /// Fuera esto: `dir/` = carpeta, `*.md` = patrón de archivos (sintaxis de .gitignore; repetible o con coma).
    #[arg(help_heading = "Dónde buscar", long = "exclude", value_name = "G")]
    exclude: Vec<String>,
    /// Sube los resultados de estas rutas sin quitar los demás (repetible o con coma).
    #[arg(help_heading = "Dónde buscar", long = "prefer", value_name = "G")]
    prefer: Vec<String>,
    /// No recorrer archivos ni carpetas ocultos.
    #[arg(help_heading = "Dónde buscar", long)]
    no_hidden: bool,
    /// Máximo de caracteres de toda la salida [default: 2000 con locate, 6000 con los demás detalles].
    #[arg(help_heading = "Cantidad y paginación", long, value_name = "N")]
    max_chars: Option<usize>,
    /// Detalle: locate (una línea por resultado con sus coincidencias, contenido solo del primero si es fuerte), auto (contenido de los 3 primeros), refs, fragments o full (con la cabecera completa).
    #[arg(
        help_heading = "Cantidad y paginación",
        long,
        value_enum,
        default_value = "locate"
    )]
    detail: DetailArg,
    /// Salta los N primeros resultados de la lista ordenada.
    #[arg(
        help_heading = "Cantidad y paginación",
        long,
        value_name = "N",
        default_value_t = 0
    )]
    offset: usize,
    /// Ignora la memoria de la búsqueda idéntica y empieza de cero.
    #[arg(help_heading = "Cantidad y paginación", long)]
    fresh: bool,
    /// Segundos de la búsqueda de contenido; al vencerse, lo leído con `STATUS: partial` (0 = sin tope).
    #[arg(
        help_heading = "Cantidad y paginación",
        long = "timeout",
        value_name = "S",
        default_value_t = 60.0
    )]
    timeout: f64,
    /// Formato de salida.
    #[arg(
        help_heading = "Cantidad y paginación",
        long,
        value_enum,
        default_value = "compact"
    )]
    format: FormatArg,
    /// Fuentes web donde buscar, separadas por comas. Con ellas, solo se busca en lo nombrado.
    #[arg(
        help_heading = "Fuentes externas",
        long,
        value_name = "NAMES",
        value_delimiter = ','
    )]
    web: Vec<String>,
    /// Servidores MCP donde buscar, separados por comas. Con ellos, solo se busca en lo nombrado.
    #[arg(
        help_heading = "Fuentes externas",
        long,
        value_name = "NAMES",
        value_delimiter = ','
    )]
    mcp: Vec<String>,
    /// Términos extra de baja ponderación (no se exigen en coincidencias).
    #[arg(help_heading = "Avanzado", long, value_name = "TEXT")]
    context: Option<String>,
    #[command(flatten)]
    expansion: ExpansionArgs,
    /// Máximo de archivos distintos.
    #[arg(help_heading = "Avanzado", long, default_value_t = 6)]
    max_files: usize,
    /// Máximo de fragmentos.
    #[arg(help_heading = "Avanzado", long, default_value_t = 8)]
    max_fragments: usize,
    /// Máximo de líneas por fragmento.
    #[arg(help_heading = "Avanzado", long, default_value_t = 80)]
    max_fragment_lines: usize,
    /// Igual que --max-chars, en tokens estimados (chars/2.4).
    #[arg(help_heading = "Avanzado", long, value_name = "N", hide = true)]
    max_tokens: Option<usize>,
    /// Puntuación mínima (0..1); por debajo se descartan y se cuentan en LOW. 0 = sin filtro.
    #[arg(
        help_heading = "Avanzado",
        long,
        value_name = "F",
        default_value_t = 0.5
    )]
    min_score: f32,
    /// No usar el índice aunque exista (búsqueda directa).
    #[arg(help_heading = "Avanzado", long)]
    no_index: bool,
}

fn search(a: SearchArgs, index_dir: Option<&Path>, models: &ModelArgs) -> Result<String> {
    search_with(a, index_dir, models, |_| true)
}

/// `search` con un filtro sobre los candidatos antes de la memoria y el armado (lo usa `refs`).
fn search_with(
    mut a: SearchArgs,
    index_dir: Option<&Path>,
    models: &ModelArgs,
    // devuelve si se puede sugerir buscar sin filtros (`refs` filtra a propósito: no)
    filter: impl FnOnce(&mut unicorn_core::Retrieved) -> bool,
) -> Result<String> {
    a.resolve_query()?;
    let options = models.options(a.mode);
    let memory_key = format!("{options:?}");
    let format = a.format;
    let fresh = a.fresh;
    let note = a.note.take();
    let mode = a.mode;
    if a.query.is_none() {
        bail!(
            "hace falta una consulta: palabras, --query o --regex (archivos por nombre: unicorn files)"
        );
    }
    let mut q = build_query(a, index_dir)?;
    let mut retrieved = catalog::registry(&q)?.retrieve(&q, Arc::new(LocalSource::new(options)))?;
    let unfiltered = filter(&mut retrieved);
    // repetir exactamente la misma búsqueda sigue donde quedó (sin memoria, búsqueda normal)
    let memory = Memory::open(&q, &memory_key, &retrieved.ranked, fresh).ok();
    let mut remembered = memory.as_ref().map_or(0, |m| m.delivered);
    // si la repetición ya no tiene nada nuevo, vuelve a empezar: un `EMPTY` acá se leería
    // como "no hay evidencia" cuando sí la hubo en la búsqueda anterior
    let again = (remembered > 0).then(|| (q.clone(), retrieved.clone()));
    q.offset += remembered;
    retrieved.skip(q.offset);
    let mut response = build_context(&q, retrieved);
    if let Some((q0, mut r0)) = again.filter(|_| response.fragments_count.delivered == 0) {
        r0.skip(q0.offset);
        response = build_context(&q0, r0);
        response.warnings.push(
            "NOTE: same search again: nothing new, showing it from the start (`read` a ref for more)"
                .to_owned(),
        );
        remembered = 0;
    }
    if let Some(memory) = memory {
        let _ = memory.record(remembered + response.fragments_count.delivered);
    }
    response.warnings.extend(note);
    if unfiltered
        && remembered == 0
        && matches!(
            response.status,
            unicorn_core::Status::Weak | unicorn_core::Status::Empty
        )
        && let Some(hint) = outside_filters(&q, models.options(mode))
    {
        response.warnings.push(hint);
    }
    Ok(render_search(&response, format))
}

/// Con los filtros (`--path`, `--include`, `--exclude`, `--kind`) la búsqueda salió débil o
/// vacía: si sin ellos hay coincidencias fuertes, una línea con la mejor. El agente que filtró
/// por el archivo equivocado no gasta otra ronda adivinando dónde está.
fn outside_filters(q: &Query, options: NeuralOptions) -> Option<String> {
    let filtered = q.paths.iter().any(|p| p != Path::new("."))
        || !q.include.is_empty()
        || !q.exclude.is_empty()
        || !q.kind.is_empty();
    if !filtered || !q.web.is_empty() || !q.mcp.is_empty() {
        return None;
    }
    let mut wide = q.clone();
    wide.paths = vec![PathBuf::from(".")];
    wide.include.clear();
    wide.exclude.clear();
    wide.kind = Kinds::default();
    wide.offset = 0;
    let found = catalog::registry(&wide)
        .ok()?
        .retrieve(&wide, Arc::new(LocalSource::new(options)))
        .ok()?;
    let strong: Vec<_> = found
        .ranked
        .iter()
        .filter(|r| r.relevance == unicorn_core::Relevance::High)
        .collect();
    let best = strong.first()?;
    let mut drop = Vec::new();
    if q.paths.iter().any(|p| p != Path::new(".")) {
        drop.push("--path");
    }
    if !q.include.is_empty() {
        drop.push("--include");
    }
    if !q.exclude.is_empty() {
        drop.push("--exclude");
    }
    if !q.kind.is_empty() {
        drop.push("--kind");
    }
    Some(format!(
        "NOTE: outside the filters: {} strong hits, best {} → drop {}",
        strong.len(),
        best.candidate.origin.reference(),
        drop.join("/")
    ))
}

impl SearchArgs {
    /// `--query` y `--regex` pasan a la consulta (con `--regex`, modo regex).
    fn resolve_query(&mut self) -> Result<()> {
        if let Some(q) = self.query_flag.take() {
            self.query = Some(q);
        }
        // palabras sin comillas: una sola consulta, como si fueran entre comillas
        if !self.more_words.is_empty() {
            let mut words: Vec<String> = self.query.take().into_iter().collect();
            words.append(&mut self.more_words);
            self.query = Some(words.join(" "));
        }
        if let Some(r) = self.regex_flags.compose(&std::mem::take(&mut self.regex))? {
            if self.mode.is_some_and(|m| !matches!(m, ModeArg::Regex)) {
                bail!("--regex ya es un modo: no se combina con --mode");
            }
            // palabras y regex a la vez: manda el regex y se avisa, en lugar de un error que
            // le cuesta al agente otra llamada
            if let Some(words) = self.query.take().filter(|w| !w.trim().is_empty()) {
                self.note = Some(format!("NOTE: words ignored with --regex: {words}"));
            }
            self.mode = Some(ModeArg::Regex);
            self.query = Some(r);
        }
        Ok(())
    }
}

/// `def` y `refs`: un identificador y dónde buscarlo.
#[derive(clap::Args)]
struct SymbolArgs {
    /// Identificador exacto (función, tipo, campo, constante, macro).
    #[arg(value_name = "NOMBRE")]
    name: String,
    /// Directorio o archivo donde buscar (repetible); por defecto, `.`.
    #[arg(long = "path", value_name = "P")]
    paths: Vec<String>,
    /// Solo esto (sintaxis de .gitignore; repetible o con coma).
    #[arg(long = "include", value_name = "G")]
    include: Vec<String>,
    /// Fuera esto (sintaxis de .gitignore; repetible o con coma).
    #[arg(long = "exclude", value_name = "G")]
    exclude: Vec<String>,
    /// Lo que estás mirando (`path:línea`): sube lo conectado a ese lugar.
    #[arg(long = "near", value_name = "PATH[:LINE]")]
    near: Option<String>,
    /// Máximo de caracteres de la salida [default: 2000].
    #[arg(long, value_name = "N")]
    max_chars: Option<usize>,
    /// Ignora la memoria de la búsqueda idéntica y empieza de cero.
    #[arg(long)]
    fresh: bool,
    /// Formato de salida.
    #[arg(long, value_enum, default_value = "compact")]
    format: FormatArg,
}

/// Argumentos de `search` equivalentes a `def` o `refs`.
fn symbol_search(a: &SymbolArgs, pattern: String) -> Result<SearchArgs> {
    let mut argv: Vec<String> = vec!["search".into(), "--regex".into(), pattern];
    for (flag, values) in [
        ("--path", &a.paths),
        ("--include", &a.include),
        ("--exclude", &a.exclude),
    ] {
        for v in values {
            argv.extend([flag.to_string(), v.clone()]);
        }
    }
    if let Some(near) = &a.near {
        argv.extend(["--near".into(), near.clone()]);
    }
    if let Some(n) = a.max_chars {
        argv.extend(["--max-chars".into(), n.to_string()]);
    }
    if a.fresh {
        argv.push("--fresh".into());
    }
    if matches!(a.format, FormatArg::Json) {
        argv.extend(["--format".into(), "json".into()]);
    }
    Ok(SearchOnly::try_parse_from(&argv)
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .args)
}

/// `unicorn def NOMBRE`: dónde se declara.
fn def_cmd(a: SymbolArgs, index_dir: Option<&Path>, models: &ModelArgs) -> Result<String> {
    let args = symbol_search(&a, unicorn_core::definition::pattern(&a.name))?;
    search_with(args, index_dir, models, |_| true)
}

/// `unicorn refs NOMBRE`: dónde se usa (palabra completa), sin los fragmentos que solo lo declaran.
fn refs_cmd(a: SymbolArgs, index_dir: Option<&Path>, models: &ModelArgs) -> Result<String> {
    let pattern = format!(r"\b{}\b", regex::escape(&a.name));
    let mut args = symbol_search(&a, pattern.clone())?;
    args.detail = DetailArg::Refs;
    let word = regex::Regex::new(&pattern)?;
    let def = regex::Regex::new(&unicorn_core::definition::pattern(&a.name))?;
    search_with(args, index_dir, models, move |r| {
        r.ranked.retain(|rk| {
            rk.candidate
                .content
                .lines()
                .any(|l| word.is_match(l) && !def.is_match(l))
        });
        false
    })
}

#[derive(clap::Args)]
struct FilesArgs {
    /// Nombre o ruta: glob (`*explore*`) o palabras (`file explorer`); varios o con coma.
    #[arg(required = true, value_name = "PATRÓN")]
    patterns: Vec<String>,
    /// Dónde buscar (repetible); por defecto, la carpeta actual.
    #[arg(help_heading = "Dónde buscar", long = "path", value_name = "P")]
    paths: Vec<String>,
    /// Solo estas carpetas o archivos (sintaxis de .gitignore; repetible o con coma).
    #[arg(help_heading = "Dónde buscar", long = "include", value_name = "G")]
    include: Vec<String>,
    /// Fuera estas carpetas o archivos (sintaxis de .gitignore; repetible o con coma).
    #[arg(help_heading = "Dónde buscar", long = "exclude", value_name = "G")]
    exclude: Vec<String>,
    /// No recorrer archivos ni carpetas ocultos.
    #[arg(help_heading = "Dónde buscar", long)]
    no_hidden: bool,
    /// Máximo de archivos listados.
    #[arg(
        help_heading = "Cantidad y paginación",
        long,
        value_name = "N",
        default_value_t = 50
    )]
    limit: usize,
    /// Segundos de recorrido (0 = sin tope); al vencerse, lo encontrado con `STATUS: partial`.
    #[arg(
        help_heading = "Cantidad y paginación",
        long,
        value_name = "S",
        default_value_t = 30.0
    )]
    timeout: f64,
    /// Máximo de caracteres de toda la salida.
    #[arg(help_heading = "Cantidad y paginación", long, value_name = "N", default_value_t = DEFAULT_MAX_CHARS)]
    max_chars: usize,
    /// Formato de salida.
    #[arg(
        help_heading = "Cantidad y paginación",
        long,
        value_enum,
        default_value = "compact"
    )]
    format: FormatArg,
}

/// `unicorn files`: archivos por nombre o ruta, de cualquier tipo, sin leer contenido.
fn find_files(a: FilesArgs) -> Result<String> {
    let mut q = Query::new("");
    q.paths = if a.paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        a.paths.into_iter().map(PathBuf::from).collect()
    };
    q.include = a.include;
    q.exclude = a.exclude;
    q.hidden = !a.no_hidden;
    let deadline = (a.timeout > 0.0).then(|| Instant::now() + Duration::from_secs_f64(a.timeout));
    let (names, filters) = files::find(&q, &a.patterns, a.limit, deadline)?;
    let out = NamesResponse::new(&names, filters.as_ref());
    Ok(match a.format {
        FormatArg::Compact => out.compact(a.max_chars),
        FormatArg::Json => out.json() + "\n",
    })
}

#[derive(clap::Args)]
struct ReadArgs {
    /// Archivo (`a.rs`, `a.rs:150`, `a.rs:100-115`, `a.rs#nombre`), URL, `web:<url>` o
    /// `mcp:<servidor>:<id>`.
    reference: String,
    /// Palabras: solo las secciones que responden (sin búsqueda, las primeras).
    #[arg(help_heading = "Búsqueda dentro", long, value_name = "Q")]
    query: Option<String>,
    /// Patrón regex en lugar de palabras: las secciones que coinciden, en orden (repetible = cualquiera).
    #[arg(
        help_heading = "Búsqueda dentro",
        long,
        value_name = "P",
        conflicts_with = "query"
    )]
    regex: Vec<String>,
    #[command(flatten)]
    regex_flags: RegexFlags,
    /// Cada sección entregada contiene este término (repetible o con coma).
    #[arg(help_heading = "Búsqueda dentro", long = "must", value_name = "T")]
    must: Vec<String>,
    /// Fuera las secciones que contienen este término (repetible o con coma).
    #[arg(help_heading = "Búsqueda dentro", long = "not", value_name = "T")]
    not: Vec<String>,
    /// Máximo de caracteres de toda la salida.
    #[arg(help_heading = "Cantidad y paginación", long, value_name = "N", default_value_t = DEFAULT_MAX_CHARS)]
    max_chars: usize,
    /// Igual que --max-chars, en tokens estimados (chars/2.4).
    #[arg(help_heading = "Avanzado", long, value_name = "N", hide = true)]
    max_tokens: Option<usize>,
    /// Formato de salida.
    #[arg(
        help_heading = "Cantidad y paginación",
        long,
        value_enum,
        default_value = "compact"
    )]
    format: FormatArg,
}

fn read(a: ReadArgs) -> Result<String> {
    let (opened, at) = match Target::parse(&a.reference)? {
        Target::File(path, at) => (sources::open_file(&path)?, at),
        Target::Web(url) => (catalog::open_web(&url)?, None),
        Target::Mcp { server, id } => (
            catalog::build(Path::new("."), false, true)?.open_mcp(&server, &id)?,
            None,
        ),
    };
    let must: Vec<String> = a.must.iter().flat_map(|v| split_list(v)).collect();
    let not: Vec<String> = a.not.iter().flat_map(|v| split_list(v)).collect();
    let regex = a.regex_flags.compose(&a.regex)?;
    let read = Read::new(
        &ReadOptions {
            at: at.as_ref(),
            query: a.query.as_deref(),
            regex: regex.as_deref(),
            must: &must,
            not: &not,
            max_chars: budget_chars(a.max_chars, a.max_tokens),
        },
        &opened,
    )?;
    Ok(match a.format {
        FormatArg::Compact => read.render_compact(),
        FormatArg::Json => read.render_json() + "\n",
    })
}

fn render_search(response: &Response, format: FormatArg) -> String {
    match format {
        FormatArg::Compact => render_compact(response),
        FormatArg::Json => {
            render_json(response)
                + "
"
        }
    }
}

/// Presupuesto en caracteres: `--max-chars`, o `--max-tokens` (oculto) convertido; el menor.
fn budget_chars(max_chars: usize, max_tokens: Option<usize>) -> usize {
    max_tokens.map_or(max_chars, |t| chars_for(t).min(max_chars))
}

fn build_query(a: SearchArgs, index_dir: Option<&Path>) -> Result<Query> {
    let default_chars = match a.detail {
        DetailArg::Locate => LOCATE_MAX_CHARS,
        _ => DEFAULT_MAX_CHARS,
    };
    // un `--max-tokens` explícito reemplaza al presupuesto por defecto (no al `--max-chars` dado)
    let chars = match (a.max_chars, a.max_tokens) {
        (None, Some(t)) => chars_for(t),
        (c, t) => budget_chars(c.unwrap_or(default_chars), t),
    };
    let text = a.query.clone().unwrap_or_default();
    if a.query.is_some() && text.trim().is_empty() {
        bail!("la consulta no puede estar vacía");
    }
    let deadline = (a.timeout > 0.0).then(|| Instant::now() + Duration::from_secs_f64(a.timeout));
    // sin rutas, el proyecto solo se busca si no se nombró ninguna otra fuente
    let paths = if a.paths.is_empty() && a.web.is_empty() && a.mcp.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        a.paths.into_iter().map(PathBuf::from).collect()
    };
    let prefer = Prefer::new(
        &a.prefer,
        paths.first().map_or(Path::new("."), PathBuf::as_path),
    )?;
    Ok(Query {
        text,
        mode: a.mode.and_then(ModeArg::lexical),
        paths,
        web: a.web,
        mcp: a.mcp,
        include: a.include,
        exclude: a.exclude,
        kind: Kinds::parse(&a.kind)?,
        must: Terms::parse(&a.must),
        not: Terms::parse(&a.not),
        prefer,
        near: a.near.as_deref().map(Near::load).transpose()?,
        deadline,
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
            max_tokens: tokens_for(chars),
            max_chars: Some(chars),
            min_score: (a.min_score > 0.0).then_some(a.min_score),
            detail: match a.detail {
                DetailArg::Locate => Detail::Locate,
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
    /// Archivo JSON de consultas (ejemplo: `tests/fixtures/basic-queries.json`).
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
        parsed.args.resolve_query()?;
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
            tokens: tokens_for(response.chars.used),
            latency_ms,
            ranking_ms,
        });
    }
    let report = summarize(reports, a.k);
    let out = match a.format {
        FormatArg::Compact => render_report_compact(&report),
        FormatArg::Json => {
            render_report_json(&report)
                + "
"
        }
    };
    Ok(out)
}

/// Ejecuta un comando y devuelve su salida; la CLI la imprime y el MCP la entrega.
fn run(cli: Cli) -> Result<String> {
    let dir = cli.index_dir.as_deref();
    match cli.command {
        Command::Search(a) => search(*a, dir, &cli.models),
        Command::Def(a) => def_cmd(a, dir, &cli.models),
        Command::Refs(a) => refs_cmd(a, dir, &cli.models),
        Command::Index(a) => index_cmd(a, dir),
        Command::Status(a) => status_cmd(a, dir),
        Command::Map(a) => map(a),
        Command::Files(a) => find_files(a),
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
