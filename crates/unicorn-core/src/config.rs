//! `unicorn.toml`: topes de salida, ejecución de herramientas, strikes, web y memoria.
//!
//! Se lee de `<home de Unicorn>/unicorn.toml` (usuario) y `.unicorn/unicorn.toml` del
//! proyecto (el más cercano hacia arriba); el del proyecto gana campo a campo. Todo es
//! opcional: sin archivos valen los valores por defecto.
//!
//! ```toml
//! [output]
//! content_tokens = 800    # nivel 1: los mejores con contenido
//! total_tokens = 1100     # nivel 1 + nivel 2
//! max_candidates = 10     # resultados con contenido
//! related_tokens = 120     # anexo de definiciones que usa el código mostrado (0 = sin anexo)
//!
//! [run]
//! max_lines = 5000        # líneas de la salida de la herramienta que se leen
//! timeout_secs = 20
//!
//! [strikes]
//! empty = 2
//! weak = 3
//!
//! [memory]
//! relations_mb = 300    # tope de la memoria de archivos (entre 300 y 1024)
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
//! content_tokens = 600   # texto de la página o de los extractos de la búsqueda sin API
//! footer_tokens = 50     # pie: lo omitido y los enlaces relacionados
//! top = 3                # búsqueda sin API: resultados con extracto
//! suggestions = 5        # búsqueda sin API: resultados en una línea
//! answer_tokens = 1000   # respuesta de una API inteligente
//! answer_top = 1         # con respuesta de API: resultados con extracto
//! answer_suggestions = 4
//! answer_content_tokens = 300
//! [web.keys]              # id de cada key en el almacén seguro (ver `sources::keys`)
//! brave = "UNICORN_KEY_BRAVE"
//! [web.models]            # modelo de cada API inteligente (por defecto, el de `answers`)
//! openai = "gpt-6.2-astra"
//! ```
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::index::DIR_NAME;

pub const FILE: &str = "unicorn.toml";

const DEFAULT_LANGUAGE: &str = "en";

/// Topes de la salida de 2 niveles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Output {
    /// Tokens del nivel 1 (los mejores con contenido).
    pub content_tokens: usize,
    /// Tokens de toda la salida (nivel 1 + nivel 2 + línea final).
    pub total_tokens: usize,
    /// Resultados con contenido como máximo.
    pub max_candidates: usize,
    /// Tokens del anexo `-- related:` (definiciones que usa el código mostrado); 0 lo apaga.
    pub related_tokens: usize,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            content_tokens: 800,
            total_tokens: 1100,
            max_candidates: 10,
            related_tokens: 120,
        }
    }
}

/// Límites al ejecutar la herramienta real.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// Líneas de la salida de la herramienta que se leen; el resto se corta.
    pub max_lines: usize,
    pub timeout: Duration,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            max_lines: 5000,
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

/// Memoria de archivos (`memory`): siempre activa; solo se elige su tope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    /// Tope de `memory/relations.db` en MB.
    pub relations_mb: u64,
}

/// Rango permitido de `relations_mb`: menos no deja margen para repos grandes y más no hace
/// falta (el uso real es de pocos MB por proyecto).
pub const RELATIONS_MB: std::ops::RangeInclusive<u64> = 300..=1024;

impl Default for Memory {
    fn default() -> Self {
        Self { relations_mb: 300 }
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
            content_tokens: 600,
            footer_tokens: 50,
            top: 3,
            suggestions: 5,
            answer_tokens: 1000,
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
    /// Id de la key de cada fuente que la pide (`brave` → `UNICORN_KEY_BRAVE`); la que no
    /// figura usa el id por defecto de la fuente.
    pub keys: BTreeMap<String, String>,
    /// Modelo de cada API inteligente (`openai` → `gpt-6.2-astra`); sin la clave, el de
    /// `sources::answers`.
    pub models: BTreeMap<String, String>,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            language: DEFAULT_LANGUAGE.to_owned(),
            limits: WebLimits::default(),
            keys: BTreeMap::new(),
            models: BTreeMap::new(),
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

/// Configuración resuelta de `unicorn.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    pub output: Output,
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
    #[serde(default)]
    keys: BTreeMap<String, String>,
    #[serde(default)]
    models: BTreeMap<String, String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMemory {
    relations_mb: Option<u64>,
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
        let mut keys = base.web.keys;
        keys.extend(self.web.keys);
        let mut models = base.web.models;
        models.extend(self.web.models);
        Self {
            output: RawOutput {
                content_tokens: self.output.content_tokens.or(base.output.content_tokens),
                total_tokens: self.output.total_tokens.or(base.output.total_tokens),
                max_candidates: self.output.max_candidates.or(base.output.max_candidates),
                related_tokens: self.output.related_tokens.or(base.output.related_tokens),
            },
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
                keys,
                models,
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
            },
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
                keys: raw.web.keys,
                models: raw.web.models,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        let o = &self.output;
        if o.content_tokens == 0 || o.total_tokens == 0 || o.max_candidates == 0 {
            bail!("output: content_tokens, total_tokens y max_candidates deben ser mayores que 0");
        }
        if o.content_tokens > o.total_tokens {
            bail!("output: content_tokens no puede superar a total_tokens");
        }
        if self.run.max_lines == 0 {
            bail!("run.max_lines debe ser mayor que 0");
        }
        if !matches!(self.ui.language.as_str(), "es" | "en") {
            bail!("ui.language debe ser \"es\" o \"en\"");
        }
        if !RELATIONS_MB.contains(&self.memory.relations_mb) {
            bail!("memory.relations_mb debe estar entre 300 y 1024");
        }
        let s = &self.sessions;
        if !SESSIONS_MB.contains(&s.budget_mb) {
            bail!("sessions.budget_mb debe estar entre 300 y 3072");
        }
        if s.max_blocks == 0 || s.max_minutes == 0 {
            bail!("sessions: max_blocks y max_minutes deben ser mayores que 0");
        }
        if self.strikes.empty == 0 || self.strikes.weak == 0 {
            bail!("strikes: empty y weak deben ser mayores que 0");
        }
        let w = &self.web.limits;
        if w.candidates == 0 || w.page_bytes == 0 || w.content_tokens == 0 {
            bail!("web: candidates, page_bytes y content_tokens deben ser mayores que 0");
        }
        if w.answer_tokens == 0 || w.answer_content_tokens == 0 {
            bail!("web: answer_tokens y answer_content_tokens deben ser mayores que 0");
        }
        if let Some((api, _)) = self.web.models.iter().find(|(_, m)| m.trim().is_empty()) {
            bail!("web.models.{api}: el modelo está vacío");
        }
        if let Some((source, _)) = self.web.keys.iter().find(|(_, id)| id.trim().is_empty()) {
            bail!("web.keys.{source}: el id de la key está vacío");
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
        assert_eq!(cfg.output.content_tokens, 800);
        assert_eq!(cfg.output.total_tokens, 1100);
        assert_eq!(cfg.output.max_candidates, 10);
        assert_eq!(cfg.run.max_lines, 5000);
        assert_eq!(cfg.run.timeout, Duration::from_secs(20));
        assert_eq!(cfg.strikes, Strikes { empty: 2, weak: 3 });
        assert_eq!(cfg.web.language, "es-AR");
        assert_eq!(cfg.web.limits, WebLimits::default());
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
        let user = "[output]\ncontent_tokens = 500\ntotal_tokens = 900\n[web]\nlanguage = \"es\"\n[web.keys]\nbrave = \"A\"\nother = \"B\"";
        let project = "[output]\ntotal_tokens = 2000\n[strikes]\nweak = 4\n[web]\ncandidates = 7\ntimeout_secs = 2.5\n[web.keys]\nbrave = \"C\"";
        let cfg = Config::parse(Some(user), Some(project), Some("en".into())).unwrap();
        assert_eq!(cfg.output.content_tokens, 500);
        assert_eq!(cfg.output.total_tokens, 2000);
        assert_eq!(cfg.strikes.weak, 4);
        assert_eq!(cfg.strikes.empty, 2);
        assert_eq!(cfg.web.language, "es");
        assert_eq!(cfg.web.limits.candidates, 7);
        assert_eq!(cfg.web.limits.timeout, Duration::from_millis(2500));
        assert_eq!(cfg.web.keys["brave"], "C");
        assert_eq!(cfg.web.keys["other"], "B");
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
            "[web.keys]\nbrave = \"\"",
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
        std::fs::write(&file, "[web]\nlanguage = \"es\"\n[sessions]\nenabled = true\nargs = [\"-ub\", \"256\"]\n").unwrap();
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
        assert_eq!(Config::parse(Some(&text), None, None).unwrap().sessions.args, lower);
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
