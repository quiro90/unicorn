//! Motor semántico (Blink, siempre): dos modelos, configuración, vía perezosa sobre los mejores
//! candidatos léxicos y fusión RRF con el ranking léxico.
//!
//! La búsqueda léxica produce los candidatos; solo los K mejores pasan por el modelo, en un
//! lote, con caché por hash y un tope de tiempo. Nunca se vectoriza el repositorio entero.
//! Cada candidato va al modelo de su tipo ([`Model::of_path`]): código a `blink-code-16M`, el
//! resto (prosa, docs, web) a `blink-multilingual-64M`. Los cosenos de dos modelos no se
//! comparan crudos: cada uno se mide contra el umbral "alto" de su modelo. Si falta un modelo,
//! su grupo queda léxico con un aviso.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use model2vec_rs::model::StaticModel;
use serde::{Deserialize, Serialize};
use xxhash_rust::xxh3::xxh3_128;

use crate::semantic::{self, EmbedEngine, VectorCache};
use crate::{Candidate, Query, Ranked, Relevance, Retrieved, Route, fuse};

/// Candidatos léxicos que pasan por el modelo (`semantic_candidates`).
pub const DEFAULT_CANDIDATES: usize = 30;
/// Tope de tiempo de la fase semántica en segundos (`semantic_timeout_s`).
pub const DEFAULT_TIMEOUT_S: f64 = 15.0;
/// Minutos que el daemon de embeddings sigue vivo sin uso (`engine_idle_minutes`); 0 = sin
/// daemon, cada consulta carga los modelos.
pub const DEFAULT_IDLE_MINUTES: u64 = 2;
/// Más de esto no: los modelos ocupan ~330 MB mientras el daemon vive.
pub const MAX_IDLE_MINUTES: u64 = 10;
/// Ventanas de `semantic_candidates` como máximo cuando se pide llenar la etapa alta.
pub const MAX_WINDOWS: usize = 3;

/// Cuánto se espera a que arranque un daemon recién lanzado (cargar el modelo de texto en
/// frío tarda ~2,5 s); después, la consulta carga el modelo en su proceso.
const DAEMON_START: Duration = Duration::from_secs(8);
/// Pesos de un modelo Blink (formato model2vec).
const WEIGHTS: &str = "model.safetensors";
const BATCH: usize = 256;

/// Los dos modelos Blink. En el protocolo del daemon viajan como `"code"` y `"text"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    /// `blink-code-16M`: fragmentos de código y configuración.
    Code,
    /// `blink-multilingual-64M`: prosa, documentación y web, en más de 100 idiomas.
    Text,
}

impl Model {
    pub const ALL: [Model; 2] = [Model::Code, Model::Text];

    /// El modelo de un archivo: código o configuración → `Code`; lo demás → `Text`.
    pub fn of_path(path: &str) -> Self {
        if crate::chunk::is_code(&path.replace('\\', "/")) {
            Model::Code
        } else {
            Model::Text
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Model::Code => "code",
            Model::Text => "text",
        }
    }

    /// Carpeta del modelo, bajo `<home>/models/`.
    pub fn dir_name(self) -> &'static str {
        match self {
            Model::Code => "blink-code-16m",
            Model::Text => "blink-multilingual-64m",
        }
    }

    /// Similitud coseno desde la que un candidato cuenta como "alto": la punta de cada
    /// consulta (calibrada con `bench/blink` en el paso 01 de `unicorn-blink`).
    pub fn high(self) -> f32 {
        match self {
            Model::Code => 0.5,
            Model::Text => 0.45,
        }
    }

    /// Tokens por texto: los candidatos de código son cortos; un bloque de una página puede
    /// ser un párrafo entero.
    fn max_tokens(self) -> usize {
        match self {
            Model::Code => 256,
            Model::Text => 512,
        }
    }
}

#[derive(Default, Debug)]
pub struct NeuralOptions {
    /// Ordena solo por similitud (evaluación).
    pub semantic_only: bool,
    /// Sin motor semántico (consultas de identificadores o regex, o la línea de base de `eval`).
    pub lexical_only: bool,
    /// Texto que se vectoriza como consulta; por defecto, el de la consulta léxica.
    pub semantic_query: Option<String>,
    /// Candidatos de similitud alta que se buscan: si la primera ventana no los da, se vectoriza
    /// la siguiente, hasta [`MAX_WINDOWS`]. `None` = una sola ventana.
    pub fill: Option<usize>,
}

/// `~/.unicorn`: la carpeta padre de `bin/`, donde está el binario.
pub fn installation_home() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bin = exe.parent()?;
    (bin.file_name()? == "bin")
        .then(|| bin.parent().map(Path::to_path_buf))
        .flatten()
}

/// `config.toml` del instalador (opcional): ajustes del motor semántico.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub semantic_candidates: usize,
    pub semantic_timeout_s: f64,
    pub engine_idle_minutes: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            semantic_candidates: DEFAULT_CANDIDATES,
            semantic_timeout_s: DEFAULT_TIMEOUT_S,
            engine_idle_minutes: DEFAULT_IDLE_MINUTES,
        }
    }
}

impl Config {
    /// `<home>/config.toml`; sin él, los valores por defecto.
    pub fn load() -> Result<Self> {
        let Some(path) = installation_home().map(|h| h.join("config.toml")) else {
            return Ok(Self::default());
        };
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        Self::parse(&std::fs::read_to_string(&path)?)
            .with_context(|| format!("configuración inválida en {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let cfg: Self = toml::from_str(text)?;
        if cfg.semantic_candidates == 0
            || cfg.semantic_timeout_s.is_nan()
            || cfg.semantic_timeout_s <= 0.0
        {
            bail!("semantic_candidates y semantic_timeout_s deben ser mayores que 0");
        }
        if cfg.engine_idle_minutes > MAX_IDLE_MINUTES {
            bail!("engine_idle_minutes va de 0 (sin daemon) a {MAX_IDLE_MINUTES}");
        }
        Ok(cfg)
    }

    /// Cuánto vive el daemon sin uso; `None` = sin daemon.
    pub fn engine_idle(&self) -> Option<Duration> {
        (self.engine_idle_minutes > 0).then(|| Duration::from_secs(self.engine_idle_minutes * 60))
    }

    fn timeout(&self) -> Duration {
        Duration::try_from_secs_f64(self.semantic_timeout_s).unwrap_or(Duration::from_secs(15))
    }
}

/// Carpeta instalada de `model`: `<home>/models/<dir_name>`.
fn model_dir(model: Model) -> Result<PathBuf> {
    const INSTALL: &str = "ejecuta el instalador";
    let Some(home) = installation_home() else {
        bail!("falta el modelo {} ({INSTALL})", model.dir_name());
    };
    let dir = home.join("models").join(model.dir_name());
    if !dir.join(WEIGHTS).is_file() {
        bail!("falta el modelo en {}; {INSTALL}", dir.display());
    }
    Ok(dir)
}

/// Línea `SEMANTIC: blink …` de `unicorn admin status`.
pub fn semantic_status() -> String {
    if let Err(e) = Config::load() {
        return format!("SEMANTIC: blink (config inválida: {e:#})\n");
    }
    let parts: Vec<String> = Model::ALL
        .iter()
        .map(|&m| match model_dir(m) {
            Ok(dir) => format!("{} ({})", m.name(), dir.display()),
            Err(e) => format!("{} missing ({e:#})", m.name()),
        })
        .collect();
    format!("SEMANTIC: blink {}\n", parts.join(", "))
}

/// Dónde vive la caché de vectores: junto al índice (`.unicorn/`), o en el
/// `.unicorn/` de la ruta buscada si no hay índice. Garantiza `.gitignore`.
pub fn cache_path(q: &Query) -> Result<PathBuf> {
    Ok(crate::index::state_dir(q)?.join(semantic::CACHE_FILE))
}

/// Un modelo Blink cargado en este proceso.
pub(crate) struct Blink {
    model: StaticModel,
    id: Vec<u8>,
    dim: usize,
    max_tokens: usize,
}

impl Blink {
    pub(crate) fn load(model: Model) -> Result<Self> {
        let dir = model_dir(model)?;
        let weights = dir.join(WEIGHTS);
        let meta =
            std::fs::metadata(&weights).with_context(|| format!("falta {}", weights.display()))?;
        let modified = meta
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        // el id cambia si cambia el archivo: la caché nunca mezcla vectores de dos versiones
        let id = format!("blink|{}|{}|{modified}", model.dir_name(), meta.len());
        let read = |name: &str| {
            std::fs::read(dir.join(name))
                .with_context(|| format!("falta {name} en {}", dir.display()))
        };
        let tokenizer = without_added_words(&read("tokenizer.json")?)?;
        let loaded = StaticModel::from_bytes(tokenizer, read(WEIGHTS)?, read("config.json")?, None)
            .map_err(|e| anyhow::anyhow!("no se pudo cargar {}: {e:#}", dir.display()))?;
        let dim = loaded.encode_single("a").len();
        Ok(Self {
            model: loaded,
            id: xxh3_128(id.as_bytes()).to_le_bytes().to_vec(),
            dim,
            max_tokens: model.max_tokens(),
        })
    }
}

/// El `tokenizer.json` sin los tokens agregados que no son especiales. En
/// `blink-multilingual-64M` son ~30.000 palabras chinas y japonesas que el tokenizador busca
/// con un autómata: armarlo cuesta ~3,5 s en cada carga (medido en `unicorn-blink`, paso 01),
/// contra ~0,2 s del resto. Sin ellas, ese texto se parte por carácter (como hace BERT con el
/// CJK) y los demás idiomas no cambian: ninguna es ASCII ni latina.
fn without_added_words(tokenizer: &[u8]) -> Result<Vec<u8>> {
    let mut json: serde_json::Value =
        serde_json::from_slice(tokenizer).context("tokenizer.json inválido")?;
    if let Some(added) = json
        .get_mut("added_tokens")
        .and_then(serde_json::Value::as_array_mut)
    {
        added.retain(|t| t.get("special").and_then(serde_json::Value::as_bool) == Some(true));
    }
    Ok(serde_json::to_vec(&json)?)
}

impl EmbedEngine for Blink {
    fn model_id(&self) -> Vec<u8> {
        self.id.clone()
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn embed_query(&self, query: &str) -> Result<Vec<f32>> {
        Ok(self.model.encode_single(query))
    }
    /// Estático y casi instantáneo: no consulta el tope de tiempo.
    fn embed_documents(&self, texts: &[String], _: Instant) -> Result<Vec<Vec<f32>>> {
        Ok(self
            .model
            .encode_with_args(texts, Some(self.max_tokens), BATCH))
    }
}

/// `unicorn engine`: el daemon de esta instalación, con los modelos cargados en este proceso.
/// Termina enseguida si el daemon está apagado (`engine_idle_minutes = 0`) o ya hay uno vivo.
pub fn run_daemon() -> Result<()> {
    let Some(idle) = Config::load()?.engine_idle() else {
        return Ok(());
    };
    let home = installation_home().context("unicorn engine corre desde <home>/bin")?;
    crate::engine::serve(
        &crate::engine::Endpoint::of(&home),
        idle,
        &crate::engine::build_id(),
        |m| Ok(std::sync::Arc::new(Blink::load(m)?) as crate::engine::SharedEngine),
    )?;
    // ya sin pedidos: buen momento para integrar los eventos de la memoria de archivos, fuera
    // del camino de cualquier consulta
    let budget = crate::config::Config::load(&home)
        .map(|c| c.memory.relations_mb)
        .unwrap_or_default();
    if budget > 0 {
        let _ = crate::memory::integrate_pending(budget);
    }
    Ok(())
}

/// `unicorn engine --stop`: cierra el daemon de esta instalación (lo usa el instalador).
pub fn stop_daemon() -> bool {
    installation_home().is_some_and(|home| crate::engine::stop(&crate::engine::Endpoint::of(&home)))
}

/// Línea `ENGINE:` de `unicorn admin status`.
pub fn engine_status() -> String {
    match (
        Config::load().ok().and_then(|c| c.engine_idle()),
        installation_home(),
    ) {
        (None, _) => "ENGINE: off (engine_idle_minutes = 0)\n".into(),
        (_, None) => "ENGINE: stopped (not installed)\n".into(),
        (Some(_), Some(home)) => match crate::engine::status(&crate::engine::Endpoint::of(&home)) {
            Some(s) => format!(
                "ENGINE: running (pid {}, models: {}, closes in {} s)\n",
                s.pid,
                if s.models.is_empty() {
                    "none".into()
                } else {
                    s.models.join(", ")
                },
                s.closes_in
            ),
            None => "ENGINE: stopped\n".into(),
        },
    }
}

/// Carga perezosa: cada modelo se carga la primera vez que se pide, y solo si se pide.
pub(crate) struct Engines<'a> {
    load: Box<dyn Fn(Model) -> Result<Box<dyn EmbedEngine>> + 'a>,
    loaded: HashMap<Model, Result<Box<dyn EmbedEngine>, String>>,
}

impl<'a> Engines<'a> {
    pub(crate) fn new(load: impl Fn(Model) -> Result<Box<dyn EmbedEngine>> + 'a) -> Self {
        Self {
            load: Box::new(load),
            loaded: HashMap::new(),
        }
    }

    /// Los modelos instalados: del daemon si está activo (`engine_idle_minutes` > 0), y si no
    /// responde, cargados en este proceso. El resultado es el mismo por las dos vías.
    pub(crate) fn installed(cfg: &Config) -> Engines<'static> {
        let daemon = cfg.engine_idle().zip(installation_home());
        Engines::new(move |m| {
            if let Some((_, home)) = &daemon {
                let endpoint = crate::engine::Endpoint::of(home);
                let build = crate::engine::build_id();
                if let Ok(remote) = crate::engine::Remote::connect(
                    &endpoint,
                    m,
                    &build,
                    crate::engine::spawn_daemon,
                    DAEMON_START,
                ) {
                    return Ok(Box::new(remote) as Box<dyn EmbedEngine>);
                }
            }
            Ok(Box::new(Blink::load(m)?) as Box<dyn EmbedEngine>)
        })
    }

    fn get(&mut self, model: Model) -> Result<&dyn EmbedEngine, String> {
        let load = &self.load;
        self.loaded
            .entry(model)
            .or_insert_with(|| load(model).map_err(|e| format!("{e:#}")))
            .as_ref()
            .map(|e| e.as_ref())
            .map_err(Clone::clone)
    }
}

/// Similitud de cada texto con `query` según `model`; `None` si falta el modelo o venció el
/// tope. La usan el orden de los resultados web y la calibración (`Model::Text`).
pub fn similarities(model: Model, query: &str, texts: &[String]) -> Option<Vec<Option<f32>>> {
    embed(model, query, texts).map(|e| e.similarity)
}

/// Similitud con la consulta y vector (de norma 1) de cada texto.
#[derive(Debug, Clone, Default)]
pub struct Embedded {
    /// `None` en todos si la consulta está vacía.
    pub similarity: Vec<Option<f32>>,
    pub vectors: Vec<Option<Vec<f32>>>,
}

/// Vectores y similitud con `query` de cada texto según `model` (la reducción de páginas los
/// usa para TextRank, temas y repetidos). `None` si falta el modelo o venció el tope.
pub fn embed(model: Model, query: &str, texts: &[String]) -> Option<Embedded> {
    let cfg = Config::load().ok()?;
    let deadline = Instant::now() + cfg.timeout();
    let cache_file = crate::index::temp_state_dir().join(semantic::CACHE_FILE);
    let mut cache = VectorCache::open(&cache_file).ok()?;
    let mut engines = Engines::installed(&cfg);
    let engine = engines.get(model).ok()?;
    let scored = semantic::score_texts(engine, &mut cache, query, texts, deadline).ok()?;
    (!scored.timed_out).then_some(Embedded {
        similarity: scored.scores,
        vectors: scored.vectors,
    })
}

/// Similitud de cada candidato con `query`, cada uno con el modelo de su tipo (calibración:
/// `unicorn admin similar`). `None` en la similitud si falta su modelo.
pub fn candidate_similarities(query: &str, candidates: &[Candidate]) -> Vec<(Model, Option<f32>)> {
    let models: Vec<Model> = candidates
        .iter()
        .map(|c| Model::of_path(c.origin.path()))
        .collect();
    let mut out: Vec<(Model, Option<f32>)> = models.iter().map(|&m| (m, None)).collect();
    for model in Model::ALL {
        let idx: Vec<usize> = (0..candidates.len())
            .filter(|&i| models[i] == model)
            .collect();
        if idx.is_empty() {
            continue;
        }
        let texts: Vec<String> = idx
            .iter()
            .map(|&i| semantic::candidate_text(&candidates[i]))
            .collect();
        if let Some(sims) = similarities(model, query, &texts) {
            for (&i, s) in idx.iter().zip(sims) {
                out[i].1 = s;
            }
        }
    }
    out
}

/// Recuperación léxica reordenada por Blink. Sin modelo: el léxico, con el aviso `SEMANTIC:`
/// (o error si la evaluación pidió solo similitud).
pub fn retrieve(q: &Query, options: &NeuralOptions) -> Result<Retrieved> {
    let cfg = Config::load()?;
    let semantic_only = options.semantic_only;
    let mut lexical = q.clone();
    if semantic_only {
        // Los candidatos salen de la vía de texto; el modelo solo los reordena.
        lexical.mode = Some(crate::Mode::Text);
    }
    let mut result = crate::retrieve(&lexical)?;
    if options.lexical_only || (!semantic_only && result.route != Route::Text) {
        return Ok(result);
    }
    let query = options.semantic_query.as_deref().unwrap_or(&q.text);
    let deadline = Instant::now() + cfg.timeout();
    let mut engines = Engines::installed(&cfg);
    let mut enrich = |result: &mut Retrieved| -> Result<()> {
        let mut cache = VectorCache::open(&cache_path(q)?)?;
        apply_embeddings(
            result,
            query,
            &mut engines,
            &mut cache,
            cfg.semantic_candidates,
            options.fill,
            semantic_only,
            deadline,
        )
    };
    if let Err(e) = enrich(&mut result) {
        if semantic_only {
            return Err(e);
        }
        result.warnings.push(format!("SEMANTIC: {e:#}"));
    }
    if semantic_only && !result.ranked.is_empty() && result.route != Route::Semantic {
        bail!("{}", result.warnings.join("; "));
    }
    Ok(result)
}

/// RRF entre el ranking léxico y el semántico (mismo peso).
pub(crate) fn merge(lexical: Vec<Ranked>, semantic: Vec<Ranked>) -> Vec<Ranked> {
    use std::collections::HashSet;
    let mut rows: Vec<Ranked> = Vec::new();
    let mut ids = HashMap::new();
    let mut signals = Vec::new();
    for list in [lexical, semantic] {
        let mut ranking = Vec::new();
        let mut seen = HashSet::new();
        for row in list {
            let id = *ids.entry(key(&row)).or_insert_with(|| {
                rows.push(row);
                rows.len() - 1
            });
            if seen.insert(id) {
                ranking.push(id);
            }
        }
        signals.push(fuse::Signal {
            ranking,
            weight: 1.0,
        });
    }
    let scores = fuse::rrf(rows.len(), &signals);
    let best = scores.iter().copied().fold(0.0_f32, f32::max);
    let mut ranked: Vec<_> = rows.into_iter().zip(scores).collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked
        .into_iter()
        .take(crate::retrieve::MAX_CANDIDATES)
        .map(|(mut row, score)| {
            // Preserve the absolute relevance scale while carrying RRF into MMR.
            row.score = (row.score + score / best) * 0.5;
            row.relevance = Relevance::from_score(row.score);
            row
        })
        .collect()
}

fn key(row: &Ranked) -> (String, u32, u32) {
    let c = &row.candidate;
    (c.origin.path().to_owned(), c.start_line(), c.end_line())
}

pub(crate) fn set_score(row: &mut Ranked, score: f32) {
    row.score = score;
    row.relevance = Relevance::from_score(score);
}

/// Un candidato medido: su fila (con la similitud como puntaje) y el modelo que la dio.
struct Measured {
    row: Ranked,
    model: Model,
}

/// Reordena los `k` mejores candidatos léxicos por similitud (cada uno con el modelo de su tipo)
/// y los fusiona con el ranking léxico (o, con `semantic_only`, los ordena solo por similitud).
/// Si vence `deadline` en la primera ventana deja el léxico con el aviso `SEMANTIC: timeout`.
/// Si falta un modelo, su grupo queda léxico y se avisa `SEMANTIC: …`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_embeddings(
    result: &mut Retrieved,
    query: &str,
    engines: &mut Engines,
    cache: &mut VectorCache,
    k: usize,
    fill: Option<usize>,
    semantic_only: bool,
    deadline: Instant,
) -> Result<()> {
    if result.ranked.is_empty() || k == 0 {
        return Ok(());
    }
    let Some((hits, missing)) =
        measure_windows(&result.ranked, query, engines, cache, k, fill, deadline)?
    else {
        result.warnings.push("SEMANTIC: timeout".into());
        return Ok(());
    };
    for e in missing {
        result.warnings.push(format!("SEMANTIC: {e}"));
    }
    if hits.is_empty() {
        return Ok(());
    }
    rank_measured(result, hits, semantic_only);
    Ok(())
}

/// Mide por similitud los candidatos en ventanas de `k`. Devuelve lo medido y los modelos que
/// faltan, o `None` si vence `deadline` antes de terminar la primera ventana.
fn measure_windows(
    ranked: &[Ranked],
    query: &str,
    engines: &mut Engines,
    cache: &mut VectorCache,
    k: usize,
    fill: Option<usize>,
    deadline: Instant,
) -> Result<Option<(Vec<Measured>, Vec<String>)>> {
    // ventanas de `k`: la siguiente solo si todavía faltan candidatos de similitud alta
    let windows = if fill.is_some() { MAX_WINDOWS } else { 1 };
    let mut hits: Vec<Measured> = vec![];
    let mut missing: Vec<String> = vec![];
    let mut done = 0;
    for window in 0..windows {
        let end = ranked.len().min(done + k);
        if done >= end {
            break;
        }
        let rows = &ranked[done..end];
        // el modelo de cada fila una vez por ventana, no una vez por modelo
        let row_models: Vec<Model> = rows
            .iter()
            .map(|r| Model::of_path(r.candidate.origin.path()))
            .collect();
        let mut timed_out = false;
        for model in Model::ALL {
            let group: Vec<&Ranked> = rows
                .iter()
                .zip(&row_models)
                .filter(|(_, m)| **m == model)
                .map(|(r, _)| r)
                .collect();
            if group.is_empty() {
                continue;
            }
            let engine = match engines.get(model) {
                Ok(e) => e,
                Err(e) => {
                    if !missing.contains(&e) {
                        missing.push(e);
                    }
                    continue;
                }
            };
            let texts: Vec<String> = group
                .iter()
                .map(|r| semantic::candidate_text(&r.candidate))
                .collect();
            let scored = semantic::score_texts(engine, cache, query, &texts, deadline)?;
            if scored.timed_out {
                timed_out = true;
                break;
            }
            hits.extend(group.iter().zip(&scored.scores).filter_map(|(row, score)| {
                let mut row = (*row).clone();
                set_score(&mut row, (*score)?.clamp(0.0, 1.0));
                Some(Measured { row, model })
            }));
        }
        if timed_out {
            // la primera ventana sin terminar: queda el léxico; después, lo ya medido
            if window == 0 {
                return Ok(None);
            }
            break;
        }
        done = end;
        let high = hits
            .iter()
            .filter(|m| m.row.score >= m.model.high())
            .count();
        if fill.is_none_or(|want| high >= want) || Instant::now() >= deadline {
            break;
        }
    }
    Ok(Some((hits, missing)))
}

/// Ordena lo medido (solo por similitud o fusionado con el léxico) y actualiza el resumen.
fn rank_measured(result: &mut Retrieved, hits: Vec<Measured>, semantic_only: bool) {
    result.similar = hits
        .iter()
        .filter(|m| m.row.score >= m.model.high())
        .map(|m| key(&m.row))
        .collect();
    let ordered = by_similarity(hits);
    if semantic_only {
        result.route = Route::Semantic;
        result.ranked = ordered;
    } else {
        result.route = Route::Hybrid;
        result.ranked = merge(std::mem::take(&mut result.ranked), ordered);
    }
    result.files_found = result.files_found.max(
        result
            .ranked
            .iter()
            .map(|r| r.candidate.origin.path())
            .collect::<std::collections::HashSet<_>>()
            .len(),
    );
    result.low_confidence = result
        .ranked
        .first()
        .is_none_or(|r| r.score < crate::MEDIUM_SCORE);
}

/// Orden semántico: por similitud calibrada, la de cada candidato dividida por el umbral
/// "alto" de su modelo (1 = alto en los dos). Los cosenos crudos de dos modelos no se comparan;
/// RRF entre grupos se probó y se descartó: el mejor de un grupo chico y flojo (un README entre
/// fragmentos de código) quedaba a la par del mejor del otro (`bench/blink`, c02).
fn by_similarity(hits: Vec<Measured>) -> Vec<Ranked> {
    let mut order: Vec<(f32, Ranked)> = hits
        .into_iter()
        .map(|m| (m.row.score / m.model.high(), m.row))
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    order.into_iter().map(|(_, row)| row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Origin;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn row(path: &str, score: f32) -> Ranked {
        Ranked {
            candidate: Candidate {
                origin: Origin::local(path, 1, 5),
                content: format!("content of {path}"),
                symbol: None,
                kind: None,
                matches: vec![],
                signature: None,
                name_match: false,
                decl_line: 1,
                members: vec![],
            },
            score,
            relevance: Relevance::from_score(score),
            present: vec![],
            boost: 0.0,
        }
    }

    fn retrieved(paths: &[&str]) -> Retrieved {
        Retrieved {
            ranked: paths.iter().map(|p| row(p, 0.8)).collect(),
            ..Retrieved::default()
        }
    }

    fn paths(r: &Retrieved) -> Vec<&str> {
        r.ranked.iter().map(|r| r.candidate.origin.path()).collect()
    }

    /// Motor falso: los textos que empiezan con `z` se parecen a la consulta. Anota cada lote
    /// con su modelo y puede tardar por texto.
    struct Fake {
        model: Model,
        sleep: Duration,
        log: Rc<RefCell<Vec<(Model, String)>>>,
    }

    impl EmbedEngine for Fake {
        fn model_id(&self) -> Vec<u8> {
            self.model.name().as_bytes().to_vec()
        }
        fn dim(&self) -> usize {
            2
        }
        fn embed_query(&self, _: &str) -> Result<Vec<f32>> {
            Ok(vec![1.0, 0.0])
        }
        fn embed_documents(&self, texts: &[String], deadline: Instant) -> Result<Vec<Vec<f32>>> {
            let mut out = Vec::new();
            for t in texts {
                if Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(self.sleep);
                self.log.borrow_mut().push((self.model, t.clone()));
                let file = t.rsplit('/').next().unwrap_or(t);
                let angle = if file.starts_with('z') { 0.1_f32 } else { 1.2 };
                out.push(vec![angle.cos(), angle.sin()]);
            }
            Ok(out)
        }
    }

    type Log = Rc<RefCell<Vec<(Model, String)>>>;

    /// Motores falsos; `without` simula un modelo que no está instalado.
    fn engines(sleep: Duration, without: Option<Model>) -> (Engines<'static>, Log) {
        let log: Log = Rc::default();
        let shared = log.clone();
        let engines = Engines::new(move |model| {
            if Some(model) == without {
                bail!("falta el modelo {}", model.name());
            }
            Ok(Box::new(Fake {
                model,
                sleep,
                log: shared.clone(),
            }) as Box<dyn EmbedEngine>)
        });
        (engines, log)
    }

    fn cache() -> VectorCache {
        VectorCache::open(Path::new(":memory:")).unwrap()
    }

    fn far() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    fn apply(
        result: &mut Retrieved,
        engines: &mut Engines,
        k: usize,
        fill: Option<usize>,
        semantic_only: bool,
        deadline: Instant,
    ) {
        apply_embeddings(
            result,
            "q",
            engines,
            &mut cache(),
            k,
            fill,
            semantic_only,
            deadline,
        )
        .unwrap();
    }

    #[test]
    fn each_file_goes_to_the_model_of_its_kind() {
        assert_eq!(Model::of_path("src/a.rs"), Model::Code);
        assert_eq!(Model::of_path("Cargo.toml"), Model::Code);
        assert_eq!(Model::of_path("docs\\notes.md"), Model::Text);
        assert_eq!(Model::of_path("README"), Model::Text);
        let mut result = retrieved(&["src/a.rs", "docs/b.md", "src/z.rs"]);
        let (mut e, log) = engines(Duration::ZERO, None);
        apply(&mut result, &mut e, 30, None, false, far());
        let log = log.borrow();
        let model_of = |name: &str| log.iter().find(|(_, t)| t.starts_with(name)).unwrap().0;
        assert_eq!(model_of("src/a.rs"), Model::Code);
        assert_eq!(model_of("src/z.rs"), Model::Code);
        assert_eq!(model_of("docs/b.md"), Model::Text);
    }

    #[test]
    fn two_models_are_compared_by_their_calibrated_similarity() {
        // cada similitud se mide contra el umbral alto de su modelo
        let hits = vec![
            Measured {
                row: row("a.rs", 0.9),
                model: Model::Code,
            },
            Measured {
                row: row("b.rs", 0.8),
                model: Model::Code,
            },
            Measured {
                row: row("c.md", 0.3),
                model: Model::Text,
            },
        ];
        let order: Vec<String> = by_similarity(hits)
            .iter()
            .map(|r| r.candidate.origin.path().to_owned())
            .collect();
        let code_high = Model::Code.high();
        let text_high = Model::Text.high();
        assert_eq!(order[0], "a.rs");
        assert_eq!(order[1] == "b.rs", 0.8 / code_high > 0.3 / text_high);
    }

    #[test]
    fn a_missing_model_leaves_its_group_lexical_and_warns() {
        let mut result = retrieved(&["docs/a.md", "src/z.rs"]);
        let (mut e, log) = engines(Duration::ZERO, Some(Model::Text));
        apply(&mut result, &mut e, 30, None, false, far());
        assert!(log.borrow().iter().all(|(m, _)| *m == Model::Code));
        assert!(
            result
                .warnings
                .iter()
                .any(|w| w.contains("falta el modelo text"))
        );
        assert_eq!(result.route, Route::Hybrid);
        assert_eq!(result.ranked.len(), 2);
    }

    #[test]
    fn merge_fuses_both_rankings() {
        let lexical = vec![row("a.rs", 0.9), row("b.rs", 0.8), row("z.rs", 0.7)];
        let semantic = vec![row("z.rs", 0.9), row("a.rs", 0.5)];
        let merged = merge(lexical, semantic);
        let order: Vec<_> = merged.iter().map(|r| r.candidate.origin.path()).collect();
        // a.rs es 1.º y 2.º; z.rs 3.º y 1.º; b.rs solo está en el léxico
        assert_eq!(order, ["a.rs", "z.rs", "b.rs"]);
        assert!(merged.iter().all(|r| (0.0..=1.0).contains(&r.score)));
    }

    #[test]
    fn hybrid_reorders_top_k_and_marks_route() {
        let mut result = retrieved(&["a.rs", "b.rs", "z.rs"]);
        let (mut e, _) = engines(Duration::ZERO, None);
        apply(&mut result, &mut e, 30, None, false, far());
        assert_eq!(result.route, Route::Hybrid);
        // z.rs era 3.º en el léxico y 1.º por similitud: sube al 2.º puesto
        assert_eq!(paths(&result)[..2], ["a.rs", "z.rs"]);
        assert_eq!(result.ranked.len(), 3);
    }

    #[test]
    fn semantic_only_orders_by_similarity_and_limits_to_k() {
        let mut result = retrieved(&["a.rs", "b.rs", "z.rs"]);
        let (mut e, _) = engines(Duration::ZERO, None);
        apply(&mut result, &mut e, 2, None, true, far());
        assert_eq!(result.route, Route::Semantic);
        // z.rs quedó fuera de los K=2 candidatos: nunca se vectoriza
        assert_eq!(paths(&result).len(), 2);
        assert!(!paths(&result).contains(&"z.rs"));
    }

    fn windows(paths: &[&str], fill: Option<usize>) -> (usize, Retrieved) {
        let mut result = retrieved(paths);
        let (mut e, log) = engines(Duration::ZERO, None);
        apply(&mut result, &mut e, 2, fill, false, far());
        let calls = log.borrow().len().div_ceil(2);
        (calls, result)
    }

    #[test]
    fn windows_continue_until_enough_high_candidates() {
        // sin `fill`: una sola ventana, como siempre
        assert_eq!(windows(&["a.rs", "b.rs", "c.rs", "z.rs"], None).0, 1);
        // la primera ventana ya trae uno alto: no hace falta otra
        assert_eq!(windows(&["z.rs", "a.rs", "b.rs", "c.rs"], Some(1)).0, 1);
        // el alto está en la 2.ª ventana: se vectoriza y queda marcado como similar
        let (calls, r) = windows(&["a.rs", "b.rs", "z.rs", "c.rs"], Some(1));
        assert_eq!(calls, 2);
        assert_eq!(r.similar.len(), 1);
        assert_eq!(r.similar[0].0, "z.rs");
        // como máximo 3 ventanas: z.rs en el 7.º puesto nunca se mide
        let (calls, r) = windows(
            &["a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "f.rs", "z.rs"],
            Some(1),
        );
        assert_eq!(calls, MAX_WINDOWS);
        assert!(r.similar.is_empty());
    }

    #[test]
    fn timeout_returns_lexical_result_with_warning() {
        let mut result = retrieved(&["a.rs", "b.rs", "z.rs"]);
        let deadline = Instant::now() + Duration::from_millis(40);
        let (mut e, _) = engines(Duration::from_millis(30), None);
        apply(&mut result, &mut e, 30, None, false, deadline);
        assert_eq!(result.warnings, ["SEMANTIC: timeout"]);
        assert_eq!(paths(&result), ["a.rs", "b.rs", "z.rs"]);
        assert_eq!(result.route, Route::Text);
    }

    /// Los modelos reales, si están instalados en `~/.unicorn/models/`.
    fn real(model: Model) -> Option<Blink> {
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .ok()?;
        let dir = Path::new(&home)
            .join(".unicorn/models")
            .join(model.dir_name());
        dir.join(WEIGHTS).is_file().then(|| {
            let read = |name: &str| std::fs::read(dir.join(name)).unwrap();
            let tokenizer = without_added_words(&read("tokenizer.json")).unwrap();
            let loaded =
                StaticModel::from_bytes(tokenizer, read(WEIGHTS), read("config.json"), None)
                    .unwrap();
            Blink {
                dim: loaded.encode_single("a").len(),
                model: loaded,
                id: vec![],
                max_tokens: model.max_tokens(),
            }
        })
    }

    #[test]
    fn real_models_embed_when_installed() {
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
        if let Some(code) = real(Model::Code) {
            assert_eq!(code.dim(), 256);
            let docs = vec![
                "fn parse_config(path: &str)".to_string(),
                "struct Cat".to_string(),
            ];
            let vecs = code.embed_documents(&docs, far()).unwrap();
            let q = code.embed_query("parse configuration file").unwrap();
            assert!(dot(&q, &vecs[0]) > dot(&q, &vecs[1]));
        }
        if let Some(text) = real(Model::Text) {
            assert_eq!(text.dim(), 256);
            // multilingüe: una pregunta en español se parece al párrafo en inglés que responde
            let docs = vec![
                "Branch prediction guesses which way a branch will go before it is known, so the                  processor keeps the pipeline full."
                    .to_string(),
                "Pasta is cooked in boiling salted water until it is soft but still firm."
                    .to_string(),
            ];
            let vecs = text.embed_documents(&docs, far()).unwrap();
            let q = text
                .embed_query("predicción de saltos del procesador")
                .unwrap();
            assert!(dot(&q, &vecs[0]) > dot(&q, &vecs[1]));
        }
    }

    #[test]
    fn config_defaults_and_values() {
        let cfg = Config::parse("").unwrap();
        assert_eq!(cfg.semantic_candidates, 30);
        let cfg = Config::parse("semantic_candidates = 10\nsemantic_timeout_s = 5\n").unwrap();
        assert_eq!((cfg.semantic_candidates, cfg.semantic_timeout_s), (10, 5.0));
        assert!(Config::parse("semantic = \"qwen\"").is_err());
        assert!(Config::parse("semantic_candidates = 0").is_err());
        assert_eq!(cfg.engine_idle_minutes, DEFAULT_IDLE_MINUTES);
        let off = Config::parse("engine_idle_minutes = 0").unwrap();
        assert_eq!(off.engine_idle(), None);
        let ten = Config::parse("engine_idle_minutes = 10").unwrap();
        assert_eq!(ten.engine_idle(), Some(Duration::from_secs(600)));
        assert!(Config::parse("engine_idle_minutes = 11").is_err());
    }
}
