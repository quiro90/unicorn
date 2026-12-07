//! El binario de punta a punta sobre el fixture: la superficie de herramientas, `stats` y `hook`.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use assert_cmd::cargo::cargo_bin;
use serde_json::{Value, json};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/basic")
}

/// `unicorn` sobre el fixture con una carpeta de usuario compartida y sin configurar.
fn unicorn(args: &[&str]) -> String {
    Home(std::env::temp_dir().join("unicorn-cli-test-home")).run(args)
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

/// Una definición por nombre (`ARCHIVO#nombre`) en lenguajes con gramática (Pascal, C++, PHP,
/// VB.NET) y sin ella (VBScript, por la heurística).
#[test]
fn definitions_by_name_in_any_language() {
    let langs = fixture().join("../langs");
    let home = Home::new("langs");
    let cat = |target: &str| home.run_in(&langs, &["cat", target]);
    assert!(cat("canvas.pas#SetZoom").contains("procedure SetZoom(V: Double);"));
    assert!(cat("canvas.cpp#zoom").contains("double zoom() const;"));
    let php = cat("canvas.php#setZoom");
    assert!(
        php.contains("public function setZoom(float $v): void")
            && php.contains("$this->zoom = $v;"),
        "{php}"
    );
    let vb = cat("canvas.vb#Scale");
    assert!(
        vb.contains("Public Function Scale() As Double") && vb.contains("End Function"),
        "{vb}"
    );
    let vbs = cat("factura.vbs#Total");
    assert!(
        vbs.contains("' Total de la factura.") && vbs.contains("End Function"),
        "{vbs}"
    );
    let rg = home.run_in(
        &langs,
        &["rg", "-n", "zoom", "canvas.cpp", "--words", "canvas zoom"],
    );
    assert!(rg.contains("canvas.cpp:24-26 paint::Canvas::zoom"), "{rg}");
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
    assert!(out.contains("stats"), "{out}");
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
        self.run_in(&fixture(), args)
    }

    fn run_in(&self, dir: &Path, args: &[&str]) -> String {
        let out = Command::new(cargo_bin("unicorn"))
            .args(args)
            .current_dir(dir)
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

#[test]
fn stats_is_the_read_only_shortcut() {
    let home = Home::new("stats-short");
    home.two_queries();
    // sin argumentos (o con --all): todos los proyectos, como `admin stats --all`
    for args in [
        &["stats"][..],
        &["stats", "--all"],
        &["stats", ".", "--all"],
    ] {
        let out = home.run(args);
        assert!(out.contains("todos los proyectos (1)"), "{args:?}: {out}");
    }
    // con ruta: ese proyecto
    let project = home.run(&["stats", "."]);
    assert!(project.contains("Consultas\n2 en 1 búsquedas"), "{project}");
    assert!(!project.contains("todos los proyectos"), "{project}");
    // no borra: --reset es solo de `admin stats`
    let reset = Command::new(cargo_bin("unicorn"))
        .args(["stats", "--reset"])
        .current_dir(fixture())
        .env("UNICORN_HOME", &home.0)
        .output()
        .unwrap();
    assert_eq!(reset.status.code(), Some(2));
    assert!(home.run(&["stats"]).contains("todos los proyectos (1)"));
}

/// `unicorn hook` por stdin, como lo llama el agente: siempre sale con 0.
fn hook(args: &[&str], input: &str) -> String {
    let mut child = Command::new(cargo_bin("unicorn"))
        .arg("hook")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_hook_rewrites_reads_and_never_fails() {
    let input = json!({"tool_name": "Bash", "tool_input": {"command": "rg -n opacity src"}});
    let out: Value = serde_json::from_str(&hook(
        &["pre-tool", "--agent", "claude"],
        &input.to_string(),
    ))
    .unwrap();
    let command = out["hookSpecificOutput"]["updatedInput"]["command"]
        .as_str()
        .unwrap();
    assert!(command.ends_with(" rg -n opacity src"), "{command}");
    // nada que hacer, o algo raro: sin salida y código 0
    let other = json!({"tool_name": "Bash", "tool_input": {"command": "cargo test"}});
    assert_eq!(
        hook(&["pre-tool", "--agent", "claude"], &other.to_string()),
        ""
    );
    assert_eq!(hook(&["pre-tool", "--agent", "claude"], "no json"), "");
    assert_eq!(hook(&["--bad"], ""), "");
}

#[test]
fn searches_leave_memory_events_without_their_text_and_forget_all_empties_them() {
    let home = Home::new("memory-events");
    home.two_queries();
    let events = std::fs::read_to_string(home.0.join("memory/events.jsonl")).unwrap();
    assert!(events.contains("\"kind\":\"search\""), "{events}");
    assert!(
        !events.contains("opacity"),
        "sin texto de consultas: {events}"
    );
    let status = home.run(&["memory", "status"]);
    assert!(status.contains("\"budget_mb\":300"), "{status}");
    assert!(status.contains("\"running\":null"), "{status}");
    home.run(&["memory", "forget", "--all"]);
    assert!(!home.0.join("memory/events.jsonl").exists());
}
