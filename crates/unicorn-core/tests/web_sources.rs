//! Fuentes web preseteadas contra un servidor local (127.0.0.1) con fixtures recortados.
//! Ninguna prueba sale a la red.
#![cfg(feature = "web")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

use unicorn_core::config::{Config, WebConfig};
use unicorn_core::sources::{
    Client, MemoryKeyStore, Registry, Source, SourceKind, Store, WebSource, register_web,
    web_presets,
};
use unicorn_core::{Candidate, Origin, Query};

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/web")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Servidor local: cada ruta (por prefijo del camino) entrega un fixture; el resto, 404
/// (incluido `robots.txt`). `requests` guarda los caminos pedidos, con su consulta, y `heads`
/// la cabecera completa de cada petición (en minúsculas).
struct Server {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
    heads: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start(routes: &[(&str, &str)]) -> Self {
        Self::serve(routes, None)
    }

    /// Servidor que responde `status` a todo (una key rechazada, por ejemplo).
    fn rejecting(status: u16) -> Self {
        Self::serve(&[], Some(status))
    }

    fn serve(routes: &[(&str, &str)], reject: Option<u16>) -> Self {
        let routes: Vec<(String, Vec<u8>)> = routes
            .iter()
            .map(|(prefix, file)| ((*prefix).to_owned(), fixture(file)))
            .collect();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(vec![]));
        let heads = Arc::new(Mutex::new(vec![]));
        let (seen, seen_heads) = (Arc::clone(&requests), Arc::clone(&heads));
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]);
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                seen.lock().unwrap().push(path.clone());
                seen_heads.lock().unwrap().push(head.to_lowercase());
                let body = routes
                    .iter()
                    .find(|(prefix, _)| path.starts_with(prefix.as_str()))
                    .map(|(_, body)| body.as_slice());
                let rejected = reject.map(|code| format!("{code} Rejected"));
                let (status, body) = match (&rejected, body) {
                    (Some(status), _) => (status.as_str(), &b"denied"[..]),
                    (None, Some(body)) => ("200 OK", body),
                    (None, None) => ("404 Not Found", &b"not found"[..]),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        Self {
            base,
            requests,
            heads,
        }
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }

    fn heads(&self) -> Vec<String> {
        self.heads.lock().unwrap().clone()
    }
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

/// Almacén de keys sin ninguna key.
const NO_KEYS: MemoryKeyStore = MemoryKeyStore::empty();

fn store() -> Arc<Store> {
    Arc::new(Store::open(Path::new(":memory:")).unwrap())
}

/// Id con el que las pruebas guardan la key de Brave: así no choca con `UNICORN_KEY_BRAVE`
/// del entorno de quien corre las pruebas.
const BRAVE_ID: &str = "UNICORN_KEY_TEST_BRAVE";

fn config() -> WebConfig {
    parse(
        &format!("[web.keys]\nbrave = \"{BRAVE_ID}\""),
        Some("es-AR"),
    )
}

fn parse(toml: &str, locale: Option<&str>) -> WebConfig {
    Config::parse(Some(toml), None, locale.map(str::to_owned))
        .unwrap()
        .web
}

fn source(name: &str, server: &Server) -> WebSource {
    let store = store();
    let client = Client::with_loopback(Arc::clone(&store), true);
    WebSource::preset(name, &client, store, &config())
        .unwrap()
        .with_base(&server.base)
}

/// Candidatos como `(título, url, descripción)`.
fn search(source: &WebSource, text: &str) -> anyhow::Result<Vec<(String, String, String)>> {
    Ok(source
        .search(&Query::new(text))?
        .into_iter()
        .map(|c| {
            let Origin::Web { source, url } = c.origin else {
                panic!("origen no web");
            };
            assert!(!source.is_empty());
            (c.symbol.unwrap(), url, c.content)
        })
        .collect())
}

/// Fuente, rutas del servidor y candidatos esperados.
#[allow(clippy::type_complexity)]
fn cases() -> Vec<(
    &'static str,
    Vec<(&'static str, &'static str)>,
    Vec<[&'static str; 3]>,
)> {
    vec![
        (
            "wikipedia",
            vec![("/w/api.php", "wikipedia.json")],
            vec![
                [
                    "Rust (programming language)",
                    "/wiki/Rust_%28programming_language%29",
                    "Rust is a general-purpose programming language emphasizing performance & type safety",
                ],
                [
                    "Ownership (computer science)",
                    "/wiki/Ownership_%28computer_science%29",
                    "Ownership is a concept in Rust and C++",
                ],
            ],
        ),
        (
            "stackoverflow",
            vec![("/2.3/search/advanced", "stackoverflow.json")],
            vec![
                [
                    "Cannot borrow `x` as mutable & immutable",
                    "https://stackoverflow.com/questions/100/cannot-borrow-as-mutable",
                    "rust, borrow-checker · 3 answers",
                ],
                [
                    "Lifetime error in struct",
                    "https://stackoverflow.com/questions/101/lifetime-error",
                    "rust · 0 answers",
                ],
            ],
        ),
        (
            "github",
            vec![
                ("/search/repositories", "github_repositories.json"),
                ("/search/issues", "github_issues.json"),
            ],
            vec![
                [
                    "tokio-rs/tokio",
                    "https://github.com/tokio-rs/tokio",
                    "A runtime for writing reliable asynchronous applications with Rust.",
                ],
                [
                    "example/no-description",
                    "https://github.com/example/no-description",
                    "",
                ],
                [
                    "Runtime panics on shutdown",
                    "https://github.com/tokio-rs/tokio/issues/77",
                    "tokio-rs/tokio · Steps to reproduce: 1. spawn a task 2. drop the **runtime**",
                ],
            ],
        ),
        (
            "hackernews",
            vec![("/api/v1/search", "hackernews.json")],
            vec![
                [
                    "Why Rust is fast",
                    "https://example.com/rust-fast",
                    "250 points · 87 comments",
                ],
                [
                    "Ask HN: learning Rust in 2025?",
                    "https://news.ycombinator.com/item?id=222",
                    "I want to learn Rust; where do I start?",
                ],
            ],
        ),
        (
            "arxiv",
            vec![("/api/query", "arxiv.xml")],
            vec![
                [
                    "Attention Is All You Need",
                    "http://arxiv.org/abs/1706.03762v7",
                    "The dominant sequence transduction models are based on complex recurrent or convolutional neural networks & an attention mechanism.",
                ],
                [
                    "Neural Machine Translation by Jointly Learning to Align and Translate",
                    "http://arxiv.org/abs/1409.0473v7",
                    "Neural machine translation is a recently proposed approach.",
                ],
            ],
        ),
        (
            "crates",
            vec![("/api/v1/crates", "crates.json")],
            vec![
                [
                    "serde 1.0.219",
                    "/crates/serde",
                    "A generic serialization/deserialization framework",
                ],
                ["serde_json 1.0.140", "/crates/serde_json", ""],
            ],
        ),
        (
            "npm",
            vec![("/-/v1/search", "npm.json")],
            vec![
                [
                    "express",
                    "https://www.npmjs.com/package/express",
                    "Fast, unopinionated, minimalist web framework",
                ],
                [
                    "@scope/pkg",
                    "https://www.npmjs.com/package/%40scope%2Fpkg",
                    "Scoped package",
                ],
            ],
        ),
        (
            "pypi",
            vec![("/pypi/requests/json", "pypi.json")],
            vec![["requests", "/project/requests/", "Python HTTP for Humans."]],
        ),
        (
            "brave",
            vec![("/res/v1/web/search", "brave.json")],
            vec![
                [
                    "Asynchronous Programming in Rust",
                    "https://rust-lang.github.io/async-book/",
                    "Learn async & await in Rust.",
                ],
                [
                    "Tokio tutorial",
                    "https://tokio.rs/tokio/tutorial",
                    "Get started with the Tokio runtime.",
                ],
            ],
        ),
        (
            "ddg",
            vec![("/html/", "ddg.html")],
            vec![
                [
                    "Asynchronous Programming in Rust",
                    "https://rust-lang.github.io/async-book/",
                    "Welcome to Asynchronous Programming in Rust & its ecosystem.",
                ],
                [
                    "Tokio tutorial",
                    "https://tokio.rs/tokio/tutorial",
                    "Learn Tokio.",
                ],
            ],
        ),
    ]
}

#[test]
fn each_source_returns_title_url_and_plain_description_from_its_fixture() {
    let queries = [("pypi", "requests")];
    for (name, routes, expected) in cases() {
        let server = Server::start(&routes);
        let text = queries
            .iter()
            .find(|(n, _)| *n == name)
            .map_or("rust async", |(_, q)| q);
        let found = search(&source(name, &server), text).unwrap_or_else(|e| panic!("{name}: {e}"));
        // las URL relativas del fixture cuelgan de la base local inyectada
        let want: Vec<_> = expected
            .iter()
            .map(|[title, url, description]| {
                let url = if url.starts_with('/') {
                    format!("{}{url}", server.base)
                } else {
                    (*url).to_owned()
                };
                (title.to_string(), url, description.to_string())
            })
            .collect();
        assert_eq!(found, want, "{name}");
    }
}

#[test]
fn requests_carry_the_query_the_limit_and_nothing_else() {
    let server = Server::start(&[("/api/v1/search", "hackernews.json")]);
    search(&source("hackernews", &server), "rust & más").unwrap();
    let requests = server.requests();
    assert_eq!(requests[0], "/robots.txt");
    assert_eq!(
        requests[1],
        "/api/v1/search?query=rust%20%26%20m%C3%A1s&tags=story&hitsPerPage=10"
    );
}

#[test]
fn the_limit_caps_the_candidates() {
    let server = Server::start(&[("/api/v1/crates", "crates.json")]);
    let store = store();
    let client = Client::with_loopback(Arc::clone(&store), true);
    let config = parse("[web]\ncandidates = 1\n", None);
    let source = WebSource::preset("crates", &client, store, &config)
        .unwrap()
        .with_base(&server.base);
    assert_eq!(search(&source, "serde").unwrap().len(), 1);
}

#[test]
fn ddg_with_unrecognizable_html_reports_unknown_format() {
    let server = Server::start(&[("/html/", "ddg_unknown.html")]);
    let err = search(&source("ddg", &server), "rust").unwrap_err();
    assert_eq!(err.to_string(), "formato desconocido");
}

#[test]
fn json_that_is_not_the_expected_shape_reports_unknown_format() {
    let server = Server::start(&[("/api/v1/search", "pypi.json")]);
    let err = search(&source("hackernews", &server), "rust").unwrap_err();
    assert_eq!(err.to_string(), "formato desconocido");
}

#[test]
fn pypi_answers_only_for_an_exact_name() {
    let server = Server::start(&[("/pypi/requests/json", "pypi.json")]);
    let pypi = source("pypi", &server);
    // nombre inexistente (404): sin resultados, no un error
    assert!(search(&pypi, "no-such-package").unwrap().is_empty());
    // varias palabras no son un nombre: ni siquiera se pregunta
    let before = server.requests().len();
    assert!(search(&pypi, "http client").unwrap().is_empty());
    assert_eq!(server.requests().len(), before);
}

#[test]
fn a_second_identical_search_does_not_reach_the_server() {
    let server = Server::start(&[("/api/v1/crates", "crates.json")]);
    let crates = source("crates", &server);
    search(&crates, "serde").unwrap();
    let after_first = server.requests().len();
    search(&crates, "serde").unwrap();
    assert_eq!(server.requests().len(), after_first);
}

#[test]
fn every_preset_declares_what_it_is_for() {
    let names: Vec<_> = web_presets().map(|(name, _)| name).collect();
    assert_eq!(
        names,
        [
            "wikipedia",
            "stackoverflow",
            "github",
            "hackernews",
            "arxiv",
            "crates",
            "npm",
            "pypi",
            "ddg",
            "brave"
        ]
    );
    assert!(web_presets().all(|(_, purpose)| purpose.len() > 20 && purpose.is_ascii()));
}

#[test]
fn registration_follows_the_config_and_the_health() {
    // sin `web` en la config, todas las preseteadas
    let mut all = Registry::new();
    register_web(&mut all, store(), &config(), &NO_KEYS).unwrap();
    assert_eq!(names(&all).len(), 9);

    // con `web`, solo lo configurado, sin las desactivadas por la salud
    let config = parse("[web]\nsources = [\"wikipedia\", \"arxiv\"]", None);
    let store = store();
    let mut some = Registry::new();
    register_web(&mut some, Arc::clone(&store), &config, &NO_KEYS).unwrap();
    assert_eq!(names(&some), ["wikipedia", "arxiv"]);

    let client = Client::with_loopback(Arc::clone(&store), true);
    let arxiv = WebSource::preset("arxiv", &client, Arc::clone(&store), &config).unwrap();
    store.disable("arxiv", &arxiv.hash(), "prueba").unwrap();
    let mut healthy = Registry::new();
    register_web(&mut healthy, store, &config, &NO_KEYS).unwrap();
    assert_eq!(names(&healthy), ["wikipedia"]);

    // pedir una desactivada dice por qué; no figura entre las disponibles
    let mut q = Query::new("x");
    (q.paths, q.web) = (vec![], vec!["arxiv".to_owned()]);
    let err = healthy.retrieve(&q, Arc::new(NoLocal)).unwrap_err();
    assert_eq!(
        err.to_string(),
        "fuente `arxiv` desactivada por un rato: prueba"
    );

    // una fuente desconocida en la config es un error que lista las disponibles
    let bad = parse("[web]\nsources = [\"nope\"]", None);
    let err = register_web(&mut Registry::new(), self::store(), &bad, &NO_KEYS).unwrap_err();
    assert!(err.to_string().contains("`nope`") && err.to_string().contains("wikipedia"));
}

#[test]
fn a_connection_failure_counts_as_a_timeout_and_a_success_clears_it() {
    // puerto sin escucha: falla la conexión
    let dead = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", dead.local_addr().unwrap());
    drop(dead);
    let store = store();
    let client = Client::with_loopback(Arc::clone(&store), true);
    let cfg = config();
    let crates = WebSource::preset("crates", &client, Arc::clone(&store), &cfg)
        .unwrap()
        .with_base(&base);
    assert!(search(&crates, "serde").is_err());
    assert_eq!(store.health("crates", &crates.hash()).unwrap().timeouts, 1);

    // un éxito corta la racha
    let server = Server::start(&[("/api/v1/crates", "crates.json")]);
    let crates = crates.with_base(&server.base);
    store.record_timeout("crates", &crates.hash()).unwrap();
    store.record_timeout("crates", &crates.hash()).unwrap();
    assert!(search(&crates, "serde").is_ok());
    assert_eq!(store.health("crates", &crates.hash()).unwrap().timeouts, 0);
}

fn names(registry: &Registry) -> Vec<String> {
    registry
        .sources(SourceKind::Web)
        .map(|source| source.name().to_owned())
        .collect()
}

/// Fuente brave con su key, contra el servidor local.
fn brave(server: &Server, store: Arc<Store>, key: &str) -> WebSource {
    let client = Client::with_loopback(Arc::clone(&store), true);
    WebSource::preset("brave", &client, store, &config())
        .unwrap()
        .with_base(&server.base)
        .with_key(key)
}

#[test]
fn brave_only_registers_when_its_key_resolves() {
    let keys = MemoryKeyStore::default().with(BRAVE_ID, "test-key");
    let mut with = Registry::new();
    register_web(&mut with, store(), &config(), &keys).unwrap();
    assert_eq!(names(&with).last().map(String::as_str), Some("brave"));

    // sin key ni aparece ni se menciona, ni siquiera al pedirla
    let mut without = Registry::new();
    register_web(&mut without, store(), &config(), &NO_KEYS).unwrap();
    assert!(!names(&without).contains(&"brave".to_owned()));
    let mut q = Query::new("x");
    (q.paths, q.web) = (vec![], vec!["brave".to_owned()]);
    let err = without.retrieve(&q, Arc::new(NoLocal)).unwrap_err();
    assert!(err.to_string().starts_with("fuente desconocida `brave`"));
    assert!(!err.to_string().contains("disponibles: brave"));
    assert!(!err.to_string().contains(", brave"));

    // `[web.keys]` elige el id; sin él vale el id por defecto
    let by_default = WebConfig::default();
    let keys = MemoryKeyStore::default().with("UNICORN_KEY_BRAVE", "k");
    let mut default_id = Registry::new();
    register_web(&mut default_id, store(), &by_default, &keys).unwrap();
    assert!(names(&default_id).contains(&"brave".to_owned()));
}

#[test]
fn brave_reads_web_results_and_sends_the_key_only_in_the_header() {
    const KEY: &str = "test-key-12345";
    let server = Server::start(&[("/res/v1/web/search", "brave.json")]);
    let found = search(&brave(&server, store(), KEY), "rust async").unwrap();
    assert_eq!(found.len(), 2);

    let (requests, heads) = (server.requests(), server.heads());
    assert_eq!(requests[0], "/robots.txt");
    assert_eq!(requests[1], "/res/v1/web/search?q=rust%20async&count=10");
    assert!(heads[1].contains(&format!("x-subscription-token: {KEY}")));
    // ni en la URL ni en la petición de `robots.txt`
    assert!(requests.iter().all(|r| !r.contains(KEY)));
    assert!(!heads[0].contains(KEY));
}

#[test]
fn a_rejected_key_disables_brave_with_a_clear_reason() {
    for status in [401, 403] {
        let server = Server::rejecting(status);
        let store = store();
        let source = brave(&server, Arc::clone(&store), "bad-key");
        assert!(search(&source, "rust").is_err());
        let health = store.health("brave", &source.hash()).unwrap();
        assert!(health.disabled, "{status}");
        assert_eq!(health.reason, "key inválida");
    }
}

#[test]
fn the_key_never_reaches_the_database_nor_the_results() {
    const KEY: &str = "s3cr3t-brave-key-98765";
    let dir = std::env::temp_dir().join(format!("unicorn-brave-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let server = Server::start(&[("/res/v1/web/search", "brave.json")]);
    let store = Arc::new(Store::open(&dir.join("sources.db")).unwrap());
    let source = brave(&server, Arc::clone(&store), KEY);

    let found = search(&source, "rust async").unwrap();
    assert!(!format!("{found:?}").contains(KEY));
    // una segunda búsqueda sale de la caché y también la deja limpia
    search(&source, "rust async").unwrap();
    // y el rechazo de la key tampoco la guarda
    let rejecting = Server::rejecting(401);
    let _ = search(&brave(&rejecting, Arc::clone(&store), KEY), "otra");

    let mut on_disk = vec![];
    for entry in std::fs::read_dir(&dir).unwrap().flatten() {
        on_disk.extend(std::fs::read(entry.path()).unwrap());
    }
    assert!(on_disk.len() > 1000, "la base de datos tendría que existir");
    assert!(!on_disk.windows(KEY.len()).any(|w| w == KEY.as_bytes()));
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}
