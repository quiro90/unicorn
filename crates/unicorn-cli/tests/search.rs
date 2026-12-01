use std::path::{Path, PathBuf};
use std::{fs, time::SystemTime};

use assert_cmd::Command;
use serde_json::Value;

fn fixtures() -> PathBuf {
    fixture("basic")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name)
}

fn run(args: &[&str]) -> (i32, String) {
    run_in(&fixtures(), args)
}

/// Sesión propia por ejecución: la memoria de búsqueda idéntica no se comparte.
fn unique_session() -> String {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("t{}-{n}", std::process::id())
}

/// Carpeta de usuario de Unicorn aislada (estado de fuentes y `sources.toml`): ningún test
/// toca `~/.unicorn`.
fn test_home() -> PathBuf {
    std::env::temp_dir().join(format!("unicorn-test-user-{}", std::process::id()))
}

/// Binario con la memoria de búsqueda aislada: sesión propia y estado fuera del repositorio.
fn unicorn() -> Command {
    let state = std::env::temp_dir().join(format!("unicorn-test-state-{}", std::process::id()));
    let mut cmd = Command::cargo_bin("unicorn").unwrap();
    cmd.env("UNICORN_SESSION", unique_session())
        .env("UNICORN_INDEX_DIR", state)
        .env("UNICORN_HOME", test_home());
    cmd
}

/// Ejecuta en `dir` con el estado local (memoria) fuera del repositorio.
fn run_in(dir: &Path, args: &[&str]) -> (i32, String) {
    let state = std::env::temp_dir().join(format!("unicorn-test-state-{}", std::process::id()));
    exec(dir, &unique_session(), Some(&state), args)
}

/// Ejecuta en un proyecto temporal: el estado vive en su `.unicorn/`.
fn run_session(dir: &Path, session: &str, args: &[&str]) -> (i32, String) {
    exec(dir, session, None, args)
}

fn exec(dir: &Path, session: &str, state: Option<&Path>, args: &[&str]) -> (i32, String) {
    // cwd = fixtures: las rutas de salida son relativas al directorio actual
    let mut cmd = unicorn();
    match state {
        Some(state) => cmd.env("UNICORN_INDEX_DIR", state),
        None => cmd.env_remove("UNICORN_INDEX_DIR"),
    };
    let out = cmd
        .current_dir(dir)
        .env("UNICORN_SESSION", session)
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

fn json(query: &str, extra: &[&str]) -> Value {
    let mut args = vec!["search", query, "--path", ".", "--format", "json"];
    args.extend_from_slice(extra);
    let (code, out) = run(&args);
    assert_eq!(code, 0, "{out}");
    serde_json::from_str(&out).unwrap()
}

fn paths(v: &Value) -> Vec<String> {
    v["fragments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect()
}

struct TestIndex(PathBuf);

impl TestIndex {
    fn new(label: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("unicorn-{label}-{}-{nonce}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn run(&self, root: &Path, args: &[&str]) -> String {
        let (code, out) = run_session(root, &unique_session(), args);
        assert_eq!(code, 0, "{args:?}: {out}");
        out
    }
}

impl Drop for TestIndex {
    fn drop(&mut self) {
        for root in [self.0.join(".unicorn"), self.0.clone()] {
            for entry in fs::read_dir(&root).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|kind| kind.is_file()) {
                    let _ = fs::remove_file(entry.path());
                }
            }
            let _ = fs::remove_dir(root);
        }
    }
}

#[test]
fn index_updates_only_changed_files_and_search_reads_stale_files() {
    let project = TestIndex::new("incremental");
    let root = &project.0;
    let changed = root.join("changed.rs");
    let removed = root.join("removed.txt");
    fs::write(&changed, "fn original_name() {}\n").unwrap();
    fs::write(&removed, "uniqueremovedterm\n").unwrap();
    fs::write(root.join("unchanged.txt"), "unchanged\n").unwrap();

    assert!(
        project
            .run(root, &["index"])
            .contains("added: 3  updated: 0  removed: 0")
    );
    assert_eq!(
        fs::read_to_string(root.join(".unicorn/.gitignore")).unwrap(),
        "*\n"
    );

    fs::write(&changed, "/// revised\nfn modified_function() {}\n").unwrap();
    fs::write(root.join("new.txt"), "uniqueaddedterm\n").unwrap();
    fs::remove_file(&removed).unwrap();
    assert!(
        project
            .run(root, &["status"])
            .contains("STALE: 3 (new 1, modified 1, removed 1)")
    );
    for (term, path) in [
        ("uniqueaddedterm", "new.txt"),
        ("modified_function", "changed.rs"),
    ] {
        let found = project.run(root, &["search", term]);
        assert!(
            found.contains("STALE: 2") && found.contains(path),
            "{found}"
        );
    }
    let found = project.run(root, &["search", "uniqueremovedterm"]);
    assert!(!found.contains("removed.txt"), "{found}");
    let updated = project.run(root, &["index"]);
    assert!(
        updated.contains("added: 1  updated: 1  removed: 1  unchanged: 1"),
        "{updated}"
    );
    assert!(project.run(root, &["status"]).contains("STALE: 0"));

    let args = ["search", "modified_function", "--format", "json"];
    let mut direct = args.to_vec();
    direct.push("--no-index");
    assert_eq!(project.run(root, &args), project.run(root, &direct));
}

#[test]
fn indexed_and_direct_search_have_identical_output() {
    for (fixture_name, queries) in [
        (
            "basic",
            &[
                &["set_opacity"][..],
                &["setOpacity opacity", "--path", "src"],
                &[
                    "opacity layer",
                    "--mode",
                    "text",
                    "--max-fragment-lines",
                    "2",
                ],
                &["Opacity|opacity", "--mode", "regex"],
                &["opacity", "--detail", "full"],
            ][..],
        ),
        (
            "family",
            &[&["update expire", "--mode", "text"][..], &["Poller"]][..],
        ),
    ] {
        let root = fixture(fixture_name);
        let index = TestIndex::new(fixture_name);
        let index_path = index.0.to_str().unwrap();
        index.run(&root, &["index", "--index-dir", index_path]);
        for query in queries {
            let mut args = vec!["search", "--format", "json", "--index-dir", index_path];
            args.extend_from_slice(query);
            let indexed = index.run(&root, &args);
            args.push("--no-index");
            assert_eq!(indexed, index.run(&root, &args), "{query:?}");
        }
    }
}

#[test]
fn local_results_carry_their_origin_and_no_sources_line() {
    let v = json("set_opacity", &["--include", "src/**"]);
    assert_eq!(v["schema_version"], 6);
    assert_eq!(v["fragments"][0]["origin"], "local");
    assert!(v.get("sources").is_none());
    let (code, out) = run(&[
        "search",
        "set_opacity",
        "--path",
        ".",
        "--include",
        "src/**",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("SOURCES:"), "{out}");
}

#[test]
fn an_unknown_external_source_lists_the_available_ones() {
    // `--web` lista las fuentes web preseteadas (sin el feature `web`, ninguna); `--mcp`, ninguna
    // (el home aislado no tiene servidores)
    let web = if cfg!(feature = "web") {
        "wikipedia, "
    } else {
        "ninguna"
    };
    for (flag, available) in [("--web", web), ("--mcp", "ninguna")] {
        // el home de los clientes de IA también es de prueba: `--mcp` no lee configuraciones reales
        let out = unicorn()
            .env("USERPROFILE", test_home())
            .env("HOME", test_home())
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CODEX_HOME")
            .current_dir(fixtures())
            .args(["search", "opacity", flag, "nope"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("`nope`") && err.contains(&format!("disponibles: {available}")),
            "{err}"
        );
    }
}

#[test]
fn top1_is_exactly_the_set_opacity_function() {
    let v = json("set_opacity", &["--include", "src/**"]);
    let f = &v["fragments"][0];
    assert_eq!(f["path"], "src/layer.rs");
    assert_eq!(f["symbol"], "Layer::set_opacity");
    assert_eq!(f["kind"], "method");
    assert_eq!(
        f["signature"],
        "pub fn set_opacity(&mut self, opacity: f32)"
    );
    assert_eq!(f["name_match"], true);
    // solo la función (con su documentación), no el `impl` entero
    assert_eq!(f["lines"], serde_json::json!([13, 16]));
    let c = f["content"].as_str().unwrap();
    assert!(
        c.contains("pub fn set_opacity") && !c.contains("impl Layer"),
        "{c}"
    );
    assert!(!c.contains("is_visible"), "{c}");
}

#[test]
fn compact_numbers_every_line_with_its_real_number() {
    let (code, out) = run(&["search", "set_opacity", "--path", "src"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("src/layer.rs:13-16 Layer::set_opacity (method)"),
        "{out}"
    );
    assert!(
        out.contains("\n14     pub fn set_opacity(&mut self, opacity: f32) {\n"),
        "{out}"
    );
    assert!(out.contains("\n16     }\n"), "{out}");
    assert!(
        !out.contains("\nsig:"),
        "contenido con la declaración no lleva sig:\n{out}"
    );
}

#[test]
fn layer_opacity_still_returns_set_opacity_among_results() {
    let v = json("layer opacity", &[]);
    let found = v["fragments"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["symbol"] == "Layer::set_opacity" && f["path"] == "src/layer.rs");
    assert!(found, "{v}");
}

fn symbols(v: &Value) -> Vec<String> {
    v["fragments"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["symbol"].as_str().map(String::from))
        .collect()
}

#[test]
fn dart_method_is_qualified_with_its_class() {
    let v = json("setZoom", &["--include", "*.dart"]);
    let f = v["fragments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["symbol"] == "Viewport.setZoom")
        .unwrap_or_else(|| panic!("{:?}", symbols(&v)));
    assert_eq!(f["kind"], "method");
    assert_eq!(f["signature"], "void setZoom(double value)");
    let c = f["content"].as_str().unwrap();
    assert!(c.contains("_zoom = min(") && !c.contains("get zoom"), "{c}");
    // una constante de nivel superior se encuentra por su nombre exacto
    let v = json("kMaxZoom", &["--include", "*.dart"]);
    assert_eq!(v["route"], "symbol", "{v}");
    assert!(
        v["fragments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["kind"] == "const" && f["content"] == "const double kMaxZoom = 8.0;"),
        "{v}"
    );
}

#[test]
fn csharp_method_is_qualified_with_its_class() {
    let v = json("SetGain", &["--include", "*.cs"]);
    let f = &v["fragments"][0];
    assert_eq!(f["symbol"], "Mixer.SetGain");
    assert_eq!(f["kind"], "method");
    assert_eq!(f["signature"], "public void SetGain(double value)");
    assert_eq!(f["lines"], serde_json::json!([16, 20]));
}

#[test]
fn symbol_mode_returns_the_definition() {
    let v = json("set_opacity", &["--mode", "symbol"]);
    let f = &v["fragments"][0];
    assert_eq!(f["symbol"], "Layer::set_opacity");
    assert_eq!(f["score"], 1.0);
    assert!(
        f["content"]
            .as_str()
            .unwrap()
            .contains("pub fn set_opacity")
    );
    // por prefijo y por Clase.método
    let v = json("setZ", &["--mode", "symbol"]);
    assert_eq!(v["fragments"][0]["symbol"], "Viewport.setZoom");
    let v = json("Mixer.SetGain", &["--mode", "symbol"]);
    assert_eq!(v["fragments"][0]["symbol"], "Mixer.SetGain");
}

#[test]
fn identifier_query_routes_to_the_exact_definition_within_300_tokens() {
    let v = json("set_opacity", &[]);
    assert_eq!(v["route"], "symbol");
    let frs = v["fragments"].as_array().unwrap();
    assert_eq!(frs.len(), 1, "{v}");
    assert_eq!(frs[0]["symbol"], "Layer::set_opacity");
    assert_eq!(v["chars"]["budget"], 1200);
    assert!(v["chars"]["used"].as_u64().unwrap() <= 720, "{v}");
    let (_, out) = run(&["search", "Mixer.SetGain"]);
    // cabecera mínima: la vía queda en JSON y en `--detail full`
    assert!(out.starts_with("STATUS: ok  FRAGMENTS: 1/1\n"), "{out}");
}

#[test]
fn identifier_without_exact_match_falls_back_to_text() {
    let v = json("set_opaci", &[]);
    assert_eq!(v["route"], "text");
    let v = json("layer opacity", &[]);
    assert_eq!(v["route"], "text");
}

#[test]
fn mixed_query_gives_exact_definition_with_content_and_text_as_refs() {
    let q = "set_opacity layer opacity";
    let v = json(q, &[]);
    assert_eq!(v["route"], "mixed", "{v}");
    let frs = v["fragments"].as_array().unwrap();
    assert_eq!(frs[0]["symbol"], "Layer::set_opacity");
    assert!(frs[0]["content"].is_string());
    assert!(frs.len() > 1, "{v}");
    assert!(frs[1..].iter().all(|f| f.get("content").is_none()), "{v}");
    assert_eq!(v["chars"]["budget"], 1608);
    let (_, out) = run(&["search", q]);
    assert!(out.starts_with("STATUS: "), "{out}");
}

#[test]
fn mixed_query_without_an_exact_symbol_stays_text() {
    let v = json("nopeSuchThing layer opacity compositing", &[]);
    assert_eq!(v["route"], "text");
}

#[test]
fn explicit_mode_overrides_the_routing() {
    let v = json("set_opacity", &["--mode", "text"]);
    assert_eq!(v["route"], "text");
    assert!(v["coverage"].as_array().is_some_and(|c| !c.is_empty()));
}

#[test]
fn text_output_reports_coverage_and_marks_absent_terms() {
    let v = json("layer opacity unobtainiumterm", &["--include", "src/**"]);
    let cov = v["coverage"].as_array().unwrap();
    let get = |t: &str| cov.iter().find(|c| c["term"] == t).unwrap();
    assert!(get("opacity")["visible"].as_u64().unwrap() >= 1, "{v}");
    assert_eq!(get("unobtainiumterm")["visible"], 0);
    assert_eq!(get("unobtainiumterm")["candidates"], 0);
    let (_, out) = run(&[
        "search",
        "layer opacity unobtainiumterm",
        "--include",
        "src/**",
    ]);
    let line = out.lines().find(|l| l.starts_with("COVERAGE:")).unwrap();
    assert!(line.contains("unobtainiumterm ✗"), "{line}");
    assert!(line.contains("opacity ✓"), "{line}");
}

#[test]
fn regex_output_has_no_coverage_line() {
    let (_, out) = run(&["search", "fn set_opacity", "--mode", "regex"]);
    assert!(out.starts_with("STATUS: ok"), "{out}");
    assert!(!out.contains("COVERAGE"), "{out}");
}

#[test]
fn refs_link_delivered_fragments() {
    let v = json(
        "setZoom",
        &["--include", "*.dart", "--mode", "regex", "--detail", "auto"],
    );
    let frs = v["fragments"].as_array().unwrap();
    let main = frs.iter().position(|f| f["symbol"] == "main").unwrap();
    let set = frs
        .iter()
        .position(|f| f["symbol"] == "Viewport.setZoom")
        .unwrap();
    // `main` llama a `setZoom`, que también se entrega
    assert!(
        frs[main]["refs"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(set + 1)),
        "{v}"
    );
    let (code, out) = run(&[
        "search",
        "setZoom",
        "--path",
        ".",
        "--include",
        "*.dart",
        "--mode",
        "regex",
        "--detail",
        "auto",
    ]);
    assert_eq!(code, 0);
    assert!(out.contains(&format!("refs:[{}]", set + 1)), "{out}");
}

#[test]
fn unicorn_repo_header_of_score_has_constants() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates");
    let out = unicorn()
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args([
            "search",
            "score formula constantes",
            "--path",
            root.to_str().unwrap(),
            "--format",
            "json",
            "--exclude",
            "**/tests/**",
            "--detail",
            "auto",
        ])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let found = v["fragments"].as_array().unwrap().iter().any(|f| {
        f["path"].as_str().unwrap().ends_with("score.rs")
            && f["kind"] == "header"
            && f["content"]
                .as_str()
                .is_some_and(|c| c.contains("K1") && c.contains("pub const B"))
    });
    assert!(found, "{v}");
}

#[test]
fn compact_output_shows_symbol() {
    let (code, out) = run(&["search", "layer opacity", "--path", "."]);
    assert_eq!(code, 0);
    assert!(out.contains("STATUS:"), "{out}");
    assert!(out.contains("set_opacity"), "{out}");
}

#[test]
fn sensitive_ignored_binary_and_excluded_never_appear() {
    let v = json("API_KEY", &["--exclude", "generated/**"]);
    let ps = paths(&v);
    assert!(ps.contains(&"src/config.rs".to_string()), "{ps:?}");
    for p in &ps {
        assert!(!p.contains(".env"), "{p}");
        assert!(!p.contains("secret.pem"), "{p}");
        assert!(!p.contains("ignored.txt"), "{p}");
        assert!(!p.contains("generated"), "{p}");
        assert!(!p.contains("blob.bin"), "{p}");
    }
    let text = v.to_string();
    assert!(!text.contains("fake-test-value"));
    let warnings = v["warnings"].to_string();
    assert!(
        warnings.contains("skipped: 0 large, 1 binary"),
        "{warnings}"
    );
}

#[test]
fn generated_dir_is_noise_unless_named() {
    // ruido ×0.5: no se entrega, pero queda reflejado en LOW/CUT
    let v = json("API_KEY", &["--mode", "text"]);
    assert!(
        !paths(&v).iter().any(|p| p.starts_with("generated/")),
        "{v}"
    );
    assert!(
        v["below_min"].as_u64().unwrap() + v["cut_count"].as_u64().unwrap() >= 1,
        "{v}"
    );
    // la consulta lo nombra: sin penalización
    let ps = paths(&json("API_KEY generated", &["--mode", "text"]));
    assert!(ps.iter().any(|p| p.starts_with("generated/")), "{ps:?}");
}

#[test]
fn include_does_not_resurrect_gitignored_or_sensitive() {
    let v = json(
        "API_KEY",
        &[
            "--include",
            "*.txt",
            "--include",
            "*.pem",
            "--include",
            ".env",
        ],
    );
    assert!(paths(&v).is_empty(), "{:?}", paths(&v));
}

#[test]
fn include_md_returns_only_readme_with_heading_path() {
    let v = json("opacity layer", &["--include", "*.md"]);
    let frs = v["fragments"].as_array().unwrap();
    assert!(!frs.is_empty());
    for f in frs {
        assert_eq!(f["path"], "README.md");
        assert_eq!(f["kind"], "section");
    }
    assert_eq!(frs[0]["symbol"], "Demo > Capas");
}

#[test]
fn markdown_nested_heading_path() {
    let v = json("terminal", &["--include", "*.md"]);
    assert_eq!(v["fragments"][0]["symbol"], "Demo > Instalación > Windows");
}

#[test]
fn regex_mode_reports_matches() {
    let v = json(r"fn\s+set_\w+", &["--mode", "regex", "--detail", "auto"]);
    let f = &v["fragments"][0];
    assert_eq!(f["path"], "src/layer.rs");
    assert_eq!(f["matches"][0], "fn set_opacity");
}

#[test]
fn invalid_regex_exits_2() {
    unicorn()
        .args(["search", "fn(", "--mode", "regex", "--path", "."])
        .assert()
        .code(2);
}

#[test]
fn missing_path_exits_2() {
    unicorn()
        .args(["search", "x", "--path", "no/existe/en/ningun/lado"])
        .assert()
        .code(2);
}

#[test]
fn no_matches_is_empty_exit_0() {
    let (code, out) = run(&["search", "zzzqqqxxx", "--path", "."]);
    assert_eq!(code, 0);
    assert!(out.contains("STATUS: empty"), "{out}");
}

#[test]
fn detail_full_delivers_whole_file_once() {
    let v = json(
        "layer opacity",
        &["--detail", "full", "--include", "src/layer.rs"],
    );
    let frs = v["fragments"].as_array().unwrap();
    assert_eq!(frs.len(), 1);
    assert_eq!(frs[0]["lines"][0], 1);
    let src = std::fs::read_to_string(fixtures().join("src/layer.rs")).unwrap();
    assert_eq!(
        frs[0]["lines"][1].as_u64().unwrap() as usize,
        src.lines().count()
    );
}

#[test]
fn low_confidence_when_terms_missing() {
    let v = json(
        "opacity unobtainiumterm otroinexistente",
        &["--include", "src/**"],
    );
    assert_eq!(v["status"], "weak");
}

#[test]
fn large_files_are_skipped_and_counted() {
    let dir = std::env::temp_dir().join(format!("unicorn-large-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut big = String::from("needle\n");
    big.push_str(&"x".repeat(1024 * 1024 + 10));
    std::fs::write(dir.join("big.txt"), big).unwrap();
    std::fs::write(dir.join("small.txt"), "a needle here\n").unwrap();
    let (code, out) = run(&[
        "search",
        "needle",
        "--path",
        dir.to_str().unwrap(),
        "--format",
        "json",
    ]);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(code, 0);
    let v: Value = serde_json::from_str(&out).unwrap();
    // fuera del directorio actual: ruta absoluta con `/`
    let ps = paths(&v);
    assert_eq!(ps.len(), 1);
    assert!(
        ps[0].ends_with("/small.txt") && !ps[0].contains('\\'),
        "{ps:?}"
    );
    assert!(
        v["warnings"]
            .to_string()
            .contains("skipped: 1 large, 0 binary")
    );
}

#[test]
fn works_without_git_repo_from_cwd_default_path() {
    let out = unicorn()
        .current_dir(fixtures())
        .args(["search", "layer opacity", "--format", "json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["fragments"][0]["path"], "src/layer.rs");
}

#[test]
fn map_counts_and_excludes_sensitive_and_ignored() {
    let (code, out) = run(&["map", "--path", "."]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("FILES: 11"), "{out}"); // incluye .gitignore (ocultos por defecto)
    assert!(out.contains("src/ 3 rust"), "{out}");
    assert!(out.contains("web/ 1 ts"), "{out}");
    assert!(out.contains("README.md"), "{out}");
    for hidden in [".env", "secret.pem", "ignored.txt"] {
        assert!(!out.contains(hidden), "{hidden} apareció en: {out}");
    }
}

#[test]
fn map_json_and_depth() {
    let (code, out) = run(&["map", "--path", ".", "--format", "json", "--depth", "1"]);
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["files"], 11);
    let src = v["dirs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] == "src")
        .unwrap();
    assert_eq!(src["files"], 3);
    assert_eq!(src["lang"], "rust");
    let s = out.replace(' ', "");
    assert!(!s.contains("secret.pem") && !s.contains("\".env\""));
}

#[test]
fn paths_are_relative_to_cwd_not_to_path_arg() {
    let parent = fixtures().join("..");
    let out = unicorn()
        .current_dir(&parent)
        .args([
            "search",
            "set_opacity",
            "--path",
            "basic/src",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["fragments"][0]["path"], "basic/src/layer.rs");
}

#[test]
fn eval_fixtures_basic_has_full_recall() {
    let bench =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/basic-queries.json");
    // cwd distinto de los fixtures: las rutas relativas del archivo se resuelven contra él
    let out = unicorn()
        .args([
            "eval",
            bench.to_str().unwrap(),
            "--k",
            "10",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["summary"]["recall"], 1.0);
    assert_eq!(v["summary"]["k"], 10);
    assert!(v["queries"].as_array().unwrap().len() >= 6);
    assert!(
        v["queries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|q| q["recall"] == 1.0)
    );
}

#[test]
fn no_hidden_skips_dotfiles() {
    let (code, out) = run(&["map", "--path", ".", "--no-hidden"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("FILES: 10"), "{out}");
    assert!(!out.contains(".gitignore"), "{out}");
}

#[test]
fn family_completes_the_flow_with_refs_from_the_second_pass() {
    // `Start`, `Get` y `Stop` no contienen ningún término de la consulta: los trae la segunda pasada
    let dir = fixture("family");
    let (code, out) = run_in(&dir, &["search", "update expire", "--format", "json"]);
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let family = &v["families"][0];
    assert_eq!(family["root"], "LocationShare");
    let labels: Vec<&str> = family["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["label"].as_str().unwrap())
        .collect();
    for verb in ["Start", "Update", "Get", "Stop"] {
        assert!(labels.contains(&verb), "{verb} en {labels:?}");
    }
    // cada miembro apunta a un fragmento entregado y los ausentes de la consulta van sin contenido
    for m in family["members"].as_array().unwrap() {
        let n = m["fragment"].as_u64().unwrap() as usize;
        let f = &v["fragments"][n - 1];
        assert_eq!(m["content"], f.get("content").is_some());
        if m["label"] != "Update" {
            assert!(f.get("content").is_none(), "{f}");
        }
    }
    let (_, compact) = run_in(&dir, &["search", "update expire"]);
    assert!(compact.contains("FAMILY: LocationShare → "), "{compact}");
    assert!(
        compact.contains("Stop[") && compact.contains("](ref)"),
        "{compact}"
    );
}

#[test]
fn oversized_container_is_delivered_as_a_schema() {
    let dir = fixture("family");
    let (code, out) = run_in(
        &dir,
        &[
            "search",
            "NotificationPoller",
            "--format",
            "json",
            "--detail",
            "auto",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let container = v["fragments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["kind"] == "impl")
        .expect("impl entregado");
    assert!(container.get("content").is_none(), "{container}");
    let members = container["schema"].as_array().unwrap();
    assert!(members.len() >= 10, "{members:?}");
    assert_eq!(members[0]["signature"], "pub fn step_0(&mut self) -> u32");
    assert_eq!(members[0]["lines"], serde_json::json!([7, 13]));
    let (_, compact) = run_in(&dir, &["search", "NotificationPoller", "--detail", "auto"]);
    assert!(
        compact.contains(
            "members:
  7-13 pub fn step_0"
        ),
        "{compact}"
    );
}

#[test]
fn expansion_flags_find_inflections_and_synonyms_only_when_enabled() {
    let project = TestIndex::new("expansion");
    let root = &project.0;
    fs::write(
        root.join("cleanup.md"),
        "# Cleanup

The worker will purge tokens after expiration.
",
    )
    .unwrap();
    fs::write(
        root.join("other.md"),
        "# Other

Nothing relevant here.
",
    )
    .unwrap();
    let search = |extra: &[&str]| -> Value {
        let mut args = vec![
            "search",
            "remove expire",
            "--path",
            ".",
            "--no-index",
            "--format",
            "json",
        ];
        args.extend_from_slice(extra);
        serde_json::from_str(&project.run(root, &args)).unwrap()
    };

    let plain = search(&["--no-synonyms"]);
    assert!(
        !paths(&plain).contains(&"cleanup.md".to_string()),
        "{plain}"
    );
    assert!(plain["expanded"].as_array().is_none_or(Vec::is_empty));

    let stem = search(&["--stem", "--no-synonyms"]);
    assert!(paths(&stem).contains(&"cleanup.md".to_string()), "{stem}");
    let expanded: Vec<_> = stem["expanded"].as_array().unwrap().iter().collect();
    assert!(expanded.contains(&&Value::from("expiration")), "{stem}");

    // los sinónimos están activos por defecto
    let synonyms = search(&[]);
    assert!(
        paths(&synonyms).contains(&"cleanup.md".to_string()),
        "{synonyms}"
    );
    let expanded: Vec<_> = synonyms["expanded"].as_array().unwrap().iter().collect();
    assert!(expanded.contains(&&Value::from("purge")), "{synonyms}");
}

/// Proyecto temporal con seis archivos que coinciden con `memoryterm`.
fn memory_project(label: &str) -> TestIndex {
    let project = TestIndex::new(label);
    for i in 1..=6 {
        let body = format!(
            "fn handler_{i}() {{
    // memoryterm {i}
}}
"
        );
        fs::write(project.0.join(format!("file{i}.rs")), body).unwrap();
    }
    project
}

/// Búsqueda JSON en la sesión `session`: rutas de los fragmentos y respuesta completa.
fn memory_search(project: &TestIndex, session: &str, extra: &[&str]) -> (Vec<String>, Value) {
    let mut args = vec!["search", "memoryterm", "--format", "json"];
    if !extra.contains(&"--max-fragments") {
        args.extend(["--max-fragments", "2"]);
    }
    args.extend_from_slice(extra);
    let (code, out) = run_session(&project.0, session, &args);
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    (paths(&v), v)
}

#[test]
fn repeating_the_same_search_returns_what_comes_next() {
    let project = memory_project("memory-repeat");
    let (first, v1) = memory_search(&project, "a", &[]);
    let (second, v2) = memory_search(&project, "a", &[]);
    assert_eq!(first.len(), 2);
    assert_eq!(second.len(), 2);
    assert!(
        first.iter().all(|p| !second.contains(p)),
        "{first:?} {second:?}"
    );
    assert!(v1.get("offset").is_none());
    assert_eq!(v2["offset"], 2);
    // otra sesión empieza de cero
    assert_eq!(memory_search(&project, "b", &[]).0, first);
    // cuando se acaba, vuelve a empezar con aviso (un vacío se leería como "no hay
    // evidencia"), y --fresh reinicia
    memory_search(&project, "a", &[]);
    let (again, v4) = memory_search(&project, "a", &[]);
    assert_eq!(again, first);
    assert_ne!(v4["status"], "empty");
    assert!(v4.get("offset").is_none(), "{v4}");
    assert!(v4["warnings"].to_string().contains("nothing new"), "{v4}");
    let (code, out) = run_session(
        &project.0,
        "a",
        &["search", "memoryterm", "--max-fragments", "2"],
    );
    assert_eq!(code, 0);
    assert!(out.contains("OFFSET: 2"), "{out}");
    assert_eq!(memory_search(&project, "a", &["--fresh"]).0, first);
}

#[test]
fn a_different_parameter_never_excludes_implicitly() {
    let project = memory_project("memory-params");
    let (first, _) = memory_search(&project, "a", &[]);
    for extra in [
        &["--max-tokens", "1400"][..],
        &["--detail", "refs"],
        &["--stem"],
    ] {
        let (again, v) = memory_search(&project, "a", extra);
        assert!(v.get("offset").is_none(), "{extra:?}");
        assert_eq!(again.len(), 2, "{extra:?}");
        if extra[0] != "--detail" {
            assert_eq!(again, first, "{extra:?}");
        }
    }
}

#[test]
fn explicit_offset_skips_the_first_results() {
    let project = memory_project("memory-offset");
    let (all, _) = memory_search(&project, "a", &["--max-fragments", "6", "--fresh"]);
    let (skipped, v) = memory_search(&project, "b", &["--offset", "3", "--max-fragments", "6"]);
    assert_eq!(skipped, all[3..]);
    assert_eq!(v["offset"], 3);
    // el offset explícito es parte de la clave; agotada, la repetición vuelve a ese offset
    let (next, v) = memory_search(&project, "b", &["--offset", "3", "--max-fragments", "6"]);
    assert!(next == all[3..] && v["offset"] == 3, "{v}");
}

#[test]
fn a_changed_candidate_list_discards_the_memory() {
    let project = memory_project("memory-changed");
    let (first, _) = memory_search(&project, "a", &[]);
    fs::write(
        project.0.join("file0.rs"),
        "fn handler_0() {
    // memoryterm memoryterm memoryterm
}
",
    )
    .unwrap();
    let (again, v) = memory_search(&project, "a", &[]);
    assert!(v.get("offset").is_none(), "{v}");
    assert_eq!(again.len(), 2);
    assert_ne!(again, first);
}

#[test]
fn status_without_index_still_reports_the_semantic_engine() {
    let project = TestIndex::new("status-none");
    fs::write(project.0.join("a.rs"), "fn a() {}\n").unwrap();
    let out = Command::cargo_bin("unicorn")
        .unwrap()
        .env_remove("UNICORN_INDEX_DIR")
        .env("UNICORN_HOME", test_home())
        .args(["status", "--path"])
        .arg(&project.0)
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("INDEX: none"), "{text}");
    assert!(text.contains("SEMANTIC: "), "{text}");
}

#[test]
fn search_without_index_keeps_state_out_of_the_project() {
    let home = std::env::temp_dir().join(format!("unicorn-test-home-{}", std::process::id()));
    let root = fixtures();
    let out = unicorn()
        .env_remove("UNICORN_INDEX_DIR")
        .env_remove("UNICORN_HOME")
        .env("USERPROFILE", &home)
        .env("HOME", &home)
        .current_dir(&root)
        .args(["search", "layer opacity", "--path", "src"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(!root.join(".unicorn").exists());
    assert!(!root.join("src/.unicorn").exists());
    assert!(home.join(".unicorn/tmp/memory.db").is_file());
    let _ = fs::remove_dir_all(&home);
}

/// Las formas de escribir una ruta en `--exclude` excluyen lo mismo y lo dicen en `FILTER`.
#[test]
fn exclude_accepts_relative_dot_absolute_and_backslash_paths() {
    let abs = fixtures().join("src");
    let abs = abs.to_string_lossy();
    let mut forms = vec!["src", "src/", "./src", abs.as_ref()];
    if cfg!(windows) {
        forms.push(r".\src");
    }
    for form in forms {
        let v = json("API_KEY", &["--exclude", form]);
        let ps = paths(&v);
        assert!(ps.iter().all(|p| !p.starts_with("src/")), "{form}: {ps:?}");
        assert_eq!(v["filters"]["excluded_dirs"], 1, "{form}: {}", v["filters"]);
        assert!(
            v["filters"]["unmatched"].as_array().unwrap().is_empty(),
            "{form}"
        );
    }
    let ps = paths(&json("API_KEY", &[]));
    assert!(ps.contains(&"src/config.rs".to_string()), "{ps:?}");
}

#[test]
fn exclude_parent_path_from_a_subdirectory() {
    let (code, out) = run_in(
        &fixtures().join("lib"),
        &["search", "API_KEY", "--path", "..", "--exclude", "../src"],
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("FILTER: -/src"), "{out}");
    assert!(!out.contains("src/config.rs"), "{out}");
}

#[test]
fn exclude_takes_a_comma_list() {
    let v = json("API_KEY", &["--exclude", "src/,generated/**"]);
    let ps = paths(&v);
    assert!(
        ps.iter()
            .all(|p| !p.starts_with("src/") && !p.starts_with("generated/")),
        "{ps:?}"
    );
    assert_eq!(
        v["filters"]["exclude"],
        serde_json::json!(["src/", "generated/**"])
    );
}

#[test]
fn a_pattern_that_matches_nothing_is_reported() {
    let (code, out) = run(&["search", "API_KEY", "--path", ".", "--exclude", "nada/"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("FILTER: -nada/") && out.contains("no match: nada/"),
        "{out}"
    );
}

#[test]
fn a_path_outside_the_search_is_an_error() {
    let (code, _) = run(&[
        "search",
        "API_KEY",
        "--path",
        ".",
        "--exclude",
        "../elsewhere",
    ]);
    assert_ne!(code, 0);
}

#[test]
fn without_filters_there_is_no_filter_line() {
    let (code, out) = run(&["search", "API_KEY", "--path", "."]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("FILTER"), "{out}");
    assert!(json("API_KEY", &[]).get("filters").is_none());
}

/// Carpeta de prueba para `--include`/`--exclude`: carpetas, nombres y patrones.
fn include_tree() -> TestIndex {
    let project = TestIndex::new("include");
    let root = &project.0;
    for dir in ["docs/api", "src/docs", "other"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    for file in [
        "docs/a.md",
        "docs/api/b.rs",
        "src/main.rs",
        "src/docs/c.rs",
        "other/docs",
        "README.md",
    ] {
        fs::write(root.join(file), format!("zebra marker {file}\n")).unwrap();
    }
    project
}

fn found_in(root: &Path, flags: &[&str]) -> Vec<String> {
    let mut args = vec![
        "search",
        "zebra",
        "--no-index",
        "--min-score",
        "0",
        "--format",
        "json",
    ];
    args.extend_from_slice(flags);
    let (code, out) = run_in(root, &args);
    assert_eq!(code, 0, "{flags:?}: {out}");
    let mut found = paths(&serde_json::from_str(&out).unwrap());
    found.sort();
    found
}

#[test]
fn include_takes_folders_names_and_file_patterns() {
    let project = include_tree();
    let root = &project.0;
    // `docs/`: cualquier carpeta llamada docs; `./docs`: solo la de la raíz
    let docs = ["docs/a.md", "docs/api/b.rs"];
    assert_eq!(
        found_in(root, &["--include", "docs/"]),
        ["docs/a.md", "docs/api/b.rs", "src/docs/c.rs"]
    );
    assert_eq!(found_in(root, &["--include", "./docs"]), docs);
    assert_eq!(
        found_in(root, &["--include", "src/docs"]),
        ["src/docs/c.rs"]
    );
    assert_eq!(
        found_in(root, &["--include", "docs"]),
        ["docs/a.md", "docs/api/b.rs", "other/docs", "src/docs/c.rs"]
    );
    assert_eq!(
        found_in(root, &["--include", "*.md"]),
        ["README.md", "docs/a.md"]
    );
    assert_eq!(found_in(root, &["--include", "docs/*.md"]), ["docs/a.md"]);
    let abs = root.join("docs").to_string_lossy().into_owned();
    assert_eq!(found_in(root, &["--include", &abs]), docs);
}

#[test]
fn include_and_exclude_combine() {
    let project = include_tree();
    let root = &project.0;
    assert_eq!(
        found_in(root, &["--include", "docs/", "--exclude", "*.rs"]),
        ["docs/a.md"]
    );
    assert_eq!(
        found_in(root, &["--exclude", "docs/"]),
        ["README.md", "other/docs", "src/main.rs"]
    );
    let (code, _) = run_in(root, &["search", "zebra", "--only", "code"]);
    assert_ne!(code, 0, "--only ya no existe");
}

#[test]
fn kind_const_returns_only_constants() {
    let project = TestIndex::new("kind-const");
    let root = &project.0;
    fs::write(
        root.join("limits.rs"),
        "use std::fmt;\n\n/// Tope de capas.\npub const MAX_LAYERS: u32 = 100;\n\npub fn max_layers_for(width: u32) -> u32 {\n    // capas según el ancho\n    MAX_LAYERS.min(width / 10)\n}\n\npub struct Layers {\n    count: u32,\n}\n",
    )
    .unwrap();
    let all = project.run(
        root,
        &["search", "max layers", "--fresh", "--format", "json"],
    );
    let all: Value = serde_json::from_str(&all).unwrap();
    assert!(
        all["fragments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["kind"] == "fn"),
        "{all}"
    );
    let out = project.run(
        root,
        &[
            "search",
            "max layers",
            "--kind",
            "const",
            "--fresh",
            "--format",
            "json",
        ],
    );
    let v: Value = serde_json::from_str(&out).unwrap();
    let kinds: Vec<_> = v["fragments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["kind"].as_str().unwrap_or("").to_string())
        .collect();
    assert!(!kinds.is_empty(), "{out}");
    assert!(
        kinds.iter().all(|k| k == "const" || k == "header"),
        "{kinds:?}"
    );
    assert_eq!(v["filters"]["kind"], serde_json::json!(["const"]));
    let compact = project.run(
        root,
        &["search", "max layers", "--kind", "const", "--fresh"],
    );
    assert!(compact.contains("FILTER: kind: const\n"), "{compact}");
}

#[test]
fn unknown_kind_lists_the_valid_ones() {
    let mut cmd = unicorn();
    let out = cmd
        .current_dir(fixtures())
        .args(["search", "layer", "--kind", "funcion"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("fn, type, const, doc, text"), "{err}");
}

fn must_not_project() -> TestIndex {
    let project = TestIndex::new("must-not");
    let root = &project.0;
    fs::write(
        root.join("save.dart"),
        "class Saver {\n  /// guarda el documento\n  void save() {\n    if (_isBusy()) return;\n    write();\n  }\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("load.dart"),
        "class Loader {\n  /// guarda una copia al cargar\n  void load() {\n    read();\n  }\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("proto.dart"),
        "class ProtoSaver {\n  /// guarda en proto\n  void saveProto() {\n    proto.write();\n  }\n}\n",
    )
    .unwrap();
    project
}

#[test]
fn must_keeps_only_fragments_with_the_term_and_not_drops_them() {
    let project = must_not_project();
    let root = &project.0;
    let base = project.run(root, &["search", "guarda", "--fresh", "--min-score", "0"]);
    assert!(
        base.contains("proto.dart") && base.contains("save.dart"),
        "{base}"
    );
    let must = project.run(
        root,
        &[
            "search",
            "guarda",
            "--must",
            "isBusy",
            "--fresh",
            "--min-score",
            "0",
        ],
    );
    assert!(
        must.contains("save.dart") && !must.contains("load.dart"),
        "{must}"
    );
    assert!(!must.contains("proto.dart"), "{must}");
    assert!(must.contains("FILTER: must: isBusy\n"), "{must}");
    let not = project.run(
        root,
        &[
            "search",
            "guarda",
            "--not",
            "proto",
            "--fresh",
            "--min-score",
            "0",
        ],
    );
    assert!(
        !not.contains("proto.dart") && not.contains("save.dart"),
        "{not}"
    );
}

#[test]
fn a_must_that_empties_the_search_shows_the_filter() {
    let project = must_not_project();
    let root = &project.0;
    let out = project.run(root, &["search", "guarda", "--must", "nowhere", "--fresh"]);
    assert!(out.contains("STATUS: empty"), "{out}");
    assert!(out.contains("FILTER: must: nowhere"), "{out}");
}

#[test]
fn prefer_moves_a_path_up_without_dropping_the_rest() {
    let project = TestIndex::new("prefer");
    let root = &project.0;
    fs::create_dir_all(root.join("ui")).unwrap();
    fs::create_dir_all(root.join("state")).unwrap();
    fs::write(
        root.join("ui/panel.dart"),
        "/// autosave delay shown in the panel\nvoid panelLabel() {\n  show();\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("state/saver.dart"),
        "/// autosave delay: the autosave waits this delay\nvoid saveLater() {\n  wait();\n}\n",
    )
    .unwrap();
    let order = |extra: &[&str]| -> Vec<String> {
        let mut args = vec![
            "search",
            "autosave delay",
            "--fresh",
            "--format",
            "json",
            "--min-score",
            "0",
        ];
        args.extend_from_slice(extra);
        let v: Value = serde_json::from_str(&project.run(root, &args)).unwrap();
        paths(&v)
    };
    let base = order(&[]);
    assert_eq!(
        base.first().map(String::as_str),
        Some("state/saver.dart"),
        "{base:?}"
    );
    let preferred = order(&["--prefer", "./ui/"]);
    assert_eq!(
        preferred.first().map(String::as_str),
        Some("ui/panel.dart"),
        "{preferred:?}"
    );
    assert!(
        preferred.contains(&"state/saver.dart".to_string()),
        "{preferred:?}"
    );
    let compact = project.run(
        root,
        &["search", "autosave delay", "--fresh", "--prefer", "state/"],
    );
    assert!(compact.contains("FILTER: prefer: state/\n"), "{compact}");
}

#[test]
fn near_lifts_what_the_viewed_code_calls() {
    let project = TestIndex::new("near");
    let root = &project.0;
    fs::write(
        root.join("ui.dart"),
        "void showTiles() {\n  engine.paintTiles(count);\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("core.rs"),
        "pub fn pe_paint_tiles(count: u32) {\n    push(count);\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("other.rs"),
        "/// tiles count\npub fn tiles_count_total() -> u32 {\n    0\n}\n",
    )
    .unwrap();
    let order = |extra: &[&str]| -> Vec<String> {
        let mut args = vec![
            "search",
            "tiles count",
            "--fresh",
            "--format",
            "json",
            "--min-score",
            "0",
        ];
        args.extend_from_slice(extra);
        let v: Value = serde_json::from_str(&project.run(root, &args)).unwrap();
        paths(&v)
    };
    let base = order(&[]);
    let near = order(&["--near", "ui.dart:2"]);
    let at = |v: &[String], p: &str| v.iter().position(|x| x == p);
    assert!(
        at(&near, "core.rs") < at(&base, "core.rs").or(Some(usize::MAX)),
        "{base:?} → {near:?}"
    );
    assert!(at(&near, "core.rs") < at(&near, "other.rs"), "{near:?}");
    let compact = project.run(
        root,
        &[
            "search",
            "tiles count",
            "--fresh",
            "--near",
            "ui.dart:2",
            "--detail",
            "full",
        ],
    );
    assert!(compact.contains("FILTER: near: ui.dart:2\n"), "{compact}");
    assert!(compact.contains("+paint_tiles"), "{compact}");
}

fn files_project() -> TestIndex {
    let project = TestIndex::new("files");
    let root = &project.0;
    fs::create_dir_all(root.join("tools/file_explorer")).unwrap();
    fs::write(root.join("tools/explorer.bin"), b"AB\0\0binary").unwrap();
    fs::write(root.join("tools/FileExplorer.bin"), b"AB\0\0binary").unwrap();
    fs::write(
        root.join("tools/file_explorer/readme.txt"),
        "how to explore\n",
    )
    .unwrap();
    fs::write(root.join("tools/notes.txt"), "nothing\n").unwrap();
    fs::write(root.join(".env"), "SECRET=1\n").unwrap();
    fs::write(root.join("explore.pem"), "key\n").unwrap();
    project
}

#[test]
fn files_finds_binaries_by_glob_and_never_sensitive_ones() {
    let project = files_project();
    let root = &project.0;
    let out = project.run(root, &["files", "*explore*"]);
    assert!(out.starts_with("FILES: *explore*\nSTATUS: ok\n"), "{out}");
    assert!(
        out.contains("tools/explorer.bin ·") && out.contains("· binary"),
        "{out}"
    );
    assert!(out.contains("tools/FileExplorer.bin"), "{out}");
    assert!(
        out.contains("tools/file_explorer/ · 1 files · dir"),
        "{out}"
    );
    assert!(!out.contains(".pem") && !out.contains(".env"), "{out}");
    let excluded = project.run(
        root,
        &["files", "*explore*", "--exclude", "tools/file_explorer/"],
    );
    assert!(
        !excluded.contains("readme.txt") && excluded.contains("FILTER: -tools/file_explorer/"),
        "{excluded}"
    );
}

#[test]
fn files_terms_prefer_the_name_and_json_lists_items() {
    let project = files_project();
    let root = &project.0;
    let out = project.run(root, &["files", "file explorer", "--format", "json"]);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["schema_version"], 5);
    let items = v["names"]["items"].as_array().unwrap();
    assert_eq!(items[0]["path"], "tools/FileExplorer.bin", "{out}");
    assert_eq!(items[0]["kind"], "binary");
    assert!(
        items.iter().all(|i| i["path"] != "tools/notes.txt"),
        "{out}"
    );
}

#[test]
fn files_limits_apply_and_search_no_longer_takes_files() {
    let project = files_project();
    let root = &project.0;
    let limited = project.run(root, &["files", "*explore*", "--limit", "1"]);
    assert!(
        limited.contains("NAMES: 1/") && limited.contains("MORE: "),
        "{limited}"
    );
    let partial = project.run(root, &["files", "*", "--timeout", "0.000001"]);
    assert!(partial.contains("STATUS: partial"), "{partial}");
    let (code, _) = run_in(root, &["search", "explore", "--files", "*.txt"]);
    assert_ne!(code, 0, "search --files ya no existe");
}

#[test]
fn search_without_query_is_an_error() {
    let (code, _) = run(&["search", "--path", "."]);
    assert_ne!(code, 0);
}

#[test]
fn content_timeout_marks_the_search_partial() {
    let (code, out) = run(&[
        "search",
        "layer opacity",
        "--path",
        ".",
        "--timeout",
        "0.000001",
        "--no-index",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("STATUS: partial"), "{out}");
}

#[test]
fn regex_flag_equals_mode_regex_and_query_flag_equals_positional() {
    let pattern = r"fn\s+set_\w+";
    let (c1, flag) = run(&["search", "--regex", pattern, "--fresh"]);
    let (c2, mode) = run(&["search", pattern, "--mode", "regex", "--fresh"]);
    assert_eq!((c1, c2), (0, 0), "{flag}\n{mode}");
    assert_eq!(flag, mode);
    let (_, by_flag) = run(&["search", "--query", "layer opacity", "--fresh"]);
    let (_, positional) = run(&["search", "layer opacity", "--fresh"]);
    assert_eq!(by_flag, positional);
    // palabras y --regex a la vez: manda el regex y se avisa (un error le costaría otra llamada)
    let (code, out) = run(&["search", "layer", "--regex", "opacity", "--path", "."]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("NOTE: words ignored with --regex: layer"),
        "{out}"
    );
    // palabras sin comillas = una consulta entre comillas
    let (_, quoted) = run(&["search", "layer opacity", "--fresh"]);
    let (_, unquoted) = run(&["search", "layer", "opacity", "--fresh"]);
    assert_eq!(quoted, unquoted);
    let (code, out) = run(&["search", "--regex", "x", "--mode", "semantic"]);
    assert_ne!(code, 0, "{out}");
}

#[test]
fn a_filter_that_leaves_the_evidence_out_says_where_it_is() {
    // `opacity` está en `layer.rs`: filtrar por otro archivo sale débil o vacío y avisa
    let (code, out) = run(&["search", "opacity", "--path", ".", "--include", "*.dart"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("NOTE: outside the filters:") && out.contains("drop --include"),
        "{out}"
    );
    // con el filtro correcto, nada que avisar
    let (_, out) = run(&["search", "opacity", "--path", ".", "--include", "*.rs"]);
    assert!(!out.contains("outside the filters"), "{out}");
}

#[test]
fn locate_is_the_default_one_line_per_hit_with_its_matching_lines() {
    let (code, out) = run(&["search", "opacity", "--path", "."]);
    assert_eq!(code, 0, "{out}");
    // cabecera mínima: ni QUERY, ni ROUTE, ni CHARS
    assert!(out.starts_with("STATUS: "), "{out}");
    assert!(!out.contains("QUERY:") && !out.contains("CHARS:"), "{out}");
    let v = json("opacity", &[]);
    assert_eq!(v["chars"]["budget"], 2000);
    let frs = v["fragments"].as_array().unwrap();
    // solo el primero puede llevar contenido; los demás, sus líneas coincidentes
    assert!(frs[1..].iter().all(|f| f.get("content").is_none()), "{v}");
    assert!(frs[1..].iter().any(|f| f["hits"].is_array()), "{v}");
}

#[test]
fn a_search_where_no_fragment_contains_the_words_is_empty() {
    let (code, out) = run(&["search", "zzqtpu", "--path", ".", "--no-synonyms"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("STATUS: empty"), "{out}");
    assert!(out.contains("EMPTY: "), "{out}");
}

#[test]
fn regex_word_flag_skips_matches_inside_identifiers() {
    let (code, out) = run(&[
        "search", "--regex", "zoom", "-w", "-i", "--path", ".", "--format", "json",
    ]);
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let all: Vec<String> = v["fragments"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|f| f["hits"].as_array().cloned().unwrap_or_default())
        .map(|h| h["text"].as_str().unwrap().to_owned())
        .collect();
    assert!(!all.is_empty(), "{v}");
    // `-w` exige palabra completa: `setZoom` y `kMaxZoom` no cuentan
    assert!(
        all.iter().all(|l| l
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "zoom")),
        "{all:?}"
    );
    // como `rg -w`: un patrón que termina en `(` sigue siendo palabra completa
    let (code, out) = run(&["search", "--regex", r"set_opacity\(", "-w", "--path", "."]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("layer.rs"), "{out}");
    let (code, _) = run(&["search", "x", "-w", "--path", "."]);
    assert_eq!(code, 2, "-w sin --regex es un error de uso");
}

#[test]
fn def_finds_the_declaration_and_refs_the_uses() {
    let (code, out) = run(&["def", "setZoom", "--path", "."]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("lib/viewport.dart:"), "{out}");
    assert!(out.contains("void setZoom(double value)"), "{out}");
    let (code, out) = run(&["refs", "setZoom", "--path", ".", "--format", "json"]);
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let hits: Vec<&str> = v["fragments"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|f| f["hits"].as_array().unwrap().iter())
        .map(|h| h["text"].as_str().unwrap())
        .collect();
    assert_eq!(hits, ["v.setZoom(2);"], "{v}");
}
