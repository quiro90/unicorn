//! Las capas de `unicorn.toml` (usuario y proyecto): lectura, fusión campo a campo con los
//! valores por defecto, validación y ubicación de los archivos.
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use super::catalog::{bound, number_text, validate_exclude};
use super::*;
use crate::index::DIR_NAME;
use crate::memory::sessions::cloud;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutput {
    min_tokens: Option<usize>,
    max_tokens: Option<usize>,
    search_high_percent: Option<usize>,
    search_rest_percent: Option<usize>,
    list_percent: Option<usize>,
    max_candidates: Option<usize>,
    related_tokens: Option<usize>,
    related_max: Option<usize>,
    often_used_max: Option<usize>,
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
    points: Option<usize>,
    extracts: Option<usize>,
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
    api_penalty_minutes: Option<usize>,
    api_quota_hours: Option<usize>,
    language: Option<String>,
    candidates: Option<usize>,
    timeout_secs: Option<f64>,
    page_bytes: Option<usize>,
    footer_tokens: Option<usize>,
    top: Option<usize>,
    suggestions: Option<usize>,
    answer_tokens: Option<usize>,
    answer_top: Option<usize>,
    answer_suggestions: Option<usize>,
    answer_content_tokens: Option<usize>,
    log_limit: Option<usize>,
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
    while_away: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSessionsCloud {
    enabled: Option<bool>,
    providers: Option<Vec<String>>,
    response_secs: Option<u64>,
    penalty_minutes: Option<usize>,
    quota_hours: Option<usize>,
    cloudflare_account: Option<String>,
    cloudflare_model: Option<String>,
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
    /// Solo en el archivo del usuario (ver [`Config::parse`]).
    sessions_cloud: Option<RawSessionsCloud>,
}

/// El archivo del proyecto gana sobre el del usuario clave por clave: cada clave que el proyecto
/// escribe en una sección reemplaza la del usuario (una lista, entera) y el resto se conserva.
/// Se fusionan las tablas antes de leerlas para no repetir cada campo en código.
fn merge(mut user: toml::Table, project: toml::Table) -> toml::Table {
    for (section, value) in project {
        match (user.get_mut(&section), value) {
            (Some(toml::Value::Table(base)), toml::Value::Table(over)) => base.extend(over),
            (_, value) => {
                user.insert(section, value);
            }
        }
    }
    user
}

/// El texto de un `unicorn.toml` como tabla, validado por separado: el error nombra el archivo.
fn read_layer(text: Option<&str>, who: &str) -> Result<toml::Table> {
    let Some(text) = text else {
        return Ok(toml::Table::new());
    };
    let table: toml::Table =
        toml::from_str(text).with_context(|| format!("invalid {who} {FILE}"))?;
    toml::Value::Table(table.clone())
        .try_into::<Layer>()
        .with_context(|| format!("invalid {who} {FILE}"))?;
    Ok(table)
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
        while_away: raw.while_away.unwrap_or(d.while_away),
    }
}

fn sessions_cloud(raw: RawSessionsCloud, d: SessionsCloud) -> SessionsCloud {
    SessionsCloud {
        enabled: raw.enabled.unwrap_or(d.enabled),
        providers: raw.providers.unwrap_or(d.providers),
        response_secs: raw.response_secs.unwrap_or(d.response_secs),
        penalty_minutes: raw.penalty_minutes.unwrap_or(d.penalty_minutes),
        quota_hours: raw.quota_hours.unwrap_or(d.quota_hours),
        cloudflare_account: raw.cloudflare_account,
        cloudflare_model: raw.cloudflare_model,
    }
}

/// Nombres conocidos y sin repetir, y los datos de Cloudflare bien formados.
fn validate_sessions_cloud(c: &SessionsCloud) -> Result<()> {
    for (i, name) in c.providers.iter().enumerate() {
        if cloud::provider(name).is_none() {
            bail!("sessions_cloud.providers: unknown provider `{name}`");
        }
        if c.providers[..i].contains(name) {
            bail!("sessions_cloud.providers: `{name}` is repeated");
        }
    }
    let hex = |a: &String| a.len() == 32 && a.bytes().all(|b| b.is_ascii_hexdigit());
    if !c.cloudflare_account.as_ref().is_none_or(hex) {
        bail!("sessions_cloud.cloudflare_account must have 32 hexadecimal characters");
    }
    let model = c.cloudflare_model.as_deref();
    if model.is_some_and(|m| m != cloud::GPT_OSS) {
        bail!(
            "sessions_cloud.cloudflare_model must be \"{}\"",
            cloud::GPT_OSS
        );
    }
    Ok(())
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
        Some(_) => bail!("{field} must be greater than 0"),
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
        let project = read_layer(project, "project")?;
        // `[sessions]` lanza un programa con sus flags: un repo clonado no puede elegirlo
        if project.contains_key("sessions") {
            bail!("[sessions] is only allowed in the user {FILE}");
        }
        // ni mandar las conversaciones a un proveedor
        if project.contains_key("sessions_cloud") {
            bail!("[sessions_cloud] is only allowed in the user {FILE}");
        }
        // el daemon de embeddings es uno para todos los proyectos
        if project.contains_key("semantic") {
            bail!("[semantic] is only allowed in the user {FILE}");
        }
        let raw: Layer = toml::Value::Table(merge(read_layer(user, "user")?, project))
            .try_into()
            .with_context(|| format!("invalid {FILE}"))?;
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
                min_tokens: raw.output.min_tokens.unwrap_or(d.output.min_tokens),
                max_tokens: raw.output.max_tokens.unwrap_or(d.output.max_tokens),
                search_high_percent: raw
                    .output
                    .search_high_percent
                    .unwrap_or(d.output.search_high_percent),
                search_rest_percent: raw
                    .output
                    .search_rest_percent
                    .unwrap_or(d.output.search_rest_percent),
                list_percent: raw.output.list_percent.unwrap_or(d.output.list_percent),
                max_candidates: raw.output.max_candidates.unwrap_or(d.output.max_candidates),
                related_tokens: raw.output.related_tokens.unwrap_or(d.output.related_tokens),
                related_max: raw.output.related_max.unwrap_or(d.output.related_max),
                often_used_max: raw.output.often_used_max.unwrap_or(d.output.often_used_max),
            },
            search: search(raw.search, d.search),
            recall: Recall {
                points: raw.recall.points.unwrap_or(d.recall.points),
                extracts: raw.recall.extracts.unwrap_or(d.recall.extracts),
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
            sessions_cloud: sessions_cloud(
                raw.sessions_cloud.unwrap_or_default(),
                d.sessions_cloud,
            ),
            web: WebConfig {
                language: raw
                    .web
                    .language
                    .or(locale)
                    .unwrap_or_else(|| DEFAULT_LANGUAGE.to_owned()),
                limits: WebLimits {
                    api_penalty_minutes: raw
                        .web
                        .api_penalty_minutes
                        .unwrap_or(d.web.limits.api_penalty_minutes),
                    api_quota_hours: raw
                        .web
                        .api_quota_hours
                        .unwrap_or(d.web.limits.api_quota_hours),
                    candidates: raw.web.candidates.unwrap_or(d.web.limits.candidates),
                    timeout: secs(
                        raw.web.timeout_secs,
                        d.web.limits.timeout,
                        "web.timeout_secs",
                    )?,
                    page_bytes: raw.web.page_bytes.unwrap_or(d.web.limits.page_bytes),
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
                    log_limit: raw.web.log_limit.unwrap_or(d.web.limits.log_limit),
                },
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        for (key, value) in self.numbers() {
            let b = bound(key).with_context(|| format!("{key} has no range"))?;
            if !(b.min..=b.max).contains(&value) {
                bail!(
                    "{key} must be between {} and {}",
                    number_text(b.min),
                    number_text(b.max)
                );
            }
            if !b.fits_step(value) {
                bail!("{key} goes in steps of {}", number_text(b.step));
            }
        }
        if self.output.min_tokens > self.output.max_tokens {
            bail!("output: min_tokens cannot exceed max_tokens");
        }
        if self.output.search_high_percent + self.output.search_rest_percent > 100 {
            bail!("output: search_high_percent + search_rest_percent cannot exceed 100");
        }
        validate_exclude(&self.search.exclude)?;
        if !matches!(self.ui.language.as_str(), "es" | "en") {
            bail!("ui.language must be \"es\" or \"en\"");
        }
        let s = &self.sessions;
        if !SESSIONS_MB.contains(&s.budget_mb) {
            bail!(
                "sessions.budget_mb must be between {} and {}",
                SESSIONS_MB.start(),
                SESSIONS_MB.end()
            );
        }
        if s.max_blocks == 0 || s.max_minutes == 0 {
            bail!("sessions: max_blocks and max_minutes must be greater than 0");
        }
        validate_sessions_cloud(&self.sessions_cloud)
    }

    /// Carga la config de usuario (`user_dir/unicorn.toml`) y la del proyecto más cercana a
    /// `start` (`.unicorn/unicorn.toml` hacia arriba, sin contar la carpeta de usuario).
    pub fn load_from(user_dir: Option<&Path>, start: &Path) -> Result<Self> {
        Self::load_files(
            user_dir.map(|d| d.join(FILE)),
            project_file(start, user_dir),
        )
    }

    /// Como [`load_from`](Self::load_from), con la carpeta de usuario de Unicorn.
    pub fn load(start: &Path) -> Result<Self> {
        Self::load_from(user_dir().as_deref(), start)
    }

    /// Solo el `unicorn.toml` del usuario, sin proyecto: lo que es de toda la instalación
    /// (`[semantic]`) y lo que lee el Manager.
    pub fn load_user() -> Result<Self> {
        Self::load_files(user_dir().map(|d| d.join(FILE)), None)
    }

    /// Lee y combina las capas que existen. Un error queda en el registro de diagnóstico: hay
    /// quien llama y sigue sin config (`.ok()`), y el motivo se perdería.
    fn load_files(user: Option<PathBuf>, project: Option<PathBuf>) -> Result<Self> {
        let loaded = Self::parse_files(user.as_deref(), project.as_deref());
        if loaded.is_err() {
            crate::dev_log!(
                config,
                invalid {
                    user,
                    project,
                    error: crate::devlog::error(&loaded),
                }
            );
        }
        loaded
    }

    fn parse_files(user: Option<&Path>, project: Option<&Path>) -> Result<Self> {
        let user = read_file(user)?;
        let project = read_file(project)?;
        Self::parse(user.as_deref(), project.as_deref(), system_language())
    }
}

/// El texto de un `unicorn.toml`, si existe.
fn read_file(path: Option<&Path>) -> Result<Option<String>> {
    path.filter(|p| p.is_file())
        .map(|p| std::fs::read_to_string(p).with_context(|| p.display().to_string()))
        .transpose()
}

/// Cambia `[sessions] args` en el `unicorn.toml` del usuario (lo usa la corrida al bajar un
/// escalón de la calibración). El resto del archivo se conserva; los comentarios no, como cuando
/// lo escribe el Manager.
pub fn save_sessions_args(args: &[String]) -> Result<()> {
    let dir = user_dir().context("no user folder")?;
    save_sessions_args_in(&dir, args)
}

pub(super) fn save_sessions_args_in(dir: &Path, args: &[String]) -> Result<()> {
    let path = dir.join(FILE);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut table: toml::Table =
        toml::from_str(&text).with_context(|| format!("invalid {}", path.display()))?;
    let sessions = table
        .entry("sessions")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    let toml::Value::Table(sessions) = sessions else {
        bail!("[sessions] in {} is not a table", path.display());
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

pub(super) fn nearest_project_file(start: &Path, skip: &[&Path]) -> Option<PathBuf> {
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
