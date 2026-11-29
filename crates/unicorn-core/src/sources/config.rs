//! `sources.toml`: fuentes web activas, idioma/región, límites y servidores MCP.
//!
//! Se lee de `<home de Unicorn>/sources.toml` (usuario) y `.unicorn/sources.toml` del
//! proyecto; el del proyecto gana campo a campo, y los servidores MCP, por nombre.
//!
//! ```toml
//! language = "es-AR"
//! web = ["wikipedia", "arxiv"]
//!
//! [limits]
//! candidates = 10
//! timeout_s = 5
//! page_bytes = 1048576
//!
//! [keys]                    # id de cada key en el almacén seguro (ver `keys`)
//! brave = "UNICORN_KEY_BRAVE"
//!
//! [mcp.docs]
//! command = "npx"
//! args = ["-y", "docs-mcp"]
//! env = { DOCS_TOKEN = "key:UNICORN_KEY_DOCS" }   # o el valor, o `${VAR}`
//!
//! [mcp.docs.mapping]        # corrige la heurística de búsqueda y de resultados
//! tool = "search_docs"
//! query_param = "query"
//! title = "fields.summary"
//!
//! [mcp.jira]                # sin `command`: usa la definición de la config de un cliente
//! ```
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::index::DIR_NAME;

pub const FILE: &str = "sources.toml";

const DEFAULT_CANDIDATES: usize = 10;
const DEFAULT_PAGE_BYTES: usize = 1024 * 1024;
const DEFAULT_LANGUAGE: &str = "en";

/// Límites por fuente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Candidatos máximos por fuente.
    pub candidates: usize,
    pub timeout: Duration,
    /// Tamaño máximo de una página descargada.
    pub page_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            candidates: DEFAULT_CANDIDATES,
            timeout: super::DEFAULT_TIMEOUT,
            page_bytes: DEFAULT_PAGE_BYTES,
        }
    }
}

/// Correcciones al mapeo heurístico de un servidor MCP (todo opcional).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpMapping {
    /// Herramienta de búsqueda a usar.
    pub tool: Option<String>,
    /// Parámetro de texto de la consulta.
    pub query_param: Option<String>,
    /// Herramienta y parámetro con los que `read` pide el documento completo.
    pub read_tool: Option<String>,
    pub read_param: Option<String>,
    /// Campos del JSON de cada resultado (admiten rutas con puntos: `fields.summary`).
    pub title: Option<String>,
    pub id: Option<String>,
    pub url: Option<String>,
    pub description: Option<String>,
}

/// Servidor MCP externo: se arranca tal cual con su comando, args y `env`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServer {
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub mapping: McpMapping,
}

/// Entrada `[mcp.<nombre>]` de `sources.toml`. Con `command` define el servidor entero. Sin
/// `command` solo referencia el de la configuración de un cliente (así el `env` secreto no se
/// copia al archivo): corrige su `mapping` y su `env` pisa el del cliente (para `key:ID`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpEntry {
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub mapping: McpMapping,
}

impl McpEntry {
    /// El servidor definido por la entrada, o `None` si solo referencia el de un cliente.
    pub fn server(&self) -> Option<McpServer> {
        Some(McpServer {
            command: self.command.clone()?,
            args: self.args.clone(),
            env: self.env.clone(),
            mapping: self.mapping.clone(),
        })
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLimits {
    candidates: Option<usize>,
    timeout_s: Option<f64>,
    page_bytes: Option<usize>,
}

/// Una capa del archivo (usuario o proyecto), antes de fusionar.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layer {
    language: Option<String>,
    web: Option<Vec<String>>,
    #[serde(default)]
    limits: RawLimits,
    /// Fuente → id de su key.
    #[serde(default)]
    keys: BTreeMap<String, String>,
    #[serde(default)]
    mcp: Option<BTreeMap<String, McpEntry>>,
}

impl Layer {
    /// Esta capa gana sobre `base`.
    fn over(self, base: Self) -> Self {
        let mcp = match (base.mcp, self.mcp) {
            (Some(mut base), Some(top)) => {
                base.extend(top);
                Some(base)
            }
            (base, top) => top.or(base),
        };
        let mut keys = base.keys;
        keys.extend(self.keys);
        Self {
            language: self.language.or(base.language),
            web: self.web.or(base.web),
            limits: RawLimits {
                candidates: self.limits.candidates.or(base.limits.candidates),
                timeout_s: self.limits.timeout_s.or(base.limits.timeout_s),
                page_bytes: self.limits.page_bytes.or(base.limits.page_bytes),
            },
            keys,
            mcp,
        }
    }
}

/// Configuración resuelta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcesConfig {
    /// Idioma/región (`es-AR`); por defecto el del sistema operativo.
    pub language: String,
    /// Fuentes web activas; `None` = no se configuró (valen las preseteadas).
    pub web: Option<Vec<String>>,
    pub limits: Limits,
    /// Id de la key de cada fuente que la pide (`brave` → `UNICORN_KEY_BRAVE`); la que no
    /// figura usa el id por defecto de la fuente.
    pub keys: BTreeMap<String, String>,
    /// Servidores MCP elegidos; `None` = ningún archivo define `mcp` (valen todos los que
    /// declaran los clientes). Con la clave, aunque vacía, solo se ofrecen estos.
    pub mcp: Option<BTreeMap<String, McpEntry>>,
}

impl SourcesConfig {
    /// Fusiona usuario y proyecto (el texto de cada `sources.toml`, si existe).
    /// `locale` es el idioma del sistema, que vale cuando ningún archivo fija `language`.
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
        let merged = layer(project, "del proyecto")?.over(layer(user, "del usuario")?);
        let cfg = Self::resolve(merged, locale);
        cfg.validate()?;
        Ok(cfg)
    }

    /// Carga la config de usuario (`user_dir/sources.toml`) y la del proyecto más cercana
    /// a `start` (`.unicorn/sources.toml` hacia arriba, sin contar la carpeta de usuario).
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

    fn resolve(layer: Layer, locale: Option<String>) -> Self {
        let defaults = Limits::default();
        Self {
            language: layer
                .language
                .or(locale)
                .unwrap_or_else(|| DEFAULT_LANGUAGE.to_owned()),
            web: layer.web,
            limits: Limits {
                candidates: layer.limits.candidates.unwrap_or(defaults.candidates),
                timeout: layer
                    .limits
                    .timeout_s
                    .map_or(defaults.timeout, Duration::from_secs_f64),
                page_bytes: layer.limits.page_bytes.unwrap_or(defaults.page_bytes),
            },
            keys: layer.keys,
            mcp: layer.mcp,
        }
    }

    fn validate(&self) -> Result<()> {
        let limits = &self.limits;
        if limits.candidates == 0 || limits.page_bytes == 0 || limits.timeout.is_zero() {
            bail!("limits: candidates, timeout_s y page_bytes deben ser mayores que 0");
        }
        if let Some((source, _)) = self.keys.iter().find(|(_, id)| id.trim().is_empty()) {
            bail!("keys.{source}: el id de la key está vacío");
        }
        for (name, entry) in self.mcp.iter().flatten() {
            match &entry.command {
                Some(command) if command.trim().is_empty() => bail!("mcp.{name}: `command` vacío"),
                None if !entry.args.is_empty() => bail!("mcp.{name}: `args` requiere `command`"),
                _ => {}
            }
        }
        Ok(())
    }
}

/// Carpeta de usuario con `sources.toml`: la redirigida por `UNICORN_HOME`, la instalación
/// o `~/.unicorn`.
fn user_dir() -> Option<PathBuf> {
    crate::index::home_override()
        .or_else(crate::neural::installation_home)
        .or_else(crate::index::user_dir)
}

/// `.unicorn/sources.toml` más cercano a `start`, subiendo; ignora la carpeta de usuario.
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
        let cfg = SourcesConfig::parse(None, None, Some("es-AR".into())).unwrap();
        assert_eq!(cfg.language, "es-AR");
        assert_eq!(cfg.web, None);
        assert_eq!(cfg.limits.candidates, 10);
        assert_eq!(cfg.limits.timeout, Duration::from_secs(5));
        assert_eq!(cfg.limits.page_bytes, 1 << 20);
        assert_eq!(
            SourcesConfig::parse(None, None, None).unwrap().language,
            "en"
        );
    }

    #[test]
    fn project_wins_field_by_field() {
        let user = r#"
language = "es"
web = ["wikipedia", "arxiv"]
[limits]
candidates = 4
timeout_s = 2.5
[mcp.docs]
command = "docs-user"
[mcp.otro]
command = "otro"
"#;
        let project = r#"
web = ["hackernews"]
[limits]
candidates = 7
[mcp.docs]
command = "docs-proyecto"
args = ["--x"]
env = { TOKEN = "t" }
[mcp.docs.mapping]
tool = "buscar"
"#;
        let cfg = SourcesConfig::parse(Some(user), Some(project), Some("en".into())).unwrap();
        assert_eq!(cfg.language, "es");
        assert_eq!(cfg.web, Some(vec!["hackernews".to_owned()]));
        assert_eq!(cfg.limits.candidates, 7);
        assert_eq!(cfg.limits.timeout, Duration::from_millis(2500));
        assert_eq!(
            cfg.mcp.as_ref().unwrap()["otro"].command.as_deref(),
            Some("otro")
        );
        let docs = &cfg.mcp.as_ref().unwrap()["docs"];
        assert_eq!(docs.command.as_deref(), Some("docs-proyecto"));
        assert_eq!(docs.args, ["--x"]);
        assert_eq!(docs.env["TOKEN"], "t");
        assert_eq!(docs.mapping.tool.as_deref(), Some("buscar"));
    }

    #[test]
    fn key_ids_merge_by_source_with_the_project_winning() {
        let user = "[keys]\nbrave = \"A\"\nother = \"B\"";
        let project = "[keys]\nbrave = \"C\"";
        let cfg = SourcesConfig::parse(Some(user), Some(project), None).unwrap();
        assert_eq!(cfg.keys["brave"], "C");
        assert_eq!(cfg.keys["other"], "B");
        assert!(
            SourcesConfig::parse(None, None, None)
                .unwrap()
                .keys
                .is_empty()
        );
    }

    #[test]
    fn rejects_unknown_fields_and_bad_limits() {
        assert!(SourcesConfig::parse(Some("typo = 1"), None, None).is_err());
        assert!(SourcesConfig::parse(None, Some("[limits]\ncandidates = 0"), None).is_err());
        assert!(SourcesConfig::parse(None, Some("[limits]\ntimeout_s = 0"), None).is_err());
        assert!(SourcesConfig::parse(None, Some("[mcp.x]\ncommand = \" \""), None).is_err());
        assert!(SourcesConfig::parse(None, Some("[keys]\nbrave = \"\""), None).is_err());
        // Sin `command`, `args` no tiene a qué aplicarse; `env` sí (pisa el del cliente).
        assert!(SourcesConfig::parse(None, Some("[mcp.x]\nargs = [\"a\"]"), None).is_err());
        let env_only = "[mcp.x.env]\nT = \"key:UNICORN_KEY_X\"";
        assert!(SourcesConfig::parse(None, Some(env_only), None).is_ok());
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
        std::fs::write(user.join(FILE), "language = \"fr\"\nweb = [\"arxiv\"]").unwrap();
        std::fs::write(project.join(DIR_NAME).join(FILE), "language = \"de\"").unwrap();

        let cfg = SourcesConfig::load_from(Some(&user), &deep).unwrap();
        assert_eq!(cfg.language, "de");
        assert_eq!(cfg.web, Some(vec!["arxiv".to_owned()]));

        let without_project = SourcesConfig::load_from(Some(&user), &root).unwrap();
        assert_eq!(without_project.language, "fr");
        std::fs::remove_dir_all(&root).ok();
    }
}
