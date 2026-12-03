//! `unicorn.toml`: topes de salida, ejecución de herramientas, strikes y web.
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
//!
//! [run]
//! max_lines = 5000        # líneas de la salida de la herramienta que se leen
//! timeout_secs = 20
//!
//! [strikes]
//! empty = 2
//! weak = 3
//!
//! [web]
//! language = "es-AR"
//! sources = ["wikipedia", "arxiv"]
//! candidates = 10
//! timeout_secs = 5
//! page_bytes = 1048576
//! content_tokens = 600   # texto de la página o de los extractos
//! footer_tokens = 50     # pie: lo omitido y los enlaces relacionados
//! [web.keys]              # id de cada key en el almacén seguro (ver `sources::keys`)
//! brave = "UNICORN_KEY_BRAVE"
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
}

impl Default for Output {
    fn default() -> Self {
        Self {
            content_tokens: 800,
            total_tokens: 1100,
            max_candidates: 10,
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
}

impl Default for WebLimits {
    fn default() -> Self {
        Self {
            candidates: 10,
            timeout: Duration::from_secs(5),
            page_bytes: 1024 * 1024,
            content_tokens: 600,
            footer_tokens: 50,
        }
    }
}

/// Sección `[web]` resuelta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebConfig {
    /// Idioma/región (`es-AR`); por defecto el del sistema operativo.
    pub language: String,
    /// Fuentes web activas; `None` = no se configuró (valen las preseteadas).
    pub sources: Option<Vec<String>>,
    pub limits: WebLimits,
    /// Id de la key de cada fuente que la pide (`brave` → `UNICORN_KEY_BRAVE`); la que no
    /// figura usa el id por defecto de la fuente.
    pub keys: BTreeMap<String, String>,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            language: DEFAULT_LANGUAGE.to_owned(),
            sources: None,
            limits: WebLimits::default(),
            keys: BTreeMap::new(),
        }
    }
}

/// Idioma de lo que lee la persona (`unicorn admin stats`): `es` o `en`. Lo que lee la IA
/// (skill, MCP, salida de búsqueda) es siempre inglés.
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

/// `es` si el idioma empieza con `es` (`es-AR`, `es_ES`), si no `en`.
fn ui_language(lang: &str) -> String {
    let lang = lang.trim().to_ascii_lowercase();
    if lang.starts_with("es") { "es" } else { "en" }.to_owned()
}

/// Configuración resuelta de `unicorn.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    pub output: Output,
    pub run: Run,
    pub strikes: Strikes,
    pub web: WebConfig,
    pub ui: Ui,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutput {
    content_tokens: Option<usize>,
    total_tokens: Option<usize>,
    max_candidates: Option<usize>,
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
    sources: Option<Vec<String>>,
    candidates: Option<usize>,
    timeout_secs: Option<f64>,
    page_bytes: Option<usize>,
    content_tokens: Option<usize>,
    footer_tokens: Option<usize>,
    #[serde(default)]
    keys: BTreeMap<String, String>,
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
}

impl Layer {
    /// Esta capa gana sobre `base`, campo a campo.
    fn over(self, base: Self) -> Self {
        let mut keys = base.web.keys;
        keys.extend(self.web.keys);
        Self {
            output: RawOutput {
                content_tokens: self.output.content_tokens.or(base.output.content_tokens),
                total_tokens: self.output.total_tokens.or(base.output.total_tokens),
                max_candidates: self.output.max_candidates.or(base.output.max_candidates),
            },
            run: RawRun {
                max_lines: self.run.max_lines.or(base.run.max_lines),
                timeout_secs: self.run.timeout_secs.or(base.run.timeout_secs),
            },
            strikes: RawStrikes {
                empty: self.strikes.empty.or(base.strikes.empty),
                weak: self.strikes.weak.or(base.strikes.weak),
            },
            web: RawWeb {
                language: self.web.language.or(base.web.language),
                sources: self.web.sources.or(base.web.sources),
                candidates: self.web.candidates.or(base.web.candidates),
                timeout_secs: self.web.timeout_secs.or(base.web.timeout_secs),
                page_bytes: self.web.page_bytes.or(base.web.page_bytes),
                content_tokens: self.web.content_tokens.or(base.web.content_tokens),
                footer_tokens: self.web.footer_tokens.or(base.web.footer_tokens),
                keys,
            },
            ui: RawUi {
                language: self.ui.language.or(base.ui.language),
            },
        }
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
        let raw = layer(project, "del proyecto")?.over(layer(user, "del usuario")?);
        let d = Config::default();
        let ui = Ui {
            language: raw
                .ui
                .language
                .as_deref()
                .or(locale.as_deref())
                .map_or_else(|| d.ui.language.clone(), ui_language),
        };
        let cfg = Config {
            ui,
            output: Output {
                content_tokens: raw.output.content_tokens.unwrap_or(d.output.content_tokens),
                total_tokens: raw.output.total_tokens.unwrap_or(d.output.total_tokens),
                max_candidates: raw.output.max_candidates.unwrap_or(d.output.max_candidates),
            },
            run: Run {
                max_lines: raw.run.max_lines.unwrap_or(d.run.max_lines),
                timeout: secs(raw.run.timeout_secs, d.run.timeout, "run.timeout_secs")?,
            },
            strikes: Strikes {
                empty: raw.strikes.empty.unwrap_or(d.strikes.empty),
                weak: raw.strikes.weak.unwrap_or(d.strikes.weak),
            },
            web: WebConfig {
                language: raw
                    .web
                    .language
                    .or(locale)
                    .unwrap_or_else(|| DEFAULT_LANGUAGE.to_owned()),
                sources: raw.web.sources,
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
                },
                keys: raw.web.keys,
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
        if self.strikes.empty == 0 || self.strikes.weak == 0 {
            bail!("strikes: empty y weak deben ser mayores que 0");
        }
        let w = &self.web.limits;
        if w.candidates == 0 || w.page_bytes == 0 || w.content_tokens == 0 {
            bail!("web: candidates, page_bytes y content_tokens deben ser mayores que 0");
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

/// Carpeta de usuario con `unicorn.toml`: la redirigida por `UNICORN_HOME`, la instalación
/// o `~/.unicorn`.
fn user_dir() -> Option<PathBuf> {
    crate::index::home_override()
        .or_else(crate::neural::installation_home)
        .or_else(crate::index::user_dir)
}

/// `.unicorn/unicorn.toml` más cercano a `start`, subiendo; ignora la carpeta de usuario.
fn project_file(start: &Path, user_dir: Option<&Path>) -> Option<PathBuf> {
    let start = crate::index::absolute(start);
    let start = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start
    };
    start
        .ancestors()
        .map(|dir| dir.join(DIR_NAME))
        .filter(|dir| Some(dir.as_path()) != user_dir)
        .map(|dir| dir.join(FILE))
        .find(|file| file.is_file())
}

/// Idioma/región del sistema (`LC_ALL`/`LANG` en Unix, locale de usuario en Windows).
#[cfg(feature = "web")]
fn system_language() -> Option<String> {
    sys_locale::get_locale()
}

/// Sin el feature `web` no hay fuentes web que usen el idioma.
#[cfg(not(feature = "web"))]
fn system_language() -> Option<String> {
    None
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
        assert_eq!(cfg.web.sources, None);
        assert_eq!(cfg.web.limits, WebLimits::default());
        assert_eq!(Config::parse(None, None, None).unwrap().web.language, "en");
    }

    #[test]
    fn ui_language_from_file_locale_or_english() {
        let ui = |user: Option<&str>, locale: Option<&str>| {
            Config::parse(user, None, locale.map(str::to_owned))
                .unwrap()
                .ui
                .language
        };
        assert_eq!(
            ui(
                Some(
                    "[ui]
language = \"es\"
"
                ),
                Some("en-US")
            ),
            "es"
        );
        assert_eq!(
            ui(
                Some(
                    "[ui]
language = \"en\"
"
                ),
                Some("es-AR")
            ),
            "en"
        );
        assert_eq!(ui(None, Some("es_ES")), "es");
        assert_eq!(ui(None, Some("fr-FR")), "en");
        assert_eq!(ui(None, None), "en");
    }

    #[test]
    fn project_wins_field_by_field() {
        let user = "[output]\ncontent_tokens = 500\ntotal_tokens = 900\n[web]\nlanguage = \"es\"\nsources = [\"wikipedia\"]\n[web.keys]\nbrave = \"A\"\nother = \"B\"";
        let project = "[output]\ntotal_tokens = 2000\n[strikes]\nweak = 4\n[web]\ncandidates = 7\ntimeout_secs = 2.5\n[web.keys]\nbrave = \"C\"";
        let cfg = Config::parse(Some(user), Some(project), Some("en".into())).unwrap();
        assert_eq!(cfg.output.content_tokens, 500);
        assert_eq!(cfg.output.total_tokens, 2000);
        assert_eq!(cfg.strikes.weak, 4);
        assert_eq!(cfg.strikes.empty, 2);
        assert_eq!(cfg.web.language, "es");
        assert_eq!(cfg.web.sources, Some(vec!["wikipedia".to_owned()]));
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
        ] {
            assert!(Config::parse(None, Some(bad), None).is_err(), "{bad}");
        }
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
        std::fs::write(
            user.join(FILE),
            "[web]\nlanguage = \"fr\"\nsources = [\"arxiv\"]",
        )
        .unwrap();
        std::fs::write(
            project.join(DIR_NAME).join(FILE),
            "[web]\nlanguage = \"de\"",
        )
        .unwrap();

        let cfg = Config::load_from(Some(&user), &deep).unwrap();
        assert_eq!(cfg.web.language, "de");
        assert_eq!(cfg.web.sources, Some(vec!["arxiv".to_owned()]));

        let without_project = Config::load_from(Some(&user), &root).unwrap();
        assert_eq!(without_project.web.language, "fr");
        std::fs::remove_dir_all(&root).ok();
    }
}
