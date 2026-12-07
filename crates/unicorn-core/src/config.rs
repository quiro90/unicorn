//! `unicorn.toml`: topes de salida, ejecución de herramientas, strikes, web y memoria.
//!
//! Se lee de `<home de Unicorn>/unicorn.toml` (usuario) y `.unicorn/unicorn.toml` del
//! proyecto (el más cercano hacia arriba); el del proyecto gana campo a campo. Todo es
//! opcional: sin archivos valen los valores por defecto.
//!
//! ```toml
//! [output]
//! content_tokens = 700    # nivel 1: los mejores con contenido
//! total_tokens = 1000     # nivel 1 + nivel 2
//! max_candidates = 10     # resultados con contenido
//! related_tokens = 120    # anexo de definiciones que usa el código mostrado (0 = sin anexo)
//! related_max = 3         # definiciones del anexo `-- related:` (0 = sin anexo)
//! often_used_max = 3      # archivos de `-- often used with:` (0 = sin sugerencias)
//! massive_trigger = 9     # salida masiva: desde 9 × su tope normal (4 a 12)
//! massive_factor = 2.5    # techo de una salida masiva: 2,5 × su tope normal (2 a 4, de a 0,5)
//!
//! [search]
//! max_files = 300         # archivos de la salida que se rankean
//! test_weight = 0.6       # factor de los tests (1 = sin castigo)
//! noise_weight = 0.5      # factor de generados, vendorizados y lockfiles
//! docs_weight = 0.75      # factor de la documentación cuando el patrón pide código
//! omit_unrelated_from = 2 # archivos sin relación con `--words` desde los que se omiten
//! exclude = ["dist/**"]   # globs que nunca se muestran (relativos al directorio actual)
//!
//! [recall]
//! topics = 3
//! tokens = 600
//!
//! [semantic]              # solo en el archivo del usuario
//! candidates = 30         # candidatos léxicos por ventana que reordena Blink
//! timeout_secs = 15
//! idle_minutes = 2        # vida del daemon de embeddings (0 = sin daemon)
//!
//! [run]
//! max_lines = 15000       # líneas de la salida de la herramienta que se analizan
//! timeout_secs = 20
//!
//! [strikes]
//! empty = 2
//! weak = 3
//!
//! [memory]
//! relations_mb = 300    # tope de la memoria de archivos (entre 300 y 1024)
//! recent_secs = 120     # memoria corta: lo ya entregado a un agente baja al final (30 a 900)
//!
//! [sessions]            # memoria de sesiones; solo en el archivo del usuario
//! enabled = false
//! server = "~/.unicorn/llama/llama-server"
//! model = "~/.unicorn/models/gemma-4-E4B-it-Q5_K_M.gguf"
//! args = ["-ngl", "99", "-ub", "256"]   # los deja la calibración del Manager
//! budget_mb = 500       # tope de sessions.db (entre 300 y 3072)
//! max_blocks = 20       # por corrida
//! max_minutes = 30
//!
//! [web]
//! language = "es-AR"
//! candidates = 10
//! timeout_secs = 5
//! page_bytes = 1048576
//! content_tokens = 700   # texto de la página o de los extractos de la búsqueda sin API
//! footer_tokens = 50     # pie: lo omitido y los enlaces relacionados
//! top = 3                # búsqueda sin API: resultados con extracto
//! suggestions = 5        # búsqueda sin API: resultados en una línea
//! answer_tokens = 900    # respuesta de una API inteligente
//! answer_top = 1         # con respuesta de API: resultados con extracto
//! answer_suggestions = 4
//! answer_content_tokens = 300
//! ```
//!
//! El modelo y la URL de cada API van aparte, en `apis.toml` (ver `sources::apis`).
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::index::DIR_NAME;

pub const FILE: &str = "unicorn.toml";

const DEFAULT_LANGUAGE: &str = "en";

/// Topes de la salida de 2 niveles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Output {
    /// Tokens del nivel 1 (los mejores con contenido).
    pub content_tokens: usize,
    /// Tokens de toda la salida (nivel 1 + nivel 2 + línea final).
    pub total_tokens: usize,
    /// Resultados con contenido como máximo.
    pub max_candidates: usize,
    /// Tokens del anexo `-- related:` (definiciones que usa el código mostrado); 0 lo apaga.
    pub related_tokens: usize,
    /// Definiciones del anexo `-- related:` como máximo; 0 lo apaga.
    pub related_max: usize,
    /// Archivos de `-- often used with:` como máximo; 0 apaga la sugerencia.
    pub often_used_max: usize,
    /// Desde cuántas veces su tope normal una salida es masiva (ver [`massive_budget`]).
    pub massive_trigger: usize,
    /// Techo de una salida masiva, en veces su tope normal.
    pub massive_factor: f32,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            content_tokens: 700,
            total_tokens: 1000,
            max_candidates: 10,
            related_tokens: 120,
            related_max: 3,
            often_used_max: 3,
            massive_trigger: 9,
            massive_factor: 2.5,
        }
    }
}

/// Desde cuántas veces su tope una salida deja de entrar en él: por debajo, el tope normal.
const MASSIVE_FROM: f32 = 2.0;

impl Output {
    /// El techo para una salida cruda de `raw` tokens cuyo tope normal es `base`. Una salida
    /// enorme recortada al tope normal pierde demasiado; con este techo entra más de lo
    /// relevante. Es un techo, no una meta: quien lo usa entrega solo lo que vale la pena.
    ///
    /// Hasta 2 × `base` vale `base`; desde `massive_trigger` × `base`, `massive_factor` × `base`;
    /// en el medio crece en línea recta, para que una salida un poco más chica nunca reciba menos
    /// que una un poco más grande.
    pub fn massive_budget(&self, base: usize, raw: usize) -> usize {
        let (base_f, raw_f) = (base as f32, raw as f32);
        let from = base_f * MASSIVE_FROM;
        let trigger = base_f * (self.massive_trigger as f32).max(MASSIVE_FROM);
        let ceiling = base_f * self.massive_factor.max(1.0);
        if raw_f <= from {
            return base;
        }
        if raw_f >= trigger || trigger <= from {
            return ceiling.round() as usize;
        }
        let share = (raw_f - from) / (trigger - from);
        (base_f + (ceiling - base_f) * share).round() as usize
    }
}

/// Límites al ejecutar la herramienta real.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// Líneas de la salida de la herramienta que se analizan antes de ordenar; el resto se corta.
    /// 15.000 y no 5000: en una búsqueda enorme cuesta ~1 a 1,5 s más y compiten más archivos.
    pub max_lines: usize,
    pub timeout: Duration,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            max_lines: 15_000,
            timeout: Duration::from_secs(20),
        }
    }
}

/// Respuestas seguidas sin resultado que cortan la búsqueda (`STOP`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strikes {
    pub empty: u32,
    pub weak: u32,
}

impl Default for Strikes {
    fn default() -> Self {
        Self { empty: 2, weak: 3 }
    }
}

/// Memoria de archivos (`memory`): siempre activa; se eligen su tope y la ventana de la memoria
/// corta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    /// Tope de `memory/relations.db` en MB.
    pub relations_mb: u64,
    /// Segundos que se recuerda lo entregado a cada agente ([`crate::memory::recent`]).
    pub recent_secs: u64,
}

/// Rango permitido de `relations_mb`: menos no deja margen para repos grandes y más no hace
/// falta (el uso real es de pocos MB por proyecto).
pub const RELATIONS_MB: std::ops::RangeInclusive<u64> = 300..=1024;

impl Default for Memory {
    fn default() -> Self {
        Self {
            relations_mb: 300,
            recent_secs: 120,
        }
    }
}

/// Memoria de sesiones (`sessions`): opcional, la activa y la calibra el Manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sessions {
    pub enabled: bool,
    /// `llama-server` y el modelo GGUF que usa.
    pub server: Option<PathBuf>,
    pub model: Option<PathBuf>,
    /// Flags de `llama-server` (los que dejó la calibración o los que eligió la persona).
    pub args: Vec<String>,
    /// Tope de `memory/sessions.db` en MB.
    pub budget_mb: u64,
    /// Bloques y minutos como mucho por corrida: lo que no entra queda para la próxima.
    pub max_blocks: usize,
    pub max_minutes: u64,
}

/// Rango permitido de `sessions.budget_mb`.
pub const SESSIONS_MB: std::ops::RangeInclusive<u64> = 300..=3072;

impl Default for Sessions {
    fn default() -> Self {
        Self {
            enabled: false,
            server: None,
            model: None,
            args: vec![],
            budget_mb: 500,
            max_blocks: 20,
            max_minutes: 30,
        }
    }
}

/// Límites por fuente web.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebLimits {
    /// Candidatos máximos por fuente.
    pub candidates: usize,
    pub timeout: Duration,
    /// Tamaño máximo de una página descargada.
    pub page_bytes: usize,
    /// Tokens del texto que se entrega de una página (o de los extractos de una búsqueda).
    pub content_tokens: usize,
    /// Tokens del pie: lo omitido y los enlaces relacionados.
    pub footer_tokens: usize,
    /// Búsqueda sin respuesta de API: resultados con extracto y en una línea.
    pub top: usize,
    pub suggestions: usize,
    /// Tokens de la respuesta de una API inteligente.
    pub answer_tokens: usize,
    /// Con respuesta de API: resultados con extracto, en una línea y tokens de los extractos.
    pub answer_top: usize,
    pub answer_suggestions: usize,
    pub answer_content_tokens: usize,
}

impl Default for WebLimits {
    fn default() -> Self {
        Self {
            candidates: 10,
            timeout: Duration::from_secs(5),
            page_bytes: 1024 * 1024,
            content_tokens: 700,
            footer_tokens: 50,
            top: 3,
            suggestions: 5,
            answer_tokens: 900,
            answer_top: 1,
            answer_suggestions: 4,
            answer_content_tokens: 300,
        }
    }
}

/// Sección `[web]` resuelta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebConfig {
    /// Idioma/región (`es-AR`); por defecto el del sistema operativo.
    pub language: String,
    pub limits: WebLimits,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            language: DEFAULT_LANGUAGE.to_owned(),
            limits: WebLimits::default(),
        }
    }
}

/// Idioma de lo que lee la persona (`unicorn stats`): `es` o `en`; sin la clave, el del
/// sistema. Lo que lee la IA (skill, hook, salida de búsqueda) es siempre inglés.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ui {
    pub language: String,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            language: "en".to_owned(),
        }
    }
}

/// Ruido y alcance del ranking de la salida de una herramienta (`[search]`).
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    /// Archivos de la salida que se rankean; el resto queda en el orden de la herramienta.
    pub max_files: usize,
    /// Factores (1 = sin castigo) de los tests, del ruido y de los docs cuando se pide código.
    pub test_weight: f32,
    pub noise_weight: f32,
    pub docs_weight: f32,
    /// Desde cuántos archivos sin relación con `--words` se omiten (con menos, van al final).
    pub omit_unrelated_from: usize,
    /// Globs que nunca se muestran, relativos al directorio de la búsqueda.
    pub exclude: Vec<String>,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            max_files: crate::run::analyze::MAX_FILES,
            test_weight: crate::score::TEST_PENALTY,
            noise_weight: crate::score::NOISE_PENALTY,
            docs_weight: crate::run::analyze::DOCS_WHEN_CODE,
            omit_unrelated_from: crate::run::analyze::OMIT_FROM,
            exclude: vec![],
        }
    }
}

/// Globs de `[search] exclude` como mucho.
pub const MAX_EXCLUDE: usize = 50;

/// `unicorn recall`: temas y tokens de la respuesta (`[recall]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recall {
    pub topics: usize,
    pub tokens: usize,
}

impl Default for Recall {
    fn default() -> Self {
        Self {
            topics: crate::memory::sessions::recall::TOP,
            tokens: crate::memory::sessions::recall::MAX_TOKENS,
        }
    }
}

/// Motor semántico (`[semantic]`): solo en el archivo del usuario, porque el daemon es uno solo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Semantic {
    /// Candidatos léxicos por ventana que reordena Blink.
    pub candidates: usize,
    /// Tope de tiempo de la fase semántica.
    pub timeout: Duration,
    /// Minutos que el daemon sigue vivo sin uso; 0 = sin daemon.
    pub idle_minutes: u64,
}

impl Default for Semantic {
    fn default() -> Self {
        Self {
            candidates: crate::neural::DEFAULT_CANDIDATES,
            timeout: Duration::from_secs_f64(crate::neural::DEFAULT_TIMEOUT_S),
            idle_minutes: crate::neural::DEFAULT_IDLE_MINUTES,
        }
    }
}

impl Semantic {
    /// Cuánto vive el daemon sin uso; `None` = sin daemon.
    pub fn engine_idle(&self) -> Option<Duration> {
        (self.idle_minutes > 0).then(|| Duration::from_secs(self.idle_minutes * 60))
    }
}

/// Configuración resuelta de `unicorn.toml`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Config {
    pub output: Output,
    pub search: Search,
    pub recall: Recall,
    pub semantic: Semantic,
    pub run: Run,
    pub strikes: Strikes,
    pub web: WebConfig,
    pub ui: Ui,
    pub memory: Memory,
    pub sessions: Sessions,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutput {
    content_tokens: Option<usize>,
    total_tokens: Option<usize>,
    max_candidates: Option<usize>,
    related_tokens: Option<usize>,
    related_max: Option<usize>,
    often_used_max: Option<usize>,
    massive_trigger: Option<usize>,
    massive_factor: Option<f32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSearch {
    max_files: Option<usize>,
    test_weight: Option<f32>,
    noise_weight: Option<f32>,
    docs_weight: Option<f32>,
    omit_unrelated_from: Option<usize>,
    exclude: Option<Vec<String>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRecall {
    topics: Option<usize>,
    tokens: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSemantic {
    candidates: Option<usize>,
    timeout_secs: Option<f64>,
    idle_minutes: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRun {
    max_lines: Option<usize>,
    timeout_secs: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStrikes {
    empty: Option<u32>,
    weak: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWeb {
    language: Option<String>,
    candidates: Option<usize>,
    timeout_secs: Option<f64>,
    page_bytes: Option<usize>,
    content_tokens: Option<usize>,
    footer_tokens: Option<usize>,
    top: Option<usize>,
    suggestions: Option<usize>,
    answer_tokens: Option<usize>,
    answer_top: Option<usize>,
    answer_suggestions: Option<usize>,
    answer_content_tokens: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMemory {
    relations_mb: Option<u64>,
    recent_secs: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSessions {
    enabled: Option<bool>,
    server: Option<PathBuf>,
    model: Option<PathBuf>,
    args: Option<Vec<String>>,
    budget_mb: Option<u64>,
    max_blocks: Option<usize>,
    max_minutes: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUi {
    language: Option<String>,
}

/// Una capa del archivo (usuario o proyecto), antes de fusionar.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layer {
    #[serde(default)]
    output: RawOutput,
    #[serde(default)]
    search: RawSearch,
    #[serde(default)]
    recall: RawRecall,
    /// Solo en el archivo del usuario (ver [`Config::parse`]).
    semantic: Option<RawSemantic>,
    #[serde(default)]
    run: RawRun,
    #[serde(default)]
    strikes: RawStrikes,
    #[serde(default)]
    web: RawWeb,
    #[serde(default)]
    ui: RawUi,
    #[serde(default)]
    memory: RawMemory,
    /// Solo en el archivo del usuario (ver [`Config::parse`]).
    sessions: Option<RawSessions>,
}

impl Layer {
    /// Esta capa gana sobre `base`, campo a campo.
    fn over(self, base: Self) -> Self {
        Self {
            output: RawOutput {
                content_tokens: self.output.content_tokens.or(base.output.content_tokens),
                total_tokens: self.output.total_tokens.or(base.output.total_tokens),
                max_candidates: self.output.max_candidates.or(base.output.max_candidates),
                related_tokens: self.output.related_tokens.or(base.output.related_tokens),
                related_max: self.output.related_max.or(base.output.related_max),
                often_used_max: self.output.often_used_max.or(base.output.often_used_max),
                massive_trigger: self.output.massive_trigger.or(base.output.massive_trigger),
                massive_factor: self.output.massive_factor.or(base.output.massive_factor),
            },
            search: RawSearch {
                max_files: self.search.max_files.or(base.search.max_files),
                test_weight: self.search.test_weight.or(base.search.test_weight),
                noise_weight: self.search.noise_weight.or(base.search.noise_weight),
                docs_weight: self.search.docs_weight.or(base.search.docs_weight),
                omit_unrelated_from: self
                    .search
                    .omit_unrelated_from
                    .or(base.search.omit_unrelated_from),
                exclude: self.search.exclude.or(base.search.exclude),
            },
            recall: RawRecall {
                topics: self.recall.topics.or(base.recall.topics),
                tokens: self.recall.tokens.or(base.recall.tokens),
            },
            semantic: self.semantic.or(base.semantic),
            run: RawRun {
                max_lines: self.run.max_lines.or(base.run.max_lines),
                timeout_secs: self.run.timeout_secs.or(base.run.timeout_secs),
            },
            strikes: RawStrikes {
                empty: self.strikes.empty.or(base.strikes.empty),
                weak: self.strikes.weak.or(base.strikes.weak),
            },
            memory: RawMemory {
                relations_mb: self.memory.relations_mb.or(base.memory.relations_mb),
                recent_secs: self.memory.recent_secs.or(base.memory.recent_secs),
            },
            web: RawWeb {
                language: self.web.language.or(base.web.language),
                candidates: self.web.candidates.or(base.web.candidates),
                timeout_secs: self.web.timeout_secs.or(base.web.timeout_secs),
                page_bytes: self.web.page_bytes.or(base.web.page_bytes),
                content_tokens: self.web.content_tokens.or(base.web.content_tokens),
                footer_tokens: self.web.footer_tokens.or(base.web.footer_tokens),
                top: self.web.top.or(base.web.top),
                suggestions: self.web.suggestions.or(base.web.suggestions),
                answer_tokens: self.web.answer_tokens.or(base.web.answer_tokens),
                answer_top: self.web.answer_top.or(base.web.answer_top),
                answer_suggestions: self.web.answer_suggestions.or(base.web.answer_suggestions),
                answer_content_tokens: self
                    .web
                    .answer_content_tokens
                    .or(base.web.answer_content_tokens),
            },
            ui: RawUi {
                language: self.ui.language.or(base.ui.language),
            },
            sessions: self.sessions.or(base.sessions),
        }
    }
}

fn sessions(raw: RawSessions, d: Sessions) -> Sessions {
    Sessions {
        enabled: raw.enabled.unwrap_or(d.enabled),
        server: raw.server.or(d.server),
        model: raw.model.or(d.model),
        args: raw.args.unwrap_or(d.args),
        budget_mb: raw.budget_mb.unwrap_or(d.budget_mb),
        max_blocks: raw.max_blocks.unwrap_or(d.max_blocks),
        max_minutes: raw.max_minutes.unwrap_or(d.max_minutes),
    }
}

fn search(raw: RawSearch, d: Search) -> Search {
    Search {
        max_files: raw.max_files.unwrap_or(d.max_files),
        test_weight: raw.test_weight.unwrap_or(d.test_weight),
        noise_weight: raw.noise_weight.unwrap_or(d.noise_weight),
        docs_weight: raw.docs_weight.unwrap_or(d.docs_weight),
        omit_unrelated_from: raw.omit_unrelated_from.unwrap_or(d.omit_unrelated_from),
        exclude: raw.exclude.unwrap_or(d.exclude),
    }
}

fn semantic(raw: RawSemantic, d: Semantic) -> Result<Semantic> {
    Ok(Semantic {
        candidates: raw.candidates.unwrap_or(d.candidates),
        timeout: secs(raw.timeout_secs, d.timeout, "semantic.timeout_secs")?,
        idle_minutes: raw.idle_minutes.unwrap_or(d.idle_minutes),
    })
}

fn secs(value: Option<f64>, default: Duration, field: &str) -> Result<Duration> {
    match value {
        None => Ok(default),
        Some(s) if s.is_finite() && s > 0.0 => Ok(Duration::from_secs_f64(s)),
        Some(_) => bail!("{field} debe ser mayor que 0"),
    }
}

impl Config {
    /// Fusiona usuario y proyecto (el texto de cada `unicorn.toml`, si existe). `locale` es el
    /// idioma del sistema, que vale cuando ningún archivo fija `web.language`.
    pub fn parse(
        user: Option<&str>,
        project: Option<&str>,
        locale: Option<String>,
    ) -> Result<Self> {
        let layer = |text: Option<&str>, who: &str| -> Result<Layer> {
            text.map_or_else(
                || Ok(Layer::default()),
                |t| toml::from_str(t).with_context(|| format!("{FILE} {who} inválido")),
            )
        };
        let project = layer(project, "del proyecto")?;
        // `[sessions]` lanza un programa con sus flags: un repo clonado no puede elegirlo
        if project.sessions.is_some() {
            bail!("[sessions] solo vale en el {FILE} del usuario");
        }
        // el daemon de embeddings es uno para todos los proyectos
        if project.semantic.is_some() {
            bail!("[semantic] solo vale en el {FILE} del usuario");
        }
        let raw = project.over(layer(user, "del usuario")?);
        let d = Config::default();
        // lo escribe el instalador; sin la clave, el idioma del sistema (es o en)
        let ui = Ui {
            language: raw
                .ui
                .language
                .unwrap_or_else(|| ui_language(locale.as_deref()).to_owned()),
        };
        let cfg = Config {
            ui,
            output: Output {
                content_tokens: raw.output.content_tokens.unwrap_or(d.output.content_tokens),
                total_tokens: raw.output.total_tokens.unwrap_or(d.output.total_tokens),
                max_candidates: raw.output.max_candidates.unwrap_or(d.output.max_candidates),
                related_tokens: raw.output.related_tokens.unwrap_or(d.output.related_tokens),
                related_max: raw.output.related_max.unwrap_or(d.output.related_max),
                often_used_max: raw.output.often_used_max.unwrap_or(d.output.often_used_max),
                massive_trigger: raw
                    .output
                    .massive_trigger
                    .unwrap_or(d.output.massive_trigger),
                massive_factor: raw.output.massive_factor.unwrap_or(d.output.massive_factor),
            },
            search: search(raw.search, d.search),
            recall: Recall {
                topics: raw.recall.topics.unwrap_or(d.recall.topics),
                tokens: raw.recall.tokens.unwrap_or(d.recall.tokens),
            },
            semantic: semantic(raw.semantic.unwrap_or_default(), d.semantic)?,
            run: Run {
                max_lines: raw.run.max_lines.unwrap_or(d.run.max_lines),
                timeout: secs(raw.run.timeout_secs, d.run.timeout, "run.timeout_secs")?,
            },
            strikes: Strikes {
                empty: raw.strikes.empty.unwrap_or(d.strikes.empty),
                weak: raw.strikes.weak.unwrap_or(d.strikes.weak),
            },
            memory: Memory {
                relations_mb: raw.memory.relations_mb.unwrap_or(d.memory.relations_mb),
                recent_secs: raw.memory.recent_secs.unwrap_or(d.memory.recent_secs),
            },
            sessions: sessions(raw.sessions.unwrap_or_default(), d.sessions),
            web: WebConfig {
                language: raw
                    .web
                    .language
                    .or(locale)
                    .unwrap_or_else(|| DEFAULT_LANGUAGE.to_owned()),
                limits: WebLimits {
                    candidates: raw.web.candidates.unwrap_or(d.web.limits.candidates),
                    timeout: secs(
                        raw.web.timeout_secs,
                        d.web.limits.timeout,
                        "web.timeout_secs",
                    )?,
                    page_bytes: raw.web.page_bytes.unwrap_or(d.web.limits.page_bytes),
                    content_tokens: raw
                        .web
                        .content_tokens
                        .unwrap_or(d.web.limits.content_tokens),
                    footer_tokens: raw.web.footer_tokens.unwrap_or(d.web.limits.footer_tokens),
                    top: raw.web.top.unwrap_or(d.web.limits.top),
                    suggestions: raw.web.suggestions.unwrap_or(d.web.limits.suggestions),
                    answer_tokens: raw.web.answer_tokens.unwrap_or(d.web.limits.answer_tokens),
                    answer_top: raw.web.answer_top.unwrap_or(d.web.limits.answer_top),
                    answer_suggestions: raw
                        .web
                        .answer_suggestions
                        .unwrap_or(d.web.limits.answer_suggestions),
                    answer_content_tokens: raw
                        .web
                        .answer_content_tokens
                        .unwrap_or(d.web.limits.answer_content_tokens),
                },
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        for (key, value) in self.numbers() {
            let b = bound(key).with_context(|| format!("{key} no tiene rango"))?;
            if !(b.min..=b.max).contains(&value) {
                bail!(
                    "{key} debe estar entre {} y {}",
                    number_text(b.min),
                    number_text(b.max)
                );
            }
        }
        if self.output.content_tokens > self.output.total_tokens {
            bail!("output: content_tokens no puede superar a total_tokens");
        }
        if (self.output.massive_factor * 2.0).fract() != 0.0 {
            bail!("output.massive_factor va de a 0,5 (2, 2.5, 3…)");
        }
        validate_exclude(&self.search.exclude)?;
        if !matches!(self.ui.language.as_str(), "es" | "en") {
            bail!("ui.language debe ser \"es\" o \"en\"");
        }
        let s = &self.sessions;
        if !SESSIONS_MB.contains(&s.budget_mb) {
            bail!("sessions.budget_mb debe estar entre 300 y 3072");
        }
        if s.max_blocks == 0 || s.max_minutes == 0 {
            bail!("sessions: max_blocks y max_minutes deben ser mayores que 0");
        }
        Ok(())
    }

    /// Carga la config de usuario (`user_dir/unicorn.toml`) y la del proyecto más cercana a
    /// `start` (`.unicorn/unicorn.toml` hacia arriba, sin contar la carpeta de usuario).
    pub fn load_from(user_dir: Option<&Path>, start: &Path) -> Result<Self> {
        let read = |path: Option<PathBuf>| -> Result<Option<String>> {
            path.filter(|p| p.is_file())
                .map(|p| std::fs::read_to_string(&p).with_context(|| p.display().to_string()))
                .transpose()
        };
        Self::parse(
            read(user_dir.map(|d| d.join(FILE)))?.as_deref(),
            read(project_file(start, user_dir))?.as_deref(),
            system_language(),
        )
    }

    /// Como [`load_from`](Self::load_from), con la carpeta de usuario de Unicorn.
    pub fn load(start: &Path) -> Result<Self> {
        Self::load_from(user_dir().as_deref(), start)
    }

    /// Solo el `unicorn.toml` del usuario, sin proyecto: lo que es de toda la instalación
    /// (`[semantic]`) y lo que lee el Manager.
    pub fn load_user() -> Result<Self> {
        let path = user_dir().map(|d| d.join(FILE)).filter(|p| p.is_file());
        let text = path
            .map(|p| std::fs::read_to_string(&p).with_context(|| p.display().to_string()))
            .transpose()?;
        Self::parse(text.as_deref(), None, system_language())
    }
}

impl Config {
    /// Cada clave numérica ajustable (`sección.clave`) con su valor, en el orden de [`BOUNDS`].
    pub fn numbers(&self) -> Vec<(&'static str, f64)> {
        let (o, s, r, m, w) = (
            &self.output,
            &self.search,
            &self.recall,
            &self.semantic,
            &self.web.limits,
        );
        let n = |v: usize| v as f64;
        vec![
            ("output.max_candidates", n(o.max_candidates)),
            ("output.content_tokens", n(o.content_tokens)),
            ("output.total_tokens", n(o.total_tokens)),
            ("output.massive_trigger", n(o.massive_trigger)),
            ("output.massive_factor", weight(o.massive_factor)),
            ("output.related_tokens", n(o.related_tokens)),
            ("output.related_max", n(o.related_max)),
            ("search.test_weight", weight(s.test_weight)),
            ("search.noise_weight", weight(s.noise_weight)),
            ("search.docs_weight", weight(s.docs_weight)),
            ("search.omit_unrelated_from", n(s.omit_unrelated_from)),
            ("strikes.empty", f64::from(self.strikes.empty)),
            ("strikes.weak", f64::from(self.strikes.weak)),
            ("semantic.candidates", n(m.candidates)),
            ("semantic.timeout_secs", m.timeout.as_secs_f64()),
            ("semantic.idle_minutes", m.idle_minutes as f64),
            ("search.max_files", n(s.max_files)),
            ("run.max_lines", n(self.run.max_lines)),
            ("run.timeout_secs", self.run.timeout.as_secs_f64()),
            ("web.top", n(w.top)),
            ("web.suggestions", n(w.suggestions)),
            ("web.content_tokens", n(w.content_tokens)),
            ("web.footer_tokens", n(w.footer_tokens)),
            ("web.answer_tokens", n(w.answer_tokens)),
            ("web.answer_top", n(w.answer_top)),
            ("web.answer_suggestions", n(w.answer_suggestions)),
            ("web.answer_content_tokens", n(w.answer_content_tokens)),
            ("web.candidates", n(w.candidates)),
            ("web.timeout_secs", w.timeout.as_secs_f64()),
            ("web.page_bytes", n(w.page_bytes)),
            ("output.often_used_max", n(o.often_used_max)),
            ("memory.relations_mb", self.memory.relations_mb as f64),
            ("memory.recent_secs", self.memory.recent_secs as f64),
            ("recall.topics", n(r.topics)),
            ("recall.tokens", n(r.tokens)),
        ]
    }
}

/// Un peso `f32` como lo escribió la persona (`0.6`, no `0.6000000238`).
fn weight(v: f32) -> f64 {
    (f64::from(v) * 1000.0).round() / 1000.0
}

/// Una clave numérica ajustable: dónde la muestra el Manager, su unidad y su rango.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Bound {
    pub key: &'static str,
    /// Pestaña (`search`, `web` o `memory`) y grupo dentro de ella. El Manager junta en un
    /// grupo solo las claves seguidas: las de un mismo grupo van juntas.
    pub tab: &'static str,
    pub group: &'static str,
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    /// Admite decimales.
    pub float: bool,
}

const fn int(
    key: &'static str,
    tab: &'static str,
    group: &'static str,
    unit: &'static str,
    min: f64,
    max: f64,
) -> Bound {
    Bound {
        key,
        tab,
        group,
        unit,
        min,
        max,
        float: false,
    }
}

const fn float(
    key: &'static str,
    tab: &'static str,
    group: &'static str,
    unit: &'static str,
    min: f64,
    max: f64,
) -> Bound {
    Bound {
        key,
        tab,
        group,
        unit,
        min,
        max,
        float: true,
    }
}

/// Rangos de lo ajustable. Los pesos internos calibrados con `admin eval` (BM25F, bonos, MMR,
/// umbrales) no están: cambiarlos rompe las mediciones.
pub const BOUNDS: &[Bound] = &[
    int(
        "output.max_candidates",
        "search",
        "output",
        "results",
        1.0,
        30.0,
    ),
    int(
        "output.content_tokens",
        "search",
        "output",
        "tokens",
        200.0,
        4000.0,
    ),
    int(
        "output.total_tokens",
        "search",
        "output",
        "tokens",
        300.0,
        6000.0,
    ),
    int(
        "output.massive_trigger",
        "search",
        "output",
        "times",
        4.0,
        12.0,
    ),
    float(
        "output.massive_factor",
        "search",
        "output",
        "times",
        2.0,
        4.0,
    ),
    int(
        "output.related_tokens",
        "search",
        "extras",
        "tokens",
        0.0,
        600.0,
    ),
    int(
        "output.related_max",
        "search",
        "extras",
        "results",
        0.0,
        6.0,
    ),
    float("search.test_weight", "search", "noise", "weight", 0.1, 1.0),
    float("search.noise_weight", "search", "noise", "weight", 0.1, 1.0),
    float("search.docs_weight", "search", "noise", "weight", 0.1, 1.0),
    int(
        "search.omit_unrelated_from",
        "search",
        "noise",
        "files",
        1.0,
        20.0,
    ),
    int("strikes.empty", "search", "strikes", "searches", 1.0, 10.0),
    int("strikes.weak", "search", "strikes", "searches", 1.0, 10.0),
    int(
        "semantic.candidates",
        "search",
        "semantic",
        "results",
        10.0,
        90.0,
    ),
    float(
        "semantic.timeout_secs",
        "search",
        "semantic",
        "secs",
        2.0,
        60.0,
    ),
    // más de 10 minutos no: los modelos ocupan ~330 MB mientras el daemon vive
    int(
        "semantic.idle_minutes",
        "search",
        "semantic",
        "minutes",
        0.0,
        10.0,
    ),
    int("search.max_files", "search", "run", "files", 50.0, 2000.0),
    int("run.max_lines", "search", "run", "lines", 500.0, 50000.0),
    float("run.timeout_secs", "search", "run", "secs", 5.0, 120.0),
    int("web.top", "web", "web", "results", 1.0, 10.0),
    int("web.suggestions", "web", "web", "results", 0.0, 15.0),
    int("web.content_tokens", "web", "web", "tokens", 100.0, 3000.0),
    int("web.footer_tokens", "web", "web", "tokens", 0.0, 300.0),
    int(
        "web.answer_tokens",
        "web",
        "answers",
        "tokens",
        200.0,
        4000.0,
    ),
    int("web.answer_top", "web", "answers", "results", 0.0, 5.0),
    int(
        "web.answer_suggestions",
        "web",
        "answers",
        "results",
        0.0,
        15.0,
    ),
    int(
        "web.answer_content_tokens",
        "web",
        "answers",
        "tokens",
        100.0,
        2000.0,
    ),
    int("web.candidates", "web", "sources", "results", 1.0, 20.0),
    float("web.timeout_secs", "web", "sources", "secs", 1.0, 30.0),
    int(
        "web.page_bytes",
        "web",
        "sources",
        "bytes",
        65536.0,
        8_388_608.0,
    ),
    int(
        "output.often_used_max",
        "memory",
        "files",
        "files",
        0.0,
        6.0,
    ),
    int(
        "memory.relations_mb",
        "memory",
        "files",
        "mb",
        *RELATIONS_MB.start() as f64,
        *RELATIONS_MB.end() as f64,
    ),
    int("memory.recent_secs", "memory", "files", "secs", 30.0, 900.0),
    int("recall.topics", "memory", "recall", "results", 1.0, 10.0),
    int("recall.tokens", "memory", "recall", "tokens", 200.0, 3000.0),
];

/// Una entrada del catálogo que lee el Manager (`unicorn settings`): lo ajustable con su rango,
/// su valor por defecto y el del archivo del usuario.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Setting {
    pub key: &'static str,
    pub tab: &'static str,
    pub group: &'static str,
    pub unit: &'static str,
    /// `int`, `float` o `globs`.
    pub kind: &'static str,
    /// Rango del valor; en `globs`, cuántos patrones como mucho.
    pub min: f64,
    pub max: f64,
    pub default: serde_json::Value,
    pub value: serde_json::Value,
}

/// El catálogo con los valores de `cfg`, en el orden de [`BOUNDS`], con las exclusiones justo
/// después de la prioridad por tipo de archivo (`noise`): las dos deciden qué archivos entran.
pub fn catalog(cfg: &Config) -> Vec<Setting> {
    let defaults = Config::default().numbers();
    let json = |b: &Bound, v: f64| {
        if b.float {
            serde_json::json!(v)
        } else {
            serde_json::json!(v as i64)
        }
    };
    let mut out: Vec<Setting> = BOUNDS
        .iter()
        .zip(defaults)
        .zip(cfg.numbers())
        .map(|((b, (_, default)), (_, value))| Setting {
            key: b.key,
            tab: b.tab,
            group: b.group,
            unit: b.unit,
            kind: if b.float { "float" } else { "int" },
            min: b.min,
            max: b.max,
            default: json(b, default),
            value: json(b, value),
        })
        .collect();
    let after_noise = out
        .iter()
        .rposition(|s| s.group == "noise")
        .map_or(out.len(), |i| i + 1);
    out.insert(
        after_noise,
        Setting {
            key: "search.exclude",
            tab: "search",
            group: "exclude",
            unit: "globs",
            kind: "globs",
            min: 0.0,
            max: MAX_EXCLUDE as f64,
            default: serde_json::json!([]),
            value: serde_json::json!(cfg.search.exclude),
        },
    );
    out
}

/// El rango de `key`.
pub fn bound(key: &str) -> Option<&'static Bound> {
    BOUNDS.iter().find(|b| b.key == key)
}

/// `5`, no `5.0`; `0.1` tal cual.
fn number_text(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        v.to_string()
    }
}

/// Las exclusiones son líneas de `.gitignore`: como mucho [`MAX_EXCLUDE`], no vacías y válidas.
fn validate_exclude(globs: &[String]) -> Result<()> {
    if globs.len() > MAX_EXCLUDE {
        bail!("search.exclude admite como mucho {MAX_EXCLUDE} patrones");
    }
    let mut builder = ignore::gitignore::GitignoreBuilder::new("");
    for g in globs {
        if g.trim().is_empty() {
            bail!("search.exclude: hay un patrón vacío");
        }
        builder
            .add_line(None, g)
            .with_context(|| format!("search.exclude: patrón inválido «{g}»"))?;
    }
    Ok(())
}

/// Cambia `[sessions] args` en el `unicorn.toml` del usuario (lo usa la corrida al bajar un
/// escalón de la calibración). El resto del archivo se conserva; los comentarios no, como cuando
/// lo escribe el Manager.
pub fn save_sessions_args(args: &[String]) -> Result<()> {
    let dir = user_dir().context("no user folder")?;
    save_sessions_args_in(&dir, args)
}

fn save_sessions_args_in(dir: &Path, args: &[String]) -> Result<()> {
    let path = dir.join(FILE);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut table: toml::Table =
        toml::from_str(&text).with_context(|| format!("{} inválido", path.display()))?;
    let sessions = table
        .entry("sessions")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    let toml::Value::Table(sessions) = sessions else {
        bail!("[sessions] de {} no es una tabla", path.display());
    };
    let args = args.iter().cloned().map(toml::Value::String).collect();
    sessions.insert("args".into(), toml::Value::Array(args));
    std::fs::create_dir_all(dir)?;
    // renombrar es atómico: un corte no deja el archivo a medias
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, toml::to_string(&table)?)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

/// Carpeta de usuario con `unicorn.toml`: la redirigida por `UNICORN_HOME`, la instalación
/// o `~/.unicorn`.
fn user_dir() -> Option<PathBuf> {
    crate::index::home_override()
        .or_else(crate::neural::installation_home)
        .or_else(crate::index::user_dir)
}

/// `.unicorn/unicorn.toml` más cercano a `start`, subiendo; ignora la carpeta de usuario y
/// también `~/.unicorn`, que con `UNICORN_HOME` redirigido sigue sin ser de un proyecto.
fn project_file(start: &Path, user_dir: Option<&Path>) -> Option<PathBuf> {
    let os_user_dir = crate::index::os_home().map(|h| h.join(DIR_NAME));
    let skip: Vec<&Path> = [user_dir, os_user_dir.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    nearest_project_file(start, &skip)
}

fn nearest_project_file(start: &Path, skip: &[&Path]) -> Option<PathBuf> {
    let start = crate::index::absolute(start);
    let start = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start
    };
    // canónicas: en Windows la misma carpeta puede llegar con nombre corto (`JUANQU~1`)
    let skip: Vec<PathBuf> = skip.iter().filter_map(|d| d.canonicalize().ok()).collect();
    start
        .ancestors()
        .map(|dir| dir.join(DIR_NAME))
        .filter(|dir| dir.canonicalize().is_ok_and(|d| !skip.contains(&d)))
        .map(|dir| dir.join(FILE))
        .find(|file| file.is_file())
}

/// Idioma/región del sistema (`LC_ALL`/`LANG` en Unix, locale de usuario en Windows): lo usan
/// `web.language` y, sin la clave, `ui.language`.
fn system_language() -> Option<String> {
    sys_locale::get_locale()
}

/// `ui.language` a partir del idioma del sistema: español si empieza con `es`, si no inglés.
fn ui_language(locale: Option<&str>) -> &'static str {
    match locale {
        Some(l) if l.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("es")) => "es",
        _ => "en",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_without_files() {
        let cfg = Config::parse(None, None, Some("es-AR".into())).unwrap();
        assert_eq!(cfg.output.content_tokens, 700);
        assert_eq!(cfg.output.total_tokens, 1000);
        assert_eq!(cfg.output.max_candidates, 10);
        assert_eq!(cfg.run.max_lines, 15_000);
        assert_eq!(cfg.memory.recent_secs, 120);
        let short = Config::parse(
            Some(
                "[memory]
recent_secs = 60",
            ),
            None,
            None,
        )
        .unwrap();
        assert_eq!(short.memory.recent_secs, 60);
        assert_eq!(cfg.run.timeout, Duration::from_secs(20));
        assert_eq!(cfg.strikes, Strikes { empty: 2, weak: 3 });
        assert_eq!(cfg.web.language, "es-AR");
        assert_eq!(cfg.web.limits, WebLimits::default());
        assert_eq!(
            (cfg.web.limits.answer_tokens, cfg.web.limits.content_tokens),
            (900, 700)
        );
        assert_eq!(Config::parse(None, None, None).unwrap().web.language, "en");
    }

    #[test]
    fn ui_language_is_es_or_en_and_follows_the_system_without_the_key() {
        let parse = |user: &str| Config::parse(Some(user), None, Some("es-AR".into()));
        assert_eq!(parse("[ui]\nlanguage = \"es\"").unwrap().ui.language, "es");
        assert_eq!(parse("[ui]\nlanguage = \"en\"").unwrap().ui.language, "en");
        assert!(parse("[ui]\nlanguage = \"es-AR\"").is_err());
        // sin la clave, el idioma del sistema; la clave gana sobre él
        let ui = |locale: Option<&str>| {
            Config::parse(None, None, locale.map(str::to_owned))
                .unwrap()
                .ui
                .language
        };
        assert_eq!(ui(Some("es-AR")), "es");
        assert_eq!(ui(Some("es_ES.UTF-8")), "es");
        assert_eq!(ui(Some("ES")), "es");
        assert_eq!(ui(Some("en-US")), "en");
        assert_eq!(ui(Some("pt-BR")), "en");
        assert_eq!(ui(Some("e")), "en");
        assert_eq!(ui(None), "en");
        let en = Config::parse(Some("[ui]\nlanguage = \"en\""), None, Some("es-AR".into()));
        assert_eq!(en.unwrap().ui.language, "en");
    }

    #[test]
    fn project_wins_field_by_field() {
        let user = "[output]\ncontent_tokens = 500\ntotal_tokens = 900\n[web]\nlanguage = \"es\"";
        let project = "[output]\ntotal_tokens = 2000\n[strikes]\nweak = 4\n[web]\ncandidates = 7\ntimeout_secs = 2.5";
        let cfg = Config::parse(Some(user), Some(project), Some("en".into())).unwrap();
        assert_eq!(cfg.output.content_tokens, 500);
        assert_eq!(cfg.output.total_tokens, 2000);
        assert_eq!(cfg.strikes.weak, 4);
        assert_eq!(cfg.strikes.empty, 2);
        assert_eq!(cfg.web.language, "es");
        assert_eq!(cfg.web.limits.candidates, 7);
        assert_eq!(cfg.web.limits.timeout, Duration::from_millis(2500));
    }

    #[test]
    fn rejects_unknown_fields_and_bad_values() {
        for bad in [
            "typo = 1",
            "[output]\nmax_candidates = 0",
            "[output]\ncontent_tokens = 2000",
            "[run]\ntimeout_secs = 0",
            "[run]\nmax_lines = 0",
            "[strikes]\nempty = 0",
            "[web]\ncandidates = 0",
            // el modelo y la URL de cada API viven en `apis.toml`
            "[web.keys]\nbrave = \"A\"",
            "[web.models]\nopenai = \"gpt-6-luna\"",
            "[memory]\nrelations_mb = 299",
            "[memory]\nrelations_mb = 1025",
        ] {
            assert!(Config::parse(None, Some(bad), None).is_err(), "{bad}");
        }
    }

    #[test]
    fn sessions_are_off_by_default_and_only_the_user_file_sets_them() {
        let d = Config::default().sessions;
        assert!(!d.enabled);
        assert_eq!((d.budget_mb, d.max_blocks, d.max_minutes), (500, 20, 30));
        let user = "[sessions]\nenabled = true\nserver = \"/l/llama-server\"\nmodel = \"/m/e4b.gguf\"\n\
                    args = [\"-ngl\", \"99\"]\nbudget_mb = 3072";
        let cfg = Config::parse(Some(user), None, None).unwrap().sessions;
        assert!(cfg.enabled);
        assert_eq!(cfg.args, vec!["-ngl", "99"]);
        assert_eq!(cfg.model, Some(PathBuf::from("/m/e4b.gguf")));
        assert!(Config::parse(None, Some("[sessions]\nenabled = true"), None).is_err());
        for bad in ["[sessions]\nbudget_mb = 299", "[sessions]\nmax_blocks = 0"] {
            assert!(Config::parse(Some(bad), None, None).is_err(), "{bad}");
        }
    }

    #[test]
    fn saving_sessions_args_keeps_the_rest_of_the_user_file() {
        let dir = crate::test_util::TempPath::new("cfg-save-args");
        std::fs::create_dir_all(&*dir).unwrap();
        let file = dir.join(FILE);
        std::fs::write(
            &file,
            "[web]\nlanguage = \"es\"\n[sessions]\nenabled = true\nargs = [\"-ub\", \"256\"]\n",
        )
        .unwrap();
        let lower: Vec<String> = ["-ub", "128"].map(String::from).to_vec();
        save_sessions_args_in(&dir, &lower).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let cfg = Config::parse(Some(&text), None, None).unwrap();
        assert_eq!(cfg.sessions.args, lower);
        assert!(cfg.sessions.enabled);
        assert_eq!(cfg.web.language, "es");
        // sin archivo, lo crea
        let empty = crate::test_util::TempPath::new("cfg-save-args-new");
        save_sessions_args_in(&empty, &lower).unwrap();
        let text = std::fs::read_to_string(empty.join(FILE)).unwrap();
        assert_eq!(
            Config::parse(Some(&text), None, None)
                .unwrap()
                .sessions
                .args,
            lower
        );
    }

    #[test]
    fn every_number_has_a_bound_and_the_defaults_fit() {
        let numbers = Config::default().numbers();
        let keys: Vec<&str> = numbers.iter().map(|(k, _)| *k).collect();
        let bounds: Vec<&str> = BOUNDS.iter().map(|b| b.key).collect();
        assert_eq!(keys, bounds);
        for (key, value) in numbers {
            let b = bound(key).unwrap();
            assert!((b.min..=b.max).contains(&value), "{key} = {value}");
        }
        assert_eq!(Config::default().numbers()[7], ("search.test_weight", 0.6));
    }

    #[test]
    fn every_bound_accepts_its_edges_and_rejects_outside() {
        // content_tokens no puede superar a total_tokens: cada borde va con su pareja holgada
        let pair = |key: &str| match key {
            "output.content_tokens" => "\ntotal_tokens = 6000",
            "output.total_tokens" => "\ncontent_tokens = 200",
            _ => "",
        };
        let parse = |key: &str, value: f64, float: bool| {
            let (section, name) = key.split_once('.').unwrap();
            let value = if float {
                format!("{value:?}")
            } else {
                format!("{value:.0}")
            };
            let text = format!("[{section}]\n{name} = {value}{}", pair(key));
            Config::parse(Some(&text), None, None)
        };
        for b in BOUNDS {
            let step = if b.float { 0.05 } else { 1.0 };
            assert!(
                parse(b.key, b.min, b.float).is_ok(),
                "{} = {}",
                b.key,
                b.min
            );
            assert!(
                parse(b.key, b.max, b.float).is_ok(),
                "{} = {}",
                b.key,
                b.max
            );
            assert!(
                parse(b.key, b.max + step, b.float).is_err(),
                "{} > max",
                b.key
            );
            if b.min > 0.0 {
                assert!(
                    parse(b.key, b.min - step, b.float).is_err(),
                    "{} < min",
                    b.key
                );
            }
        }
    }

    #[test]
    fn massive_budget_ramps_from_the_base_to_the_ceiling() {
        let o = Config::default().output;
        assert_eq!((o.massive_trigger, o.massive_factor), (9, 2.5));
        // hasta 2 × el tope, el tope; desde 9 ×, 2,5 ×; en el medio, en línea recta
        assert_eq!(o.massive_budget(1000, 1500), 1000);
        assert_eq!(o.massive_budget(1000, 2000), 1000);
        assert_eq!(o.massive_budget(1000, 5500), 1750);
        assert_eq!(o.massive_budget(1000, 9000), 2500);
        assert_eq!(o.massive_budget(1000, 900_000), 2500);
        assert!(o.massive_budget(1000, 8900) <= o.massive_budget(1000, 9000));
        // relativo al tope de cada salida
        assert_eq!(o.massive_budget(300, 2700), 750);
        // de a 0,5
        let cfg = Config::parse(Some("[output]\nmassive_factor = 3.5"), None, None).unwrap();
        assert_eq!(cfg.output.massive_budget(700, 100_000), 2450);
        assert!(Config::parse(Some("[output]\nmassive_factor = 2.7"), None, None).is_err());
    }

    #[test]
    fn search_recall_and_semantic_reach_the_config() {
        let user = "[output]\nrelated_max = 0\noften_used_max = 5\n\
                    [search]\ntest_weight = 1\nexclude = [\"dist/\", \"*.min.js\"]\n\
                    [recall]\ntopics = 1\n[semantic]\nidle_minutes = 0\ntimeout_secs = 4";
        let cfg = Config::parse(Some(user), None, None).unwrap();
        assert_eq!((cfg.output.related_max, cfg.output.often_used_max), (0, 5));
        assert_eq!(cfg.search.test_weight, 1.0);
        assert_eq!(cfg.search.noise_weight, 0.5);
        assert_eq!(cfg.search.exclude, ["dist/", "*.min.js"]);
        assert_eq!(
            cfg.recall,
            Recall {
                topics: 1,
                tokens: 600
            }
        );
        assert_eq!(cfg.semantic.engine_idle(), None);
        assert_eq!(cfg.semantic.timeout, Duration::from_secs(4));
        // el proyecto puede ajustar la búsqueda, no el daemon
        let project = Config::parse(Some(user), Some("[search]\nomit_unrelated_from = 5"), None);
        assert_eq!(project.unwrap().search.omit_unrelated_from, 5);
        assert!(Config::parse(None, Some("[semantic]\ncandidates = 20"), None).is_err());
    }

    #[test]
    fn the_catalog_lists_every_setting_with_default_and_value() {
        let cfg = Config::parse(
            Some(
                "[output]\nmax_candidates = 5\n[search]\ndocs_weight = 0.4\nexclude = [\"dist/\"]",
            ),
            None,
            None,
        )
        .unwrap();
        let items = catalog(&cfg);
        assert_eq!(items.len(), BOUNDS.len() + 1);
        let get = |key: &str| items.iter().find(|s| s.key == key).unwrap();
        let top = get("output.max_candidates");
        assert_eq!((top.kind, top.min, top.max), ("int", 1.0, 30.0));
        assert_eq!(
            (top.default.clone(), top.value.clone()),
            (serde_json::json!(10), serde_json::json!(5))
        );
        assert_eq!(get("search.docs_weight").value, serde_json::json!(0.4));
        assert_eq!(get("search.docs_weight").default, serde_json::json!(0.75));
        assert_eq!(get("search.exclude").value, serde_json::json!(["dist/"]));
        assert!(
            items
                .iter()
                .all(|s| matches!(s.tab, "search" | "web" | "memory"))
        );
        let relations = get("memory.relations_mb");
        assert_eq!((relations.min, relations.max), (300.0, 1024.0));
    }

    #[test]
    fn each_group_of_the_catalog_is_one_block() {
        // el Manager junta solo las claves seguidas: un grupo partido se vería dos veces
        let items = catalog(&Config::default());
        let mut seen: Vec<(&str, &str)> = vec![];
        for s in &items {
            let group = (s.tab, s.group);
            if seen.last() != Some(&group) {
                assert!(
                    !seen.contains(&group),
                    "{}/{} aparece partido",
                    s.tab,
                    s.group
                );
                seen.push(group);
            }
        }
        let index = |key: &str| items.iter().position(|s| s.key == key).unwrap();
        assert_eq!(
            index("search.exclude"),
            index("search.omit_unrelated_from") + 1
        );
    }

    #[test]
    fn exclusions_must_be_valid_and_few() {
        let parse =
            |globs: &str| Config::parse(Some(&format!("[search]\nexclude = {globs}")), None, None);
        assert!(parse("[\"target/\", \"**/*.snap\"]").is_ok());
        assert!(parse("[\"\"]").is_err());
        assert!(parse("[\"[z-a]\"]").is_err());
        let many = format!("[{}]", vec!["\"x\""; MAX_EXCLUDE + 1].join(","));
        assert!(parse(&many).is_err());
    }

    #[test]
    fn memory_budget_defaults_to_300_and_accepts_the_range() {
        assert_eq!(Config::default().memory.relations_mb, 300);
        let cfg = Config::parse(None, Some("[memory]\nrelations_mb = 1024"), None).unwrap();
        assert_eq!(cfg.memory.relations_mb, 1024);
    }

    #[test]
    fn load_finds_project_file_upwards_and_ignores_user_dir() {
        let root = std::env::temp_dir().join(format!("unicorn-cfg-{}", std::process::id()));
        let user = root.join("home");
        let project = root.join("proj");
        let deep = project.join("src/a");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::create_dir_all(project.join(DIR_NAME)).unwrap();
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join(FILE), "[web]\nlanguage = \"fr\"").unwrap();
        std::fs::write(
            project.join(DIR_NAME).join(FILE),
            "[web]\nlanguage = \"de\"",
        )
        .unwrap();

        let cfg = Config::load_from(Some(&user), &deep).unwrap();
        assert_eq!(cfg.web.language, "de");

        let without_project = Config::load_from(Some(&user), &root).unwrap();
        assert_eq!(without_project.web.language, "fr");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn the_os_user_folder_is_skipped_even_written_with_another_name() {
        // ~/.unicorn con [sessions] y un proyecto adentro de ~; la carpeta a saltear llega
        // escrita distinto (con `..`), como pasa con los nombres cortos de Windows
        let root = std::env::temp_dir().join(format!("unicorn-oshome-{}", std::process::id()));
        let real = root.join(DIR_NAME);
        let project = root.join("proj");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        let file = real.join(FILE);
        std::fs::write(&file, "[sessions]\nenabled = false\n").unwrap();
        assert_eq!(nearest_project_file(&project, &[]), Some(file.clone()));

        let aliased = project.join("..").join(DIR_NAME);
        assert_ne!(nearest_project_file(&project, &[&aliased]), Some(file));
        std::fs::remove_dir_all(&root).ok();
    }
}
