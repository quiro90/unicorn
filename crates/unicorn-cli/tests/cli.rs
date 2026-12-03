//! El binario de punta a punta: la superficie de herramientas por terminal y el servidor MCP
//! por stdio, sobre el fixture.
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use assert_cmd::cargo::cargo_bin;
use serde_json::{Value, json};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/basic")
}

fn unicorn(args: &[&str]) -> String {
    let out = Command::new(cargo_bin("unicorn"))
        .args(args)
        .current_dir(fixture())
        .env(
            "UNICORN_HOME",
            std::env::temp_dir().join("unicorn-cli-test-home"),
        )
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_known_command_comes_back_ranked() {
    let out = unicorn(&["rg", "-n", "-i", "opacity", "--words", "set layer opacity"]);
    assert!(out.starts_with("-- high relevance ("), "{out}");
    assert!(
        out.contains("\n[1] src/layer.rs:13-16 Layer::set_opacity\n"),
        "{out}"
    );
}

#[test]
fn an_unknown_command_lists_the_supported_ones() {
    let out = unicorn(&["rm", "-rf", "src"]);
    assert!(out.starts_with("-- error: `rm` is not supported"), "{out}");
    assert!(out.contains("rg, grep, find"), "{out}");
    assert!(fixture().join("src/layer.rs").exists());
}

#[test]
fn help_shows_the_surface_and_admin() {
    let out = unicorn(&["--help"]);
    assert!(out.contains("unicorn <command> ... [--words"), "{out}");
    assert!(out.contains("admin"), "{out}");
}

/// Un mensaje JSON-RPC por línea, como en el transporte stdio de MCP.
fn send(stdin: &mut impl Write, message: Value) {
    writeln!(stdin, "{message}").unwrap();
    stdin.flush().unwrap();
}

fn receive(stdout: &mut impl BufRead, id: u64) -> Value {
    let mut line = String::new();
    loop {
        line.clear();
        assert!(
            stdout.read_line(&mut line).unwrap() > 0,
            "el servidor cerró"
        );
        let message: Value = serde_json::from_str(&line).unwrap();
        if message["id"] == json!(id) {
            return message;
        }
    }
}

#[test]
fn the_mcp_server_has_one_tool_described_by_the_skill() {
    let mut child = Command::new(cargo_bin("unicorn"))
        .arg("mcp")
        .current_dir(fixture())
        .env(
            "UNICORN_HOME",
            std::env::temp_dir().join("unicorn-cli-test-home"),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    send(
        &mut stdin,
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "test", "version": "0"}}}),
    );
    receive(&mut stdout, 1);
    send(
        &mut stdin,
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    );

    send(
        &mut stdin,
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
    );
    let tools = receive(&mut stdout, 2)["result"]["tools"].clone();
    assert_eq!(tools.as_array().map(Vec::len), Some(1), "{tools}");
    assert_eq!(tools[0]["name"], "unicorn");
    let description = tools[0]["description"].as_str().unwrap();
    assert!(
        description.starts_with("Put `unicorn` in front of the usual tools"),
        "{description}"
    );

    send(
        &mut stdin,
        json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {
            "name": "unicorn",
            "arguments": {"command": "unicorn rg -n -i opacity --words \"set layer opacity\""}}}),
    );
    let result = receive(&mut stdout, 3)["result"].clone();
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("Layer::set_opacity"), "{text}");

    drop(stdin);
    let _ = child.wait();
}

/// Corre `unicorn` sobre el fixture con su propia carpeta de usuario, en español.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let home = std::env::temp_dir().join(format!("unicorn-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("unicorn.toml"), "[ui]\nlanguage = \"es\"\n").unwrap();
        Home(home)
    }

    fn run(&self, args: &[&str]) -> String {
        let out = Command::new(cargo_bin("unicorn"))
            .args(args)
            .current_dir(fixture())
            .env("UNICORN_HOME", &self.0)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    /// Dos consultas parecidas: una búsqueda con 2 intentos.
    fn two_queries(&self) -> String {
        let first = self.run(&["rg", "-n", "-i", "opacity", "--words", "set layer opacity"]);
        self.run(&["rg", "-n", "-i", "opacity", "--words", "layer opacity"]);
        first
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn queries_are_counted_without_their_text_or_changing_the_output() {
    let home = Home::new("stats-count");
    let first = home.two_queries();
    let stats = std::fs::read_to_string(home.0.join("stats.json")).unwrap();
    assert!(stats.contains("\"queries\":2"), "{stats}");
    assert!(
        !stats.contains("opacity"),
        "sin texto de consultas: {stats}"
    );
    assert!(first.starts_with("-- high relevance ("), "{first}");
}

#[test]
fn admin_stats_shows_resets_and_lists_projects() {
    let home = Home::new("stats-view");
    assert!(
        home.run(&["admin", "stats"])
            .starts_with("Sin estadísticas todavía")
    );
    home.two_queries();
    // salida redirigida: texto plano, en español, con los links
    let view = home.run(&["admin", "stats"]);
    assert!(view.contains("Consultas\n2 en 1 búsquedas"), "{view}");
    assert!(
        view.ends_with("💌 https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE\n"),
        "{view}"
    );
    assert!(!view.contains('\x1b'), "{view}");
    // con --all: el total y una línea por proyecto (la raíz es el repo, con el nombre que tenga)
    let all = home.run(&["admin", "stats", "--all"]);
    assert!(all.contains("todos los proyectos (1)"), "{all}");
    let projects = all.split_once("\nProyectos\n").map(|(_, rest)| rest);
    assert!(
        projects.is_some_and(|rest| rest.lines().next().unwrap().contains(" · 2 consultas · ")),
        "{all}"
    );
    // reinicio
    assert!(
        home.run(&["admin", "stats", "--reset"])
            .contains("reiniciadas")
    );
    assert!(
        home.run(&["admin", "stats"])
            .starts_with("Sin estadísticas todavía")
    );
}
