//! Descubrimiento de servidores MCP en la configuración de los clientes de IA (solo lectura).
//!
//! Las rutas y formatos replican `installer/mcpconfig.go` (`mcpSpecs`). Cada cliente puede
//! tener un archivo del proyecto y otro del usuario; si el mismo nombre aparece en varios,
//! gana el primero según este orden fijo:
//!
//! 1. Claude Code: `.mcp.json` del proyecto; luego, por perfil (`CLAUDE_CONFIG_DIR` o
//!    `~/.claude` primero, después los demás `~/.claude*` por nombre), los servidores del
//!    proyecto en su `.claude.json` y los globales.
//! 2. Codex, Cursor, GitHub Copilot, OpenCode, Gemini CLI, Qwen Code y Antigravity, en ese
//!    orden y, dentro de cada uno, el archivo del proyecto antes que el del usuario.
//!
//! La entrada `unicorn` se descarta. Las remotas (`url`, `type: http|sse`) se informan como
//! [`Definition::Remote`]: solo se usa stdio.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::index::DIR_NAME;
use crate::sources::McpServer;

/// Nombre de la entrada de Unicorn en las configuraciones de los clientes.
const SELF_NAME: &str = "unicorn";

/// Tipos de entrada que no son un proceso local.
const REMOTE_TYPES: [&str; 4] = ["http", "sse", "streamable-http", "remote"];

/// Claves que delatan un servidor remoto cuando no hay `command`.
const URL_KEYS: [&str; 3] = ["url", "httpUrl", "serverUrl"];

/// Variables de entorno que mueven la carpeta de configuración de un cliente.
const HOME_VARS: [&str; 4] = [
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "GEMINI_CLI_HOME",
    "QWEN_HOME",
];

/// Servidor MCP hallado en la configuración de un cliente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Definition {
    Stdio(Box<McpServer>),
    Remote,
}

/// Entorno del que salen las rutas de las configuraciones: el home del usuario y las
/// variables que redirigen la carpeta de cada cliente. Inyectable para que los tests no
/// lean configuraciones reales.
#[derive(Debug, Clone, Default)]
pub struct ClientEnv {
    pub home: Option<PathBuf>,
    /// Valor de cada variable de [`HOME_VARS`] que esté definida.
    pub vars: BTreeMap<String, PathBuf>,
    /// Variables de entorno con las que se expanden los `${VAR}` de las definiciones.
    pub variables: BTreeMap<String, String>,
}

impl ClientEnv {
    /// El del proceso: `USERPROFILE` (Windows) o `HOME`, más las variables de cada cliente.
    pub fn from_process() -> Self {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Self {
            home: var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }),
            vars: HOME_VARS
                .iter()
                .filter_map(|name| Some(((*name).to_owned(), var(name)?)))
                .collect(),
            variables: std::env::vars().collect(),
        }
    }
}

#[derive(Clone, Copy)]
enum Format {
    Json,
    Toml,
}

/// Con la variable `var` definida, la configuración de usuario que está bajo `dir` pasa a
/// `<variable>/<subdir>/<resto>`.
struct HomeVar {
    var: &'static str,
    dir: &'static str,
    subdir: &'static str,
}

/// Dónde guarda un cliente sus servidores MCP.
struct Client {
    format: Format,
    /// Relativo al proyecto.
    project: Option<&'static str>,
    /// Relativo al home del usuario.
    user: Option<&'static str>,
    /// Ruta del objeto (o tabla) que contiene los servidores.
    root: &'static [&'static str],
    home_var: Option<HomeVar>,
}

const fn client(
    format: Format,
    project: Option<&'static str>,
    user: Option<&'static str>,
    root: &'static [&'static str],
) -> Client {
    Client {
        format,
        project,
        user,
        root,
        home_var: None,
    }
}

const fn json(
    project: Option<&'static str>,
    user: Option<&'static str>,
    root: &'static [&'static str],
) -> Client {
    client(Format::Json, project, user, root)
}

impl Client {
    const fn home_var(
        mut self,
        var: &'static str,
        dir: &'static str,
        subdir: &'static str,
    ) -> Self {
        self.home_var = Some(HomeVar { var, dir, subdir });
        self
    }

    /// Archivo de usuario, con la carpeta redirigida si la variable está definida.
    fn user_file(&self, env: &ClientEnv) -> Option<PathBuf> {
        let rel = self.user?;
        if let Some(HomeVar { var, dir, subdir }) = &self.home_var
            && let Some(base) = env.vars.get(*var)
            && let Some(rest) = rel.strip_prefix(dir).and_then(|r| r.strip_prefix('/'))
        {
            return Some(base.join(subdir).join(rest));
        }
        Some(env.home.as_ref()?.join(rel))
    }
}

/// Los clientes, en el orden de prioridad (Claude Code va aparte: tiene perfiles).
const CLIENTS: [Client; 7] = [
    client(
        Format::Toml,
        Some(".codex/config.toml"),
        Some(".codex/config.toml"),
        &["mcp_servers"],
    )
    .home_var("CODEX_HOME", ".codex", ""),
    json(
        Some(".cursor/mcp.json"),
        Some(".cursor/mcp.json"),
        &["mcpServers"],
    ),
    json(Some(".vscode/mcp.json"), None, &["servers"]),
    json(
        Some("opencode.json"),
        Some(".config/opencode/opencode.json"),
        &["mcp", "servers"],
    ),
    json(
        Some(".gemini/settings.json"),
        Some(".gemini/settings.json"),
        &["mcpServers"],
    )
    .home_var("GEMINI_CLI_HOME", ".gemini", ".gemini"),
    json(
        Some(".qwen/settings.json"),
        Some(".qwen/settings.json"),
        &["mcpServers"],
    )
    .home_var("QWEN_HOME", ".qwen", ""),
    json(
        Some(".agents/mcp_config.json"),
        Some(".gemini/config/mcp_config.json"),
        &["mcpServers"],
    ),
];

/// Los servidores MCP que declaran los clientes, por nombre. `start` está dentro del proyecto
/// (un archivo cuenta por su carpeta); sus archivos se buscan en la raíz del proyecto.
pub fn discover(env: &ClientEnv, start: &Path) -> BTreeMap<String, Definition> {
    let start = crate::index::absolute(start);
    let start = if start.is_file() {
        start.parent().map(Path::to_path_buf).unwrap_or(start)
    } else {
        start
    };
    let root = project_root(&start);
    let mut found = BTreeMap::new();
    let mut add = |servers: Vec<(String, Definition)>| {
        for (name, definition) in servers {
            if name != SELF_NAME {
                found.entry(name).or_insert(definition);
            }
        }
    };

    add(project_servers(
        root,
        ".mcp.json",
        Format::Json,
        &["mcpServers"],
    ));
    for file in claude_files(env) {
        let Some(config) = read(&file, Format::Json) else {
            continue;
        };
        add(claude_project_servers(&config, &start));
        add(servers_at(&config, &["mcpServers"]));
    }
    for client in &CLIENTS {
        if let Some(rel) = client.project {
            add(project_servers(root, rel, client.format, client.root));
        }
        if let Some(config) = client.user_file(env).and_then(|f| read(&f, client.format)) {
            add(servers_at(&config, client.root));
        }
    }
    found
}

/// Archivo de un cliente en la raíz del proyecto.
fn project_servers(
    root: &Path,
    rel: &str,
    format: Format,
    path: &[&str],
) -> Vec<(String, Definition)> {
    read(&root.join(rel), format).map_or_else(Vec::new, |config| servers_at(&config, path))
}

/// Raíz del proyecto: la carpeta ascendente más cercana con `.git` o `.unicorn`; sin ella,
/// `start`. Así no se leen archivos de proyecto de carpetas ajenas (el home, por ejemplo).
fn project_root(start: &Path) -> &Path {
    let is_root = |dir: &&Path| dir.join(".git").exists() || dir.join(DIR_NAME).exists();
    start.ancestors().find(is_root).unwrap_or(start)
}

/// Un `.claude.json` por perfil: el de `CLAUDE_CONFIG_DIR` (o `~/.claude`) primero y después
/// cada `~/.claude*` que tenga uno. El de `~/.claude` vive en `~/.claude.json`.
fn claude_files(env: &ClientEnv) -> Vec<PathBuf> {
    let default = env.home.as_ref().map(|home| home.join(".claude"));
    let primary = env
        .vars
        .get("CLAUDE_CONFIG_DIR")
        .cloned()
        .or(default.clone());
    let mut profiles: Vec<PathBuf> = primary.into_iter().collect();
    if let Some(home) = &env.home {
        let mut others: Vec<PathBuf> = std::fs::read_dir(home)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".claude"))
            .map(|e| e.path())
            .filter(|dir| dir.join(".claude.json").is_file() && !profiles.contains(dir))
            .collect();
        others.sort();
        profiles.extend(others);
    }
    profiles
        .into_iter()
        .map(|dir| match (&env.home, &default) {
            (Some(home), Some(d)) if &dir == d => home.join(".claude.json"),
            _ => dir.join(".claude.json"),
        })
        .collect()
}

/// Servidores del proyecto en `projects.<ruta>.mcpServers` de un `.claude.json`: los de
/// `start` o de la carpeta ascendente más cercana que figure.
fn claude_project_servers(config: &Value, start: &Path) -> Vec<(String, Definition)> {
    let Some(projects) = config.get("projects").and_then(Value::as_object) else {
        return vec![];
    };
    let by_key: BTreeMap<String, &Value> = projects
        .iter()
        .map(|(path, entry)| (path_key(Path::new(path)), entry))
        .collect();
    start
        .ancestors()
        .find_map(|dir| by_key.get(&path_key(dir)))
        .map_or_else(Vec::new, |entry| servers_at(entry, &["mcpServers"]))
}

/// Clave comparable de una ruta: `/` como separador, sin barra final y, en Windows, sin
/// distinguir mayúsculas (así `C:\a` y `c:/a` coinciden).
fn path_key(path: &Path) -> String {
    let key = path.to_string_lossy().replace('\\', "/");
    let key = key.trim_end_matches('/');
    if cfg!(windows) {
        key.to_lowercase()
    } else {
        key.to_owned()
    }
}

fn read(path: &Path, format: Format) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    match format {
        Format::Json => serde_json::from_str(text).ok(),
        Format::Toml => toml::from_str(text).ok(),
    }
}

/// Entradas del objeto que está en `root` dentro de `config`.
fn servers_at(config: &Value, root: &[&str]) -> Vec<(String, Definition)> {
    let node = root.iter().try_fold(config, |node, key| node.get(key));
    node.and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, entry)| Some((name.clone(), definition(entry)?)))
        .collect()
}

/// Lee una entrada (formas de Claude/Cursor, de Copilot, de OpenCode y de Codex). Las que el
/// cliente tiene apagadas o no se entienden se descartan.
fn definition(entry: &Value) -> Option<Definition> {
    let entry = entry.as_object()?;
    let off = entry.get("disabled").and_then(Value::as_bool) == Some(true)
        || entry.get("enabled").and_then(Value::as_bool) == Some(false);
    if off {
        return None;
    }
    let kind = entry
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let remote = REMOTE_TYPES.contains(&kind.as_str())
        || (!entry.contains_key("command") && URL_KEYS.iter().any(|k| entry.contains_key(*k)));
    if remote {
        return Some(Definition::Remote);
    }

    let strings = |value: Option<&Value>| -> Vec<String> {
        value
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    };
    // OpenCode guarda comando y argumentos juntos en un arreglo.
    let (command, args) = match entry.get("command")? {
        Value::String(command) => (command.clone(), strings(entry.get("args"))),
        parts @ Value::Array(_) => {
            let mut parts = strings(Some(parts)).into_iter();
            (parts.next()?, parts.collect())
        }
        _ => return None,
    };
    if command.trim().is_empty() {
        return None;
    }
    let env = ["env", "environment"]
        .iter()
        .find_map(|key| entry.get(*key)?.as_object())
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| match value {
            Value::String(text) => Some((name.clone(), text.clone())),
            Value::Number(_) | Value::Bool(_) => Some((name.clone(), value.to_string())),
            _ => None,
        })
        .collect();
    Some(Definition::Stdio(Box::new(McpServer {
        command,
        args,
        env,
        mapping: Default::default(),
    })))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// Carpeta temporal con un home y un proyecto, que se borra al soltarla.
    struct Sandbox {
        root: PathBuf,
    }

    impl Sandbox {
        fn new(label: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("unicorn-mcp-{label}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("home")).unwrap();
            fs::create_dir_all(root.join("proj/src")).unwrap();
            fs::create_dir_all(root.join("proj/.git")).unwrap();
            Self { root }
        }

        fn home(&self) -> PathBuf {
            self.root.join("home")
        }

        fn project(&self) -> PathBuf {
            self.root.join("proj")
        }

        fn write(&self, rel: &str, text: &str) {
            let path = self.root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn env(&self) -> ClientEnv {
            ClientEnv {
                home: Some(self.home()),
                ..Default::default()
            }
        }

        fn discover(&self, env: &ClientEnv) -> BTreeMap<String, Definition> {
            discover(env, &self.project().join("src"))
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn stdio(found: &BTreeMap<String, Definition>, name: &str) -> McpServer {
        match &found[name] {
            Definition::Stdio(server) => (**server).clone(),
            Definition::Remote => panic!("`{name}` es remoto"),
        }
    }

    #[test]
    fn reads_claude_global_and_project_servers_and_skips_unicorn() {
        let sb = Sandbox::new("claude");
        let project = path_key(&sb.project());
        sb.write(
            "home/.claude.json",
            &format!(
                r#"{{
                "mcpServers": {{
                    "jira": {{"command": "jira-mcp", "args": ["--x"], "env": {{"TOKEN": "t", "N": 3}}}},
                    "unicorn": {{"command": "unicorn", "args": ["mcp"]}},
                    "web": {{"type": "http", "url": "https://x.test/mcp"}},
                    "sse": {{"url": "https://x.test/sse"}},
                    "off": {{"command": "x", "disabled": true}}
                }},
                "projects": {{
                    "{project}": {{"mcpServers": {{"docs": {{"command": "docs-mcp"}}}}}},
                    "/otro/proyecto": {{"mcpServers": {{"ajeno": {{"command": "z"}}}}}}
                }}
            }}"#
            ),
        );
        let found = sb.discover(&sb.env());
        let jira = stdio(&found, "jira");
        assert_eq!(jira.command, "jira-mcp");
        assert_eq!(jira.args, ["--x"]);
        assert_eq!(jira.env["TOKEN"], "t");
        assert_eq!(jira.env["N"], "3");
        assert_eq!(stdio(&found, "docs").command, "docs-mcp");
        assert_eq!(found["web"], Definition::Remote);
        assert_eq!(found["sse"], Definition::Remote);
        for hidden in ["unicorn", "off", "ajeno"] {
            assert!(!found.contains_key(hidden), "{hidden}");
        }
    }

    #[test]
    fn reads_codex_toml_and_honors_codex_home() {
        let sb = Sandbox::new("codex");
        let toml = "[mcp_servers.linear]\ncommand = \"linear-mcp\"\nargs = [\"a\"]\n\
                    [mcp_servers.linear.env]\nKEY = \"v\"\n\
                    [mcp_servers.cloud]\nurl = \"https://x.test\"\n";
        sb.write("home/.codex/config.toml", toml);
        let found = sb.discover(&sb.env());
        assert_eq!(stdio(&found, "linear").env["KEY"], "v");
        assert_eq!(found["cloud"], Definition::Remote);

        // Con CODEX_HOME definido, el archivo de ~/.codex ya no se lee.
        sb.write(
            "codex-home/config.toml",
            "[mcp_servers.otro]\ncommand = \"o\"\n",
        );
        let mut env = sb.env();
        env.vars
            .insert("CODEX_HOME".into(), sb.root.join("codex-home"));
        let found = sb.discover(&env);
        assert!(found.contains_key("otro") && !found.contains_key("linear"));
    }

    #[test]
    fn reads_other_clients_and_opencode_command_array() {
        let sb = Sandbox::new("others");
        sb.write(
            "proj/.cursor/mcp.json",
            r#"{"mcpServers": {"cur": {"type": "stdio", "command": "cur-mcp"}}}"#,
        );
        sb.write(
            "proj/.vscode/mcp.json",
            r#"{"servers": {"vs": {"command": "vs-mcp"}}}"#,
        );
        sb.write(
            "home/.config/opencode/opencode.json",
            r#"{"mcp": {"servers": {"oc": {"type": "local", "command": ["oc-mcp", "serve"], "environment": {"A": "b"}}}}}"#,
        );
        sb.write(
            "home/.gemini/config/mcp_config.json",
            r#"{"mcpServers": {"ag": {"command": "ag-mcp"}}}"#,
        );
        let found = sb.discover(&sb.env());
        let oc = stdio(&found, "oc");
        assert_eq!(
            (oc.command.as_str(), oc.args.as_slice()),
            ("oc-mcp", ["serve".to_owned()].as_slice())
        );
        assert_eq!(oc.env["A"], "b");
        for name in ["cur", "vs", "ag"] {
            assert!(found.contains_key(name), "{name}");
        }
    }

    #[test]
    fn first_client_in_the_fixed_order_wins() {
        let sb = Sandbox::new("order");
        sb.write(
            "home/.cursor/mcp.json",
            r#"{"mcpServers": {"dup": {"command": "cursor"}}}"#,
        );
        sb.write(
            "home/.qwen/settings.json",
            r#"{"mcpServers": {"dup": {"command": "qwen"}}}"#,
        );
        sb.write(
            "home/.claude.json",
            r#"{"mcpServers": {"dup": {"command": "claude"}}}"#,
        );
        assert_eq!(stdio(&sb.discover(&sb.env()), "dup").command, "claude");

        // Dentro de un cliente, el proyecto va antes que el usuario.
        sb.write(
            "proj/.cursor/mcp.json",
            r#"{"mcpServers": {"dup2": {"command": "proj"}}}"#,
        );
        sb.write(
            "home/.cursor/mcp.json",
            r#"{"mcpServers": {"dup2": {"command": "user"}}}"#,
        );
        assert_eq!(stdio(&sb.discover(&sb.env()), "dup2").command, "proj");
    }

    #[test]
    fn reads_every_claude_profile_primary_first() {
        let sb = Sandbox::new("profiles");
        sb.write(
            "home/.claude.json",
            r#"{"mcpServers": {"a": {"command": "p"}}}"#,
        );
        sb.write(
            "home/.claude-work/.claude.json",
            r#"{"mcpServers": {"a": {"command": "w"}, "b": {"command": "w"}}}"#,
        );
        let found = sb.discover(&sb.env());
        assert_eq!(stdio(&found, "a").command, "p");
        assert_eq!(stdio(&found, "b").command, "w");

        // Un perfil elegido con CLAUDE_CONFIG_DIR pasa a ser el primario.
        let mut env = sb.env();
        env.vars
            .insert("CLAUDE_CONFIG_DIR".into(), sb.home().join(".claude-work"));
        assert_eq!(stdio(&sb.discover(&env), "a").command, "w");
    }

    #[test]
    fn broken_or_missing_files_are_ignored() {
        let sb = Sandbox::new("broken");
        sb.write("home/.claude.json", "{ no es json");
        sb.write("home/.codex/config.toml", "= tampoco");
        assert!(sb.discover(&sb.env()).is_empty());
        assert!(sb.discover(&ClientEnv::default()).is_empty());
    }
}
