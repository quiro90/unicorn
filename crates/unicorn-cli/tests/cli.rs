//! El binario de punta a punta sobre el fixture: la superficie de herramientas, `stats` y `hook`.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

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
    // en una salida chica, keep_if_smaller conserva el formato compacto reordenado con
    // `set_opacity` primero
    assert!(out.starts_with("src/layer.rs:14:"), "{out}");
    assert!(out.contains("pub fn set_opacity"), "{out}");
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
    assert!(
        rg.contains("canvas.cpp:24:double Canvas::zoom() const {"),
        "{rg}"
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

    /// Cada llamada es otro agente: la memoria corta no mezcla búsquedas de tests distintos.
    fn run_in(&self, dir: &Path, args: &[&str]) -> String {
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        let session = format!("test-{}", CALLS.fetch_add(1, Ordering::Relaxed));
        self.run_as(dir, &session, args)
    }

    /// Como `session` (la variable de sesión que exporta Claude Code).
    fn run_as(&self, dir: &Path, session: &str, args: &[&str]) -> String {
        let out = Command::new(cargo_bin("unicorn"))
            .args(args)
            .current_dir(dir)
            .env("UNICORN_HOME", &self.0)
            .env("CLAUDE_CODE_SESSION_ID", session)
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
    assert!(first.starts_with("src/layer.rs:14:"), "{first}");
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

impl Home {
    /// `unicorn hook` por stdin, como lo llama el agente: siempre sale con 0.
    fn hook(&self, args: &[&str], input: &str) -> String {
        let mut child = Command::new(cargo_bin("unicorn"))
            .arg("hook")
            .args(args)
            .env("UNICORN_HOME", &self.0)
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
}

#[test]
fn the_hook_rewrites_reads_and_never_fails() {
    let home = Home::new("hook");
    let hook = |args: &[&str], input: &str| home.hook(args, input);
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

/// `unicorn hook post-tool` con su carpeta de usuario, como lo llama el agente.
fn post_tool(home: &Home, agent: &str, input: &Value) -> String {
    home.hook(&["post-tool", "--agent", agent], &input.to_string())
}

#[test]
fn a_large_listing_that_already_ran_comes_back_reduced() {
    let home = Home::new("post-tool");
    let project = home.0.join("project");
    let mut listing = String::new();
    for dir in ["src/a", "src/b"] {
        std::fs::create_dir_all(project.join(dir)).unwrap();
        for i in 0..800 {
            let path = format!("{dir}/file_{i:04}.rs");
            std::fs::write(project.join(&path), "x").unwrap();
            listing.push_str(&path);
            listing.push('\n');
        }
    }
    let cwd = project.to_string_lossy().into_owned();
    let claude = json!({"hook_event_name": "PostToolUse", "tool_name": "PowerShell", "cwd": cwd,
        "tool_input": {"command": "Get-ChildItem -Recurse -Name | ForEach-Object { $_ }"},
        "tool_response": {"stdout": listing, "stderr": "aviso", "interrupted": false, "isImage": false}});
    let out: Value = serde_json::from_str(&post_tool(&home, "claude", &claude)).unwrap();
    let replaced = &out["hookSpecificOutput"]["updatedToolOutput"];
    let stdout = replaced["stdout"].as_str().unwrap();
    assert!(
        stdout.starts_with("-- 1600 paths reduced by unicorn"),
        "{stdout}"
    );
    assert!(stdout.contains("src/a/ (800)"), "{stdout}");
    // la forma de la respuesta original se conserva
    assert_eq!(replaced["stderr"], "aviso");
    assert_eq!(replaced["isImage"], false);
    let stats = std::fs::read_to_string(home.0.join("stats.json")).unwrap();
    assert!(stats.contains("\"hook\":{\"calls\":1"), "{stats}");

    // Copilot CLI: `toolArgs` como texto JSON y `modifiedResult`
    let copilot = json!({"cwd": cwd, "toolName": "bash",
        "toolArgs": json!({"command": "find . -type f"}).to_string(),
        "toolResult": {"resultType": "success", "textResultForLlm": listing}});
    let out: Value = serde_json::from_str(&post_tool(&home, "copilot", &copilot)).unwrap();
    assert_eq!(out["modifiedResult"]["resultType"], "success");
    assert!(
        out["modifiedResult"]["textResultForLlm"]
            .as_str()
            .unwrap()
            .contains("grouped by folder")
    );

    // salida chica, otro agente o una herramienta que no es la terminal: nada
    let small = json!({"tool_name": "Bash", "cwd": cwd, "tool_input": {"command": "ls"},
        "tool_response": {"stdout": "src/a/file_0000.rs\n", "stderr": ""}});
    assert_eq!(post_tool(&home, "claude", &small), "");
    assert_eq!(post_tool(&home, "codex", &claude), "");
    let edit = json!({"tool_name": "Edit", "cwd": cwd, "tool_input": {}, "tool_response": {}});
    assert_eq!(post_tool(&home, "claude", &edit), "");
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

#[test]
fn several_projects_are_excluded_included_and_forgotten_in_one_call() {
    let home = Home::new("memory-projects");
    // lo que cuenta el Manager: raíz y si está excluido
    let projects = |status: &str| -> Vec<(String, bool)> {
        let status: Value = serde_json::from_str(&home.run(&["memory", status])).unwrap();
        let rows = status["projects"].as_array().unwrap();
        rows.iter()
            .map(|p| {
                (
                    p["root"].as_str().unwrap().to_string(),
                    p["excluded"] == true,
                )
            })
            .collect()
    };
    let rows = |excluded: [bool; 3]| -> Vec<(String, bool)> {
        ["/a", "/b", "/c"]
            .map(String::from)
            .into_iter()
            .zip(excluded)
            .collect()
    };
    let all = ["--project", "/a", "--project", "/b", "--project", "/c"];
    for (status, exclude, forget) in [
        ("status", "exclude", "forget"),
        ("sessions-status", "sessions-exclude", "sessions-forget"),
    ] {
        home.run(&[&["memory", exclude], &all[..]].concat());
        assert_eq!(projects(status), rows([true; 3]), "{exclude}");
        home.run(&[&["memory", exclude, "--undo"], &all[..4]].concat());
        assert_eq!(projects(status), rows([false, false, true]), "{exclude}");
        // borrar un excluido también le quita la exclusión
        let done = home.run(&[&["memory", forget], &all[2..]].concat());
        assert!(done.contains("true"), "{forget}: {done}");
        let left = projects(status);
        assert!(left.iter().all(|(_, excluded)| !excluded), "{left:?}");
    }
    // un archivo es de un solo proyecto: no se adivina de cuál
    let two = Command::new(cargo_bin("unicorn"))
        .args(["memory", "forget", "--file", "x.rs"])
        .args(&all[..4])
        .env("UNICORN_HOME", &home.0)
        .output()
        .unwrap();
    assert!(!two.status.success());
    assert!(projects("status").iter().any(|(root, _)| root == "/a"));
}

#[test]
fn session_reads_do_not_discard_an_older_database() {
    struct LegacySessions;
    impl unicorn_core::memory::db::Schema for LegacySessions {
        const SQL: &'static str = "CREATE TABLE legacy_notes(x INTEGER);";
        const VERSION: i64 = 99;
    }

    let home = Home::new("sessions-old-db");
    std::fs::write(
        home.0.join("unicorn.toml"),
        "[ui]\nlanguage = \"es\"\n[sessions]\nenabled = true\n",
    )
    .unwrap();
    let mem_dir = home.0.join("memory");
    let db_path = mem_dir.join("sessions.db");
    {
        let mut old = unicorn_core::memory::db::Db::<LegacySessions>::open(&db_path).unwrap();
        old.write(|c| Ok(c.execute("INSERT INTO legacy_notes(x) VALUES (7)", [])?))
            .unwrap();
    }
    let rel_path = mem_dir.join("relations.db");
    std::fs::write(&rel_path, "relaciones").unwrap();

    let recall = home.run(&["recall", "sqlite"]);
    assert_eq!(recall, "no session memory yet\n");
    let help = home.run(&["recall", "--help"]);
    assert!(!help.contains("--history"), "{help}");
    let rejected = Command::new(cargo_bin("unicorn"))
        .args(["recall", "sqlite", "--history"])
        .current_dir(fixture())
        .env("UNICORN_HOME", &home.0)
        .output()
        .unwrap();
    assert_eq!(rejected.status.code(), Some(2));
    let list = home.run(&["memory", "sessions-list", "--project", "/r"]);
    assert!(list.contains("\"total\":0"), "{list}");
    let topic = home.run(&["memory", "sessions-topic", "--id", "1"]);
    assert_eq!(topic.trim(), "null");

    // ninguna lectura tocó ni descartó la base vieja
    let still_old = unicorn_core::memory::db::Db::<LegacySessions>::open_existing(
        &db_path,
        std::time::Duration::from_millis(50),
    );
    assert!(
        still_old.is_some(),
        "una lectura descartó o reescribió sessions.db de otra versión"
    );
    assert_eq!(std::fs::read_to_string(&rel_path).unwrap(), "relaciones");
}

#[test]
fn duplicates_are_analyzed_without_writing_and_only_the_chosen_ones_combine() {
    use unicorn_core::memory::sessions::{extract::Note, store, topics};

    let home = Home::new("sessions-duplicates");
    let db = home.0.join("memory/sessions.db");
    let analyze = || -> serde_json::Value {
        serde_json::from_str(&home.run(&["memory", "sessions-duplicates"])).unwrap()
    };
    let combine = |groups: &[&str]| {
        Command::new(cargo_bin("unicorn"))
            .args(["memory", "sessions-combine", "--groups"])
            .args(groups)
            .current_dir(fixture())
            .env("UNICORN_HOME", &home.0)
            .output()
            .unwrap()
    };
    // sin base: un resumen vacío, y no se crea
    assert_eq!(analyze()["notes"], 0);
    assert!(!combine(&["x"]).status.success());
    assert!(!db.exists());

    let mut base = store::Store::open(&db).unwrap();
    base.write(|c| {
        let project = store::project_id(c, "/r", true)?.unwrap();
        for (day, line) in [
            ("02", "Se activó WAL."),
            ("04", "Única."),
            ("09", "se activó WAL"),
        ] {
            let note = topics::NewNote {
                note: Note {
                    title: "Base".into(),
                    lines: vec![line.into()],
                    tags: vec!["sqlite".into()],
                    ..Note::default()
                },
                block: None,
                agent: "claude".into(),
                session: "s1".into(),
                at: format!("2026-12-{day}T10:00:00Z"),
                offset: 0,
                vector: None,
                line_vectors: vec![],
            };
            topics::save(c, project, note, topics::JOIN)?;
        }
        Ok(())
    })
    .unwrap();
    let found = analyze();
    assert_eq!(
        (&found["notes"], &found["redundant"]),
        (&3.into(), &1.into())
    );
    let group = &found["groups"][0];
    assert_eq!(group["kind"], "possible");
    assert_eq!(
        (&group["project"], &group["topic"]),
        (&"/r".into(), &"Base".into())
    );
    assert_eq!(
        group["lines"][0]["origins"][0]["at"],
        "2026-12-02T10:00:00Z"
    );
    assert_eq!(analyze(), found, "analizar no cambia nada");

    let chosen = group["fingerprint"].as_str().unwrap();
    // con una corrida en curso se analiza, pero no se combina
    let lock = home.0.join("memory/sessions.lock");
    std::fs::write(&lock, std::process::id().to_string()).unwrap();
    assert_eq!(analyze(), found);
    let running = combine(&[chosen]);
    assert!(String::from_utf8_lossy(&running.stderr).contains("in progress"));
    std::fs::remove_file(&lock).unwrap();

    assert!(!combine(&[chosen, "inventada"]).status.success());
    assert_eq!(analyze(), found);
    let done = combine(&[chosen, chosen]);
    assert_eq!(
        String::from_utf8_lossy(&done.stdout).trim(),
        r#"{"removed":1}"#
    );
    assert!(!combine(&[chosen]).status.success(), "doble envío");
    assert_eq!(analyze()["groups"].as_array().unwrap().len(), 0);

    // de otra versión: es un error, y sigue ahí
    base.write(|c| Ok(c.pragma_update(None, "user_version", 99)?))
        .unwrap();
    drop(base);
    for args in [
        &["sessions-duplicates"][..],
        &["sessions-combine", "--groups", "x"],
    ] {
        let out = Command::new(cargo_bin("unicorn"))
            .arg("memory")
            .args(args)
            .current_dir(fixture())
            .env("UNICORN_HOME", &home.0)
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&out.stderr).contains("another version"));
    }
}

/// Un proyecto con `n` archivos de nombre largo, para que no entren todos en una página.
fn many_files(home: &Home, n: usize) -> PathBuf {
    let root = home.0.join("proj");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    for i in 0..n {
        std::fs::write(
            root.join(format!("src/module_{i:03}_request_handler_impl.rs")),
            "fn handle() {}\n",
        )
        .unwrap();
    }
    root
}

/// Las rutas listadas de una página de `find` (sin las líneas `--`).
fn listed(page: &str) -> Vec<&str> {
    page.lines()
        .filter(|l| l.ends_with(".rs") && !l.starts_with("--"))
        .collect()
}

#[test]
fn a_repeated_search_shows_first_what_the_agent_did_not_see() {
    let home = Home::new("recent-repeat");
    let root = many_files(&home, 300);
    let find = ["find", ".", "-name", "*.rs", "--words", "module"];
    let first = home.run_as(&root, "a", &find);
    assert!(!first.contains("already shown"), "{first}");
    let second = home.run_as(&root, "a", &find);
    assert!(second.contains("files already shown "), "{second}");
    let (one, two) = (listed(&first), listed(&second));
    assert!(!one.is_empty() && !two.is_empty());
    assert!(
        !one.contains(&two[0]),
        "la segunda empieza por algo nuevo: {second}"
    );
    // otro agente en el mismo proyecto recibe la página de siempre
    let other = home.run_as(&root, "b", &find);
    assert_eq!(listed(&other), one);
    assert!(!other.contains("already shown"));
}

#[test]
fn when_everything_was_shown_it_says_there_is_nothing_new_and_reads_are_untouched() {
    let home = Home::new("recent-nothing-new");
    let root = many_files(&home, 3);
    let find = ["find", ".", "-name", "*.rs"];
    let first = home.run_as(&root, "a", &find);
    let second = home.run_as(&root, "a", &find);
    assert!(
        second.starts_with("-- no other results than those shown"),
        "{second}"
    );
    assert_eq!(listed(&second), listed(&first));
    let file = "src/module_000_request_handler_impl.rs";
    let read = home.run_as(&root, "a", &["cat", file]);
    assert!(
        !read.contains("already shown") && read.contains("fn handle"),
        "{read}"
    );
}

#[test]
fn the_window_comes_from_unicorn_toml() {
    let home = Home::new("recent-window");
    let root = many_files(&home, 3);
    std::fs::write(home.0.join("unicorn.toml"), "[memory]\nrecent_secs = 30\n").unwrap();
    let find = ["find", ".", "-name", "*.rs"];
    home.run_as(&root, "a", &find);
    let recent = std::fs::read_to_string(home.0.join("tmp/recent.json")).unwrap();
    assert!(
        recent.contains("\"agent\":\"env:CLAUDE_CODE_SESSION_ID:a\""),
        "{recent}"
    );
    assert!(
        !recent.contains("proj/src"),
        "rutas relativas a la raíz: {recent}"
    );
}

/// Las líneas de `logs/dev.jsonl` de la carpeta de usuario.
#[cfg(feature = "dev-log")]
fn dev_log(home: &Home) -> Vec<Value> {
    std::fs::read_to_string(home.0.join("logs/dev.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[cfg(feature = "dev-log")]
#[test]
fn with_dev_log_the_hook_leaves_its_whole_path() {
    let home = Home::new("dev-log-hook");
    let edit = json!({"tool_name": "Edit", "cwd": fixture(),
                      "tool_input": {"file_path": "src/layer.rs"}});
    assert_eq!(
        home.hook(&["pre-tool", "--agent", "claude"], &edit.to_string()),
        ""
    );
    let lines = dev_log(&home);
    let events: Vec<&str> = lines.iter().map(|l| l["event"].as_str().unwrap()).collect();
    assert_eq!(events, ["start", "input", "decision", "after", "end"]);
    assert!(
        lines
            .iter()
            .all(|l| l["proc"] == "hook pre-tool" && l["pid"].is_u64())
    );
    assert_eq!(lines[1]["payload"]["tool_name"], "Edit");
    assert_eq!(lines[2]["kind"], "pass");
    assert_eq!(lines[2]["reason"], "NotShell");
    assert_eq!(lines[4]["code"], 0);

    let read = json!({"tool_name": "Bash", "tool_input": {"command": "rg -n opacity src"}});
    home.hook(&["pre-tool", "--agent", "claude"], &read.to_string());
    let lines = dev_log(&home);
    let decision = lines.iter().rfind(|l| l["event"] == "decision").unwrap();
    assert_eq!(decision["kind"], "rewrite");
    let output = lines.iter().rfind(|l| l["event"] == "output").unwrap();
    assert!(output["bytes"].as_u64().unwrap() > 0 && output["error"].is_null());
}

#[cfg(feature = "dev-log")]
#[test]
fn with_dev_log_the_version_says_so() {
    assert!(unicorn(&["--version"]).contains("+dev-log"));
}

#[cfg(not(feature = "dev-log"))]
#[test]
fn without_dev_log_nothing_is_logged() {
    let home = Home::new("no-dev-log");
    let read = json!({"tool_name": "Bash", "tool_input": {"command": "rg -n opacity src"}});
    home.hook(&["pre-tool", "--agent", "claude"], &read.to_string());
    home.run(&["rg", "-n", "opacity"]);
    assert!(!home.0.join("logs").exists());
    assert!(!unicorn(&["--version"]).contains('+'));
}

#[test]
fn the_cloud_catalog_lists_the_active_ones_first_and_never_a_key() {
    let home = Home::new("cloud");
    let config = "[sessions_cloud]\nenabled = true\nproviders = [\"nvidia\", \"groq\"]\n";
    std::fs::write(home.0.join("unicorn.toml"), config).unwrap();
    let report: Value =
        serde_json::from_str(&home.run(&["memory", "sessions-cloud"])).expect("JSON");
    assert_eq!(report["enabled"], true);
    let rows = report["providers"].as_array().unwrap();
    let names: Vec<_> = rows.iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "nvidia",
            "groq",
            "cloudflare",
            "zai",
            "google",
            "openrouter"
        ]
    );
    assert_eq!(rows[0]["active"], true);
    assert_eq!(rows[0]["missing"], "key");
    assert_eq!(rows[2]["active"], false);
    assert!(
        rows[2]["alternative"]
            .as_str()
            .unwrap()
            .contains("gpt-oss-20b")
    );
}

/// Un `unicorn.toml` del formato anterior es incompatible: al instalar, el Manager lo pisa.
#[test]
fn settings_of_the_previous_format_are_not_compatible() {
    let home = Home::new("old-settings");
    let file = home.0.join("old.toml");
    let check = |text: &str| {
        std::fs::write(&file, text).unwrap();
        let path = file.to_string_lossy();
        home.run(&["settings", "--check", &path, "--compatible"])
    };
    assert_eq!(check("[output]\ntotal_tokens = 1000\n").trim(), "false");
    assert_eq!(check("[output]\nmax_tokens = 4000\n").trim(), "true");
}
