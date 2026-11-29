//! Entorno aislado con servidores MCP falsos (`fake-mcp`) para las pruebas de las fuentes. El
//! estado de Unicorn (`UNICORN_HOME`), el home de los clientes y el proyecto viven en una
//! carpeta temporal: ninguna prueba toca `~/.unicorn` ni las configuraciones reales.
#![allow(dead_code)] // cada archivo de pruebas usa una parte

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Valor del `env` de los servidores falsos: no debe salir en ninguna salida.
pub const SECRET: &str = "s3cr3t-token-value-42";

pub struct Sandbox {
    pub root: PathBuf,
}

impl Sandbox {
    /// Con un servidor `fake` de esa variante.
    pub fn new(variant: &str) -> Self {
        Self::with_servers(&[("fake", variant)])
    }

    /// Con un servidor por cada `(nombre, variante)`, todos con `FAKE_TOKEN` en su `env`, y sin
    /// fuentes web. `write_config` lo cambia.
    pub fn with_servers(servers: &[(&str, &str)]) -> Self {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let n = RUNS.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("unicorn-cli-mcp-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // `proj/.git` fija la raíz del proyecto: sin ella, un ancestro de la carpeta temporal
        // con `.unicorn` (la instalación real) pasaría por el proyecto.
        for dir in ["unicorn-home", "home", "proj/.git"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let mut toml = String::from("web = []\n");
        for (name, variant) in servers {
            toml.push_str(&format!(
                "[mcp.{name}]\ncommand = '{}'\nargs = ['{variant}']\nenv = {{ FAKE_TOKEN = '{SECRET}' }}\n",
                fake_server().display()
            ));
        }
        let sandbox = Self { root };
        sandbox.write_config(&toml);
        sandbox
    }

    /// Reemplaza el `sources.toml` del usuario.
    pub fn write_config(&self, toml: &str) {
        std::fs::write(self.root.join("unicorn-home/sources.toml"), toml).unwrap();
    }

    /// El binario `unicorn` aislado de la máquina: estado, home y configuraciones de los
    /// clientes de IA son de prueba.
    pub fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_unicorn"));
        cmd.current_dir(self.root.join("proj"))
            .env("UNICORN_HOME", self.root.join("unicorn-home"))
            .env("UNICORN_SESSION", format!("mcp-{}", self.root.display()))
            .env("UNICORN_INDEX_DIR", self.root.join("state"))
            .env("USERPROFILE", self.root.join("home"))
            .env("HOME", self.root.join("home"))
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CODEX_HOME")
            // las keys de la máquina no entran: cada prueba define las suyas
            .env_remove("UNICORN_KEY_BRAVE");
        cmd
    }

    pub fn search(&self, args: &[&str]) -> Output {
        self.run(&[&["search", "billing", "--fresh"], args].concat())
    }

    pub fn run(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }

    /// `unicorn status` del proyecto, que no tiene índice.
    pub fn status(&self) -> String {
        let out = self
            .command()
            .env_remove("UNICORN_INDEX_DIR")
            .arg("status")
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out.stderr));
        text(&out.stdout)
    }

    /// Salida de texto de `run`, que debe terminar bien.
    pub fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(out.status.success(), "{args:?}: {}", text(&out.stderr));
        text(&out.stdout)
    }

    /// Lo que Unicorn guardó en `sources.db` (el `sources.toml` es del usuario y sí tiene el `env`).
    pub fn sources_db(&self) -> Vec<u8> {
        let dir = self.root.join("unicorn-home/tmp");
        let mut bytes = vec![];
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with("sources.db")
            {
                bytes.extend(std::fs::read(entry.path()).unwrap());
            }
        }
        bytes
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// El binario `fake-mcp`, junto al ejecutable de la prueba (lo compila `cargo test --workspace`).
pub fn fake_server() -> PathBuf {
    let mut path = std::env::current_exe().unwrap();
    path.pop();
    if path.ends_with("deps") {
        path.pop();
    }
    let path = path.join(format!("fake-mcp{}", std::env::consts::EXE_SUFFIX));
    assert!(
        path.exists(),
        "falta {}: compilalo con `cargo build -p fake-mcp`",
        path.display()
    );
    path
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

pub fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}
