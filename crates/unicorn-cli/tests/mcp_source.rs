//! `unicorn search --mcp` de punta a punta contra el servidor falso `fake-mcp`. El estado de
//! Unicorn (`UNICORN_HOME`), el home de los clientes y el proyecto viven en una carpeta
//! temporal: ninguna prueba toca `~/.unicorn` ni las configuraciones reales.

mod common;

use common::{SECRET, Sandbox, contains, text};

#[test]
fn mcp_flag_returns_candidates_with_canonical_refs() {
    let sb = Sandbox::new("json");
    let out = sb.search(&["--mcp", "fake"]);
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    assert!(stdout.contains("mcp:fake:PROJ-1"), "{stdout}");
    assert!(stdout.contains("SOURCES: fake ✓3"), "{stdout}");
}

#[test]
fn auth_server_is_reported_and_then_unavailable() {
    let sb = Sandbox::new("auth");
    let first = sb.search(&["--mcp", "fake"]);
    let stdout = text(&first.stdout);
    assert!(stdout.contains("fake ✗ requiere autenticación"), "{stdout}");

    let second = sb.search(&["--mcp", "fake"]);
    assert!(!second.status.success());
    let stderr = text(&second.stderr);
    assert!(
        stderr.contains("desactivada: requiere autenticación"),
        "{stderr}"
    );
}

#[test]
fn server_env_never_reaches_the_output_or_sources_db() {
    let sb = Sandbox::new("json");
    let out = sb.search(&["--mcp", "fake"]);
    let stdout = text(&out.stdout);
    // El servidor recibió el valor (lo avisa sin repetirlo)...
    assert!(stdout.contains("token received"), "{stdout}");
    // ...y no está ni en la salida ni en nada de lo que Unicorn guarda.
    for shown in [&out.stdout, &out.stderr] {
        assert!(!contains(shown, SECRET));
    }
    let json = sb.search(&["--mcp", "fake", "--format", "json"]);
    assert!(!contains(&json.stdout, SECRET) && !contains(&json.stderr, SECRET));
    let db = sb.sources_db();
    assert!(!db.is_empty(), "no se creó sources.db");
    assert!(!contains(&db, SECRET));
}

#[test]
fn read_opens_an_mcp_resource_through_its_read_tool() {
    let sb = Sandbox::new("json");
    let out = sb.run(&["read", "mcp:fake:PROJ-1"]);
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.starts_with("SOURCE: mcp:fake  ID: PROJ-1\n"),
        "{stdout}"
    );
    assert!(stdout.contains("DATA: quoted external content"), "{stdout}");
    assert!(stdout.contains("[1] mcp:fake:PROJ-1"), "{stdout}");
    assert!(stdout.contains("Full body of PROJ-1"), "{stdout}");
    assert!(!contains(&out.stdout, SECRET));
}

#[test]
fn read_names_the_servers_when_the_reference_is_unknown() {
    let sb = Sandbox::new("json");
    let out = sb.run(&["read", "mcp:nope:X-1"]);
    assert!(!out.status.success());
    let stderr = text(&out.stderr);
    assert!(stderr.contains("fuente desconocida `nope`"), "{stderr}");
    assert!(stderr.contains("fake"), "{stderr}");
}

/// Un servidor que anda (`fake`) y otro que pide autenticación (`locked`), ya desactivado.
fn with_a_locked_server() -> Sandbox {
    let sb = Sandbox::with_servers(&[("fake", "json"), ("locked", "auth")]);
    let out = sb.search(&["--mcp", "locked"]);
    assert!(text(&out.stdout).contains("locked ✗ requiere autenticación"));
    sb
}

#[test]
fn sources_lists_the_disabled_server_with_its_reason() {
    let sb = with_a_locked_server();
    let out = sb.ok(&["sources"]);
    assert!(out.starts_with("LOCAL: .\n"), "{out}");
    // sin `--refresh` no se arranca el servidor: no se conocen sus herramientas
    assert!(out.contains("MCP: fake\n"), "{out}");
    assert!(
        out.contains("DISABLED: locked — requiere autenticación\n"),
        "{out}"
    );
    assert!(!out.contains("MCP: locked"), "{out}");
    assert!(!out.contains("WEB:"), "{out}");
    assert!(sb.status().contains("SOURCES: mcp 1 (1 disabled)\n"));

    let json: serde_json::Value = serde_json::from_str(&sb.ok(&["sources", "--format", "json"]))
        .expect("`sources --format json` no es JSON");
    assert_eq!(json["mcp"][0]["name"], "fake");
    assert_eq!(json["disabled"][0]["name"], "locked");
    assert_eq!(json["disabled"][0]["kind"], "mcp");
}

#[test]
fn refresh_reenables_the_sources_and_learns_the_mcp_tools() {
    let sb = with_a_locked_server();
    let out = sb.ok(&["sources", "--refresh"]);
    assert!(
        out.contains("MCP: fake (search_items / get_item)\n"),
        "{out}"
    );
    assert!(out.contains("locked (search_items / get_item)"), "{out}");
    assert!(!out.contains("DISABLED"), "{out}");
    // lo aprendido queda para las consultas siguientes, sin arrancar nada
    assert!(
        sb.ok(&["sources"])
            .contains("MCP: fake (search_items / get_item)\n")
    );
    assert!(!contains(&sb.sources_db(), SECRET));
}

#[test]
fn clear_empties_the_indexed_documents() {
    let sb = Sandbox::new("json");
    sb.ok(&["search", "billing", "--mcp", "fake"]);
    let before = sb.ok(&["sources"]);
    assert!(
        before.contains("INDEXED: ") && !before.contains("INDEXED: 0 "),
        "{before}"
    );
    assert!(
        sb.ok(&["sources", "--clear"])
            .contains("INDEXED: 0 documentos\n")
    );
    assert!(sb.ok(&["sources"]).contains("INDEXED: 0 documentos\n"));
}

#[cfg(feature = "web")]
#[test]
fn sources_and_status_show_the_web_sources() {
    let sb = Sandbox::with_servers(&[]);
    sb.write_config("");
    let out = sb.ok(&["sources"]);
    assert!(out.contains("WEB: wikipedia — "), "{out}");
    assert!(out.contains("\n     stackoverflow — "), "{out}");
    assert!(!out.contains("MCP:"), "{out}");
    assert!(sb.status().contains("SOURCES: web 9\n"));
}

#[test]
fn a_key_reference_in_env_reaches_the_server_but_never_the_output_or_sources_db() {
    let sb = Sandbox::new("json");
    sb.write_config(&format!(
        "web = []
[mcp.fake]
command = '{}'
args = ['json']
env = {{ FAKE_TOKEN = 'key:UNICORN_KEY_FAKE' }}
",
        common::fake_server().display()
    ));
    let out = sb
        .command()
        .env("UNICORN_KEY_FAKE", SECRET)
        .args(["search", "billing", "--fresh", "--mcp", "fake"])
        .output()
        .unwrap();
    assert!(
        text(&out.stdout).contains("token received"),
        "{}",
        text(&out.stdout)
    );
    assert!(!contains(&out.stdout, SECRET) && !contains(&out.stderr, SECRET));
    assert!(!contains(&sb.sources_db(), SECRET));

    // sin la key, el servidor queda desactivado y dice cuál falta
    let listing = sb.ok(&["sources"]);
    assert!(
        listing.contains("fake — falta la key UNICORN_KEY_FAKE"),
        "{listing}"
    );
}
