//! Fuentes MCP contra el servidor falso `fake-mcp` (crates/fake-mcp), por stdio. Ninguna
//! prueba usa la red ni lee configuraciones reales de clientes.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use unicorn_core::sources::{
    ClientEnv, KeyStore, MAX_TIMEOUTS, MemoryKeyStore, Registry, Source, SourceKind, SourcesConfig,
    Store, register_mcp,
};
use unicorn_core::{Candidate, Origin, Query, Ref, Retrieved};

/// Carpeta temporal propia de cada prueba (home de clientes, proyecto y `sources.db`).
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let n = RUNS.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("unicorn-mcp-it-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("proj")).unwrap();
        Self { root }
    }

    fn db(&self) -> PathBuf {
        self.root.join("sources.db")
    }

    fn store(&self) -> Arc<Store> {
        Arc::new(Store::open(&self.db()).unwrap())
    }

    fn env(&self) -> ClientEnv {
        ClientEnv {
            home: Some(self.root.join("home")),
            ..Default::default()
        }
    }

    /// Un registro con los servidores de `config` (y los de los clientes de la carpeta).
    fn registry(&self, config: &SourcesConfig) -> Registry {
        self.registry_with(config, &[], &MemoryKeyStore::empty())
    }

    /// Como [`Sandbox::registry`], con estas variables de entorno para expandir `${VAR}` y
    /// estas keys para las referencias `key:ID`.
    fn registry_with(
        &self,
        config: &SourcesConfig,
        variables: &[(&str, &str)],
        keys: &dyn KeyStore,
    ) -> Registry {
        let mut registry = Registry::new();
        let start = self.root.join("proj");
        let mut env = self.env();
        env.variables = variables
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        register_mcp(&mut registry, self.store(), config, &env, keys, &start).unwrap();
        registry
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// El binario `fake-mcp`, junto al ejecutable de la prueba (lo compila `cargo test --workspace`).
fn fake_server() -> PathBuf {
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

/// `sources.toml` con un servidor `fake` de esa variante, con `timeout_s` y con `env`.
fn fake_config(variant: &str, timeout_s: f64, env: &str) -> SourcesConfig {
    let toml = format!(
        "[limits]\ntimeout_s = {timeout_s}\n\
         [mcp.fake]\ncommand = '{}'\nargs = ['{variant}']\nenv = {{ {env} }}\n",
        fake_server().display()
    );
    SourcesConfig::parse(None, Some(&toml), None).unwrap()
}

fn query(text: &str) -> Query {
    let mut q = Query::new(text);
    q.paths = vec![];
    q.mcp = vec!["fake".into()];
    q
}

/// Fuente local vacía: el registro la pide aunque la consulta no la use.
struct NoLocal;

impl Source for NoLocal {
    fn name(&self) -> &str {
        "local"
    }
    fn kind(&self) -> SourceKind {
        SourceKind::Local
    }
    fn search(&self, _: &Query) -> anyhow::Result<Vec<Candidate>> {
        Ok(vec![])
    }
}

fn search(registry: &Registry, text: &str) -> anyhow::Result<Retrieved> {
    registry.retrieve(&query(text), Arc::new(NoLocal))
}

fn refs(found: &Retrieved) -> Vec<String> {
    let reference = |r: &unicorn_core::Ranked| r.candidate.origin.reference().to_string();
    found.ranked.iter().map(reference).collect()
}

/// Contenido de todos los archivos bajo `dir` (la base y sus archivos auxiliares).
fn bytes_under(dir: &Path) -> Vec<u8> {
    let mut all = vec![];
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        if entry.path().is_file() {
            all.extend(std::fs::read(entry.path()).unwrap());
        }
    }
    all
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

#[test]
fn json_server_gives_ranked_candidates() {
    let sb = Sandbox::new();
    let registry = sb.registry(&fake_config("json", 5.0, ""));
    let found = search(&registry, "billing").unwrap();

    let refs = refs(&found);
    assert_eq!(&refs[..2], ["mcp:fake:PROJ-1", "mcp:fake:PROJ-2"]);
    assert!(
        found
            .sources
            .iter()
            .any(|s| s.name == "fake" && s.error.is_none() && s.found == 3)
    );
}

#[test]
fn text_server_gives_one_candidate_per_block() {
    let sb = Sandbox::new();
    let registry = sb.registry(&fake_config("text", 5.0, ""));
    let found = search(&registry, "billing").unwrap();
    assert_eq!(
        refs(&found),
        ["mcp:fake:Billing guide", "mcp:fake:Invoice formats"]
    );
}

#[test]
fn auth_error_disables_the_server_for_the_next_call() {
    let sb = Sandbox::new();
    let config = fake_config("auth", 5.0, "");
    let found = search(&sb.registry(&config), "billing").unwrap();
    let status = found.sources.iter().find(|s| s.name == "fake").unwrap();
    assert_eq!(status.error.as_deref(), Some("requiere autenticación"));

    // El estado vive en sources.db: un registro nuevo ya no lo ofrece y dice por qué.
    let error = search(&sb.registry(&config), "billing").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("desactivada: requiere autenticación"),
        "{error}"
    );
}

#[test]
fn hanging_server_times_out_and_is_disabled_after_three() {
    let sb = Sandbox::new();
    let config = fake_config("hang", 0.4, "");
    for _ in 0..MAX_TIMEOUTS {
        let found = search(&sb.registry(&config), "billing").unwrap();
        let status = found.sources.iter().find(|s| s.name == "fake").unwrap();
        assert_eq!(status.error.as_deref(), Some("timeout"));
    }
    let error = search(&sb.registry(&config), "billing").unwrap_err();
    assert!(error.to_string().contains("3 timeouts seguidos"), "{error}");
}

#[test]
fn changing_the_definition_reenables_the_server() {
    let sb = Sandbox::new();
    for _ in 0..MAX_TIMEOUTS {
        search(&sb.registry(&fake_config("hang", 0.3, "")), "x").unwrap();
    }
    // Otra definición (otro argumento): el hash cambia y la salud parte de cero.
    let found = search(&sb.registry(&fake_config("json", 5.0, "")), "billing").unwrap();
    assert!(!found.ranked.is_empty());
}

#[test]
fn unknown_server_lists_the_available_ones() {
    let sb = Sandbox::new();
    let registry = sb.registry(&fake_config("json", 5.0, ""));
    let mut q = query("x");
    q.mcp = vec!["nope".into()];
    let error = registry.retrieve(&q, Arc::new(NoLocal)).unwrap_err();
    assert!(error.to_string().contains("disponibles: fake"), "{error}");
}

#[test]
fn env_values_reach_the_child_but_never_disk_or_output() {
    const SECRET: &str = "s3cr3t-token-value-42";
    let sb = Sandbox::new();
    let config = fake_config("json", 5.0, &format!("FAKE_TOKEN = '{SECRET}'"));
    let found = search(&sb.registry(&config), "billing").unwrap();

    // El servidor recibió el env (lo avisa sin repetir el valor)...
    let first = &found.ranked[0].candidate;
    assert!(first.content.contains("token received"));
    // ...pero el valor no está en lo que devuelve ni en sources.db.
    assert!(!format!("{found:?}").contains(SECRET));
    assert!(!contains(&bytes_under(&sb.root), SECRET));
}

#[test]
fn expanded_env_reaches_the_child_but_never_disk_or_the_hash() {
    const SECRET: &str = "s3cr3t-expanded-value-77";
    let sb = Sandbox::new();
    let config = fake_config("json", 5.0, "FAKE_TOKEN = '${FAKE_SECRET}'");
    let registry = sb.registry_with(
        &config,
        &[("FAKE_SECRET", SECRET)],
        &MemoryKeyStore::empty(),
    );
    let found = search(&registry, "billing").unwrap();

    assert!(found.ranked[0].candidate.content.contains("token received"));
    assert!(found.warnings.is_empty(), "{:?}", found.warnings);
    assert!(!format!("{found:?}").contains(SECRET));
    assert!(!contains(&bytes_under(&sb.root), SECRET));
}

#[test]
fn an_undefined_variable_warns_without_breaking_the_search() {
    let sb = Sandbox::new();
    let config = fake_config("json", 5.0, "FAKE_TOKEN = '${FAKE_SECRET}'");
    let found = search(&sb.registry(&config), "billing").unwrap();

    assert!(!found.ranked.is_empty());
    assert_eq!(found.warnings, ["variable FAKE_SECRET sin definir"]);
}

#[test]
fn an_interactive_input_disables_the_server() {
    let sb = Sandbox::new();
    let config = fake_config("json", 5.0, "FAKE_TOKEN = '${input:tok}'");
    let registry = sb.registry(&config);

    let disabled: Vec<_> = registry.disabled(SourceKind::Mcp).collect();
    assert_eq!(disabled.len(), 1);
    assert_eq!(disabled[0].0, "fake");
    assert!(disabled[0].1.contains("requiere input interactivo"));
}

#[test]
fn a_server_with_only_write_tools_has_no_search() {
    let sb = Sandbox::new();
    let found = search(&sb.registry(&fake_config("write", 5.0, "")), "billing");
    let error = found.unwrap().sources[0].error.clone().unwrap_or_default();
    assert!(error.contains("herramienta de búsqueda"), "{error}");
}

#[test]
fn health_hash_ignores_env_values_but_not_their_names() {
    let sb = Sandbox::new();
    let named = |env: &str| {
        let config = fake_config("json", 5.0, env);
        let server = config.mcp.as_ref().unwrap()["fake"].server().unwrap();
        let source =
            unicorn_core::sources::McpSource::new("fake", server, sb.store(), &config.limits);
        source.hash().to_owned()
    };
    assert_eq!(named("A = 'uno'"), named("A = 'dos'"));
    assert_ne!(named("A = 'uno'"), named("B = 'uno'"));
}

#[test]
fn read_returns_the_document_of_a_reference() {
    let sb = Sandbox::new();
    let config = fake_config("json", 5.0, "");
    let server = config.mcp.as_ref().unwrap()["fake"].server().unwrap();
    let source = unicorn_core::sources::McpSource::new("fake", server, sb.store(), &config.limits);
    let found = source.search(&Query::new("billing")).unwrap();
    let reference: Ref = found[0].origin.reference();

    let document = source.read(&reference).unwrap();
    assert_eq!(document.reference, reference);
    assert_eq!(document.content, "Full body of PROJ-1");
    // una referencia de otro servidor no es de esta fuente
    let other = Origin::Mcp {
        server: "otro".into(),
        id: "X-1".into(),
        url: None,
    };
    assert!(source.read(&other.reference()).is_err());
}

/// Sandbox con los clientes de Claude (`fake` roto, un remoto y `unicorn`) y de Cursor (`found`).
fn client_sandbox() -> Sandbox {
    let sb = Sandbox::new();
    let claude = r#"{"mcpServers": {
        "fake": {"command": "no-existe"},
        "remote": {"type": "http", "url": "https://x.test/mcp"},
        "unicorn": {"command": "unicorn", "args": ["mcp"]}
    }}"#;
    std::fs::write(sb.root.join("home/.claude.json"), claude).unwrap();
    let cursor = format!(
        r#"{{"mcpServers": {{"found": {{"command": {:?}, "args": ["text"]}}}}}}"#,
        fake_server().display().to_string()
    );
    std::fs::create_dir_all(sb.root.join("home/.cursor")).unwrap();
    std::fs::write(sb.root.join("home/.cursor/mcp.json"), cursor).unwrap();
    sb
}

/// Pide `name` como fuente MCP a un registro armado con ese `sources.toml`.
fn ask_mcp(sb: &Sandbox, toml: &str, name: &str) -> anyhow::Result<Retrieved> {
    let registry = sb.registry(&SourcesConfig::parse(None, Some(toml), None).unwrap());
    let mut q = query("billing");
    q.mcp = vec![name.into()];
    registry.retrieve(&q, Arc::new(NoLocal))
}

fn assert_unknown(result: anyhow::Result<Retrieved>) {
    let text = result.expect_err("debía fallar").to_string();
    assert!(text.contains("desconocida"), "{text}");
}

#[test]
fn client_configs_are_discovered_and_sources_toml_wins() {
    let sb = client_sandbox();
    // `fake` está en sources.toml con su definición: gana sobre el de Claude (que no arranca).
    let toml = format!(
        "[mcp.fake]\ncommand = '{}'\nargs = ['json']\n[mcp.found]\n[mcp.remote]\n",
        fake_server().display()
    );
    assert!(ask_mcp(&sb, &toml, "fake").is_ok());
    assert_eq!(ask_mcp(&sb, &toml, "found").unwrap().ranked.len(), 2);
    let remote = ask_mcp(&sb, &toml, "remote").err().unwrap().to_string();
    assert!(remote.contains("remoto: solo stdio"), "{remote}");
}

#[test]
fn without_mcp_key_every_client_server_is_offered() {
    let sb = client_sandbox();
    let toml = "web = []\n";
    assert_eq!(ask_mcp(&sb, toml, "found").unwrap().ranked.len(), 2);
    let remote = ask_mcp(&sb, toml, "remote").err().unwrap().to_string();
    assert!(remote.contains("remoto: solo stdio"), "{remote}");
    assert_unknown(ask_mcp(&sb, toml, "unicorn"));
}

#[test]
fn empty_mcp_table_offers_no_server() {
    let sb = client_sandbox();
    for name in ["found", "remote", "fake"] {
        assert_unknown(ask_mcp(&sb, "[mcp]\n", name));
    }
}

#[test]
fn mcp_list_offers_only_the_listed_servers() {
    let sb = client_sandbox();
    let toml = "[mcp.found]\n";
    assert_eq!(ask_mcp(&sb, toml, "found").unwrap().ranked.len(), 2);
    assert_unknown(ask_mcp(&sb, toml, "remote"));
    assert_unknown(ask_mcp(&sb, toml, "fake"));
}

#[test]
fn sources_toml_entry_without_command_uses_the_client_definition() {
    let sb = Sandbox::new();
    let claude = format!(
        r#"{{"mcpServers": {{"found": {{"command": {:?}, "args": ["text"], "env": {{"TOKEN": "s3cret"}}}}}}}}"#,
        fake_server().display().to_string()
    );
    std::fs::write(sb.root.join("home/.claude.json"), claude).unwrap();

    let toml = "[mcp.found]\n[mcp.gone]\n";
    let registry = sb.registry(&SourcesConfig::parse(None, Some(toml), None).unwrap());
    let mut q = query("billing");
    q.mcp = vec!["found".into()];
    assert_eq!(
        registry
            .retrieve(&q, Arc::new(NoLocal))
            .unwrap()
            .ranked
            .len(),
        2
    );

    // Una referencia a un servidor que ningún cliente define no se ofrece.
    q.mcp = vec!["gone".into()];
    let error = registry.retrieve(&q, Arc::new(NoLocal)).unwrap_err();
    assert!(error.to_string().contains("desconocida"), "{error}");
}

#[test]
fn a_key_reference_in_env_reaches_the_child_but_never_disk() {
    const SECRET: &str = "s3cr3t-stored-key-31";
    let sb = Sandbox::new();
    let config = fake_config("json", 5.0, "FAKE_TOKEN = 'key:UNICORN_KEY_FAKE'");
    let keys = MemoryKeyStore::default().with("UNICORN_KEY_FAKE", SECRET);
    let registry = sb.registry_with(&config, &[], &keys);
    let found = search(&registry, "billing").unwrap();

    assert!(found.ranked[0].candidate.content.contains("token received"));
    assert!(!format!("{found:?}").contains(SECRET));
    assert!(!contains(&bytes_under(&sb.root), SECRET));
}

#[test]
fn a_client_server_takes_its_token_from_a_key_reference() {
    const SECRET: &str = "s3cr3t-client-key-47";
    let sb = Sandbox::new();
    let claude = format!(
        r#"{{"mcpServers": {{"found": {{"command": {:?}, "args": ["json"]}}}}}}"#,
        fake_server().display().to_string()
    );
    std::fs::write(sb.root.join("home/.claude.json"), claude).unwrap();
    let toml = "[mcp.found.env]\nFAKE_TOKEN = 'key:UNICORN_KEY_FAKE'\n";
    let config = SourcesConfig::parse(None, Some(toml), None).unwrap();
    let keys = MemoryKeyStore::default().with("UNICORN_KEY_FAKE", SECRET);
    let registry = sb.registry_with(&config, &[], &keys);

    let mut q = query("billing");
    q.mcp = vec!["found".into()];
    let found = registry.retrieve(&q, Arc::new(NoLocal)).unwrap();
    assert!(found.ranked[0].candidate.content.contains("token received"));
    assert!(!format!("{found:?}").contains(SECRET));
    assert!(!contains(&bytes_under(&sb.root), SECRET));
}

#[test]
fn a_missing_key_reference_disables_the_server() {
    let sb = Sandbox::new();
    let config = fake_config("json", 5.0, "FAKE_TOKEN = 'key:UNICORN_KEY_FAKE'");
    let registry = sb.registry(&config);

    let disabled: Vec<_> = registry.disabled(SourceKind::Mcp).collect();
    assert_eq!(disabled, [("fake", "falta la key UNICORN_KEY_FAKE")]);
    assert_eq!(registry.sources(SourceKind::Mcp).count(), 0);
}
