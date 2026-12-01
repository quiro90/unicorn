use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

mod common;

use common::Sandbox;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/basic")
}

/// Estado aislado: ni el índice ni la memoria tocan el repositorio.
fn state() -> PathBuf {
    std::env::temp_dir().join(format!("unicorn-mcp-state-{}", std::process::id()))
}

fn command(session: &str) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_unicorn"));
    cmd.current_dir(fixture())
        .env("UNICORN_SESSION", session)
        .env("UNICORN_INDEX_DIR", state())
        .env("UNICORN_HOME", state().join("home"));
    cmd
}

struct Server {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
    /// Las instrucciones que el servidor dio al inicializar.
    instructions: String,
}

impl Server {
    fn start(session: &str) -> Self {
        Self::spawn(command(session))
    }

    /// Sin `UNICORN_INDEX_DIR`: el índice se busca desde la ruta, como en un proyecto real.
    fn start_without_index_dir(session: &str) -> Self {
        let mut cmd = command(session);
        cmd.env_remove("UNICORN_INDEX_DIR");
        Self::spawn(cmd)
    }

    /// En un entorno aislado (home de los clientes y fuentes de prueba).
    fn start_in(sandbox: &Sandbox) -> Self {
        Self::spawn(sandbox.command())
    }

    fn spawn(mut cmd: Command) -> Self {
        let mut child = cmd
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut server = Self {
            child,
            stdin,
            stdout,
            next_id: 0,
            instructions: String::new(),
        };
        let init = server.request(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "test", "version": "0"},
            }),
        );
        server.instructions = init["result"]["instructions"]
            .as_str()
            .unwrap_or_else(|| panic!("{init}"))
            .to_owned();
        server.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        server
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let mut line = String::new();
            assert!(
                self.stdout.read_line(&mut line).unwrap() > 0,
                "servidor cerrado"
            );
            let reply: Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == id {
                return reply;
            }
        }
    }

    /// Texto de una llamada a herramienta y si fue error.
    fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let reply = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = &reply["result"];
        (
            result["content"][0]["text"].as_str().unwrap().to_string(),
            result["isError"].as_bool().unwrap_or(false),
        )
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn cli(args: &[&str], session: &str) -> String {
    let out = command(session).args(args).output().unwrap();
    assert!(out.status.success(), "{args:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// Propiedades de `search` de la respuesta de `tools/list`.
fn search_properties(reply: &Value) -> Vec<&str> {
    let tools = reply["result"]["tools"].as_array().unwrap();
    let search = tools.iter().find(|t| t["name"] == "search").unwrap();
    let properties = search["inputSchema"]["properties"].as_object().unwrap();
    properties.keys().map(String::as_str).collect()
}

#[test]
fn without_sources_the_surface_is_the_local_one_and_has_no_engine_words() {
    // sin fuentes web ni servidores MCP en el home de los clientes
    let sandbox = Sandbox::with_servers(&[]);
    let mut server = Server::start_in(&sandbox);
    let reply = server.request("tools/list", json!({}));
    let names: Vec<_> = reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "search", "def", "refs", "files", "map", "status", "index", "read"
        ]
    );
    assert_eq!(
        search_properties(&reply),
        [
            "detail",
            "exclude",
            "fixed",
            "format",
            "fresh",
            "ignore_case",
            "include",
            "kind",
            "max_chars",
            "mode",
            "must",
            "near",
            "no_synonyms",
            "not",
            "offset",
            "path",
            "prefer",
            "prf",
            "query",
            "regex",
            "stem",
            "timeout",
            "word"
        ]
    );
    let everything = format!("{} {}", reply["result"], server.instructions).to_lowercase();
    for word in [
        "web", "mcp", "source", "external", "semantic", "hybrid", "potion", "qwen",
    ] {
        assert!(
            !everything.contains(word),
            "menciona `{word}`: {everything}"
        );
    }
}

#[test]
fn only_the_active_sources_are_offered_and_they_can_be_used() {
    let sandbox = Sandbox::with_servers(&[("fake", "json"), ("locked", "auth")]);
    // `locked` pide autenticación: la primera búsqueda lo desactiva
    sandbox.run(&["search", "billing", "--mcp", "locked"]);
    let mut server = Server::start_in(&sandbox);
    let reply = server.request("tools/list", json!({}));

    let tools = reply["result"]["tools"].as_array().unwrap();
    let find = |name: &str| tools.iter().find(|t| t["name"] == name).unwrap();
    let mcp = &find("search")["inputSchema"]["properties"]["mcp"];
    assert_eq!(mcp["items"]["enum"], json!(["fake"]));
    let description = mcp["description"].as_str().unwrap();
    assert!(
        description.contains("- fake: External MCP server fake"),
        "{description}"
    );
    assert!(!description.contains("locked") && !reply.to_string().contains("locked"));
    assert!(search_properties(&reply).iter().all(|p| *p != "web"));
    assert!(
        find("search")["description"]
            .as_str()
            .unwrap()
            .contains("quoted data")
    );
    assert!(server.instructions.contains("quoted data"));
    assert_eq!(find("read")["inputSchema"]["required"], json!(["ref"]));

    let (found, is_error) = server.call("search", json!({"query": "billing", "mcp": ["fake"]}));
    assert!(!is_error && found.contains("mcp:fake:PROJ-1"), "{found}");
    let (page, is_error) = server.call(
        "read",
        json!({"ref": "mcp:fake:PROJ-1", "query": "full body"}),
    );
    assert!(!is_error && page.contains("Full body of PROJ-1"), "{page}");
    let (message, is_error) = server.call("search", json!({"query": "x", "mcp": ["locked"]}));
    assert!(is_error && message.contains("desactivada"), "{message}");
}

#[cfg(feature = "web")]
#[test]
fn the_configured_web_sources_are_the_enum() {
    let sandbox = Sandbox::with_servers(&[]);
    sandbox.write_config(
        "web = [\"wikipedia\", \"arxiv\"]
",
    );
    let mut server = Server::start_in(&sandbox);
    let reply = server.request("tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    let search = tools.iter().find(|t| t["name"] == "search").unwrap();
    let web = &search["inputSchema"]["properties"]["web"];
    assert_eq!(web["items"]["enum"], json!(["wikipedia", "arxiv"]));
    assert!(web["description"].as_str().unwrap().contains("- arxiv: "));
    assert!(search["inputSchema"]["properties"]["mcp"].is_null());
}

#[cfg(feature = "web")]
#[test]
fn brave_is_offered_only_when_its_key_exists() {
    let sandbox = Sandbox::with_servers(&[]);
    sandbox.write_config("");
    let web_enum = |cmd: Command| {
        let mut server = Server::spawn(cmd);
        let reply = server.request("tools/list", json!({}));
        let text = format!("{} {}", reply["result"], server.instructions);
        let tools = reply["result"]["tools"].as_array().unwrap();
        let search = tools.iter().find(|t| t["name"] == "search").unwrap();
        let names = search["inputSchema"]["properties"]["web"]["items"]["enum"].clone();
        (names, text)
    };
    let (names, text) = web_enum(sandbox.command());
    assert!(!names.to_string().contains("brave"), "{names}");
    assert!(!text.to_lowercase().contains("brave"), "{text}");

    let mut keyed = sandbox.command();
    keyed.env("UNICORN_KEY_BRAVE", "test");
    let (names, text) = web_enum(keyed);
    assert!(names.to_string().contains("brave"), "{names}");
    assert!(
        text.contains("General web search via Brave Search API"),
        "{text}"
    );
}

#[test]
fn search_matches_cli_and_repeating_returns_next_page() {
    let mut server = Server::start("mcp-search");
    let args = json!({"query": "layer opacity", "path": "."});
    let (first, is_error) = server.call("search", args.clone());
    assert!(!is_error, "{first}");
    assert_eq!(
        first,
        cli(&["search", "layer opacity", "--path", "."], "cli-search")
    );
    let (second, _) = server.call("search", args);
    let offset = second
        .lines()
        .find_map(|l| l.split("OFFSET: ").nth(1))
        .map(|n| {
            n.split_whitespace()
                .next()
                .unwrap()
                .parse::<usize>()
                .unwrap()
        });
    assert!(
        offset.is_some_and(|n| n > 0) || second.contains("STATUS: empty"),
        "{second}"
    );
}

#[test]
fn status_works_without_index_and_errors_are_tool_results() {
    let mut server = Server::start_without_index_dir("mcp-status");
    let empty = std::env::temp_dir().join(format!("unicorn-mcp-empty-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    let (status, is_error) = server.call("status", json!({"path": empty}));
    let _ = std::fs::remove_dir(&empty);
    assert!(!is_error && status.starts_with("INDEX:"), "{status}");
    let (message, is_error) = server.call("search", json!({"query": "x", "mode": "semantic"}));
    assert!(is_error && message.contains("mode"), "{message}");
}

#[test]
fn files_and_regex_match_the_cli() {
    let mut server = Server::start("mcp-files");
    let (names, is_error) = server.call("files", json!({"pattern": ["*.rs"], "path": "."}));
    assert!(!is_error, "{names}");
    // el tiempo del recorrido varía entre corridas
    let no_ms = |s: &str| {
        s.lines()
            .filter(|l| !l.starts_with("NAMES:"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(
        no_ms(&names),
        no_ms(&cli(&["files", "*.rs", "--path", "."], "cli-files"))
    );
    let (found, is_error) = server.call(
        "search",
        json!({"regex": r"fn\s+set_\w+", "path": ".", "fresh": true}),
    );
    assert!(!is_error, "{found}");
    assert_eq!(
        found,
        cli(
            &[
                "search",
                "--regex",
                r"fn\s+set_\w+",
                "--path",
                ".",
                "--fresh"
            ],
            "cli-regex"
        )
    );
}
