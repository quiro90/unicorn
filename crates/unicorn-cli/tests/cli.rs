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

#[test]
fn queries_are_counted_and_shown_in_admin_stats() {
    let home = std::env::temp_dir().join(format!("unicorn-cli-stats-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("unicorn.toml"), "[ui]\nlanguage = \"es\"\n").unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(cargo_bin("unicorn"))
            .args(args)
            .current_dir(fixture())
            .env("UNICORN_HOME", &home)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let first = run(&["rg", "-n", "-i", "opacity", "--words", "set layer opacity"]);
    run(&["rg", "-n", "-i", "opacity", "--words", "layer opacity"]);
    let stats = std::fs::read_to_string(home.join("stats.json")).unwrap();
    assert!(stats.contains("\"queries\":2"), "{stats}");
    assert!(
        !stats.contains("opacity"),
        "sin texto de consultas: {stats}"
    );
    // la salida para la IA no cambia
    assert!(first.starts_with("-- high relevance ("), "{first}");
    // la ventana sale en texto plano (salida redirigida), en español
    let view = run(&["admin", "stats"]);
    assert!(view.contains("Consultas\n2 en 1 búsquedas"), "{view}");
    assert!(
        view.contains("☕ https://cafecito.app/juanquiroga"),
        "{view}"
    );
    assert!(!view.contains('\x1b'), "{view}");
    // reinicio
    assert!(run(&["admin", "stats", "--reset"]).contains("reiniciadas"));
    assert!(run(&["admin", "stats"]).starts_with("Sin estadísticas todavía"));
    let _ = std::fs::remove_dir_all(&home);
}
