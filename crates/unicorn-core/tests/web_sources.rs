//! Fuentes web preseteadas contra un servidor local (127.0.0.1) con fixtures recortados.
//! Ninguna prueba sale a la red.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use unicorn_core::config::{Config, Output, WebConfig};
use unicorn_core::sources::answers::{AnswerClient, PROVIDERS, configured, first_answer};
use unicorn_core::sources::apis::Apis;
use unicorn_core::sources::{
    Client, MemoryKeyStore, PAID_CHAIN, PaidChain, Registry, Source, SourceKind, Store, WebSource,
    register_web, web_presets,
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
        Self::serve(routes, None, None)
    }

    /// Servidor que responde `status` a todo (una key rechazada, por ejemplo).
    fn rejecting(status: u16) -> Self {
        Self::serve(&[], Some(status), None)
    }

    fn held(
        routes: &[(&str, &str)],
        reject: Option<u16>,
    ) -> (Self, mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (started, observed) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        (
            Self::serve(routes, reject, Some((started, resume))),
            observed,
            release,
        )
    }

    fn serve(
        routes: &[(&str, &str)],
        reject: Option<u16>,
        mut gate: Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>,
    ) -> Self {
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
                let mut n = stream.read(&mut buf).unwrap_or(0);
                // un POST: se lee el cuerpo entero antes de responder
                let length = String::from_utf8_lossy(&buf[..n])
                    .to_lowercase()
                    .lines()
                    .find_map(|l| {
                        l.strip_prefix("content-length:")?
                            .trim()
                            .parse::<usize>()
                            .ok()
                    });
                if let Some(length) = length {
                    let header_end = buf[..n]
                        .windows(4)
                        .position(|w| w == b"\r\n\r\n")
                        .map_or(n, |p| p + 4);
                    while n < header_end + length && n < buf.len() {
                        match stream.read(&mut buf[n..]) {
                            Ok(0) | Err(_) => break,
                            Ok(more) => n += more,
                        }
                    }
                }
                let head = String::from_utf8_lossy(&buf[..n]);
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                seen.lock().unwrap().push(path.clone());
                seen_heads.lock().unwrap().push(head.to_lowercase());
                if let Some((started, resume)) = gate.take() {
                    let _ = started.send(());
                    let _ = resume.recv_timeout(Duration::from_secs(3));
                }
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

/// Id de la key de Brave (el mismo que usa el Manager).
const BRAVE_ID: &str = "UNICORN_KEY_BRAVE";

fn config() -> WebConfig {
    parse("", Some("es-AR"))
}

/// Registra las fuentes web con estas keys y este `apis.toml`.
fn register(registry: &mut Registry, store: Arc<Store>, keys: &MemoryKeyStore, apis: &Apis) {
    let client = Client::new(Arc::clone(&store));
    register_web(registry, &client, store, &config(), keys, apis).unwrap();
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
            vec![("/2.3/similar", "stackoverflow.json")],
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
    for (name, routes, expected) in cases() {
        let server = Server::start(&routes);
        let found =
            search(&source(name, &server), "rust async").unwrap_or_else(|e| panic!("{name}: {e}"));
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
    // API oficial: sin `robots.txt`
    assert_eq!(
        server.requests(),
        ["/api/v1/search?query=rust%20%26%20m%C3%A1s&tags=story&hitsPerPage=10"]
    );
    // DuckDuckGo es HTML: respeta `robots.txt`
    let ddg = Server::start(&[("/html/", "ddg.html")]);
    search(&source("ddg", &ddg), "rust").unwrap();
    assert_eq!(ddg.requests()[0], "/robots.txt");
}

#[test]
fn wikipedia_also_searches_in_english_and_keeps_each_language_links() {
    let server = Server::start(&[
        ("/es/w/api.php", "wikipedia.json"),
        ("/en/w/api.php", "wikipedia_en.json"),
    ]);
    let wiki = source("wikipedia", &server).with_base(format!("{}/{{lang}}", server.base));
    let found = search(&wiki, "rust").unwrap();
    let asked: Vec<String> = server
        .requests()
        .iter()
        .map(|r| r[..4].to_owned())
        .collect();
    assert_eq!(asked, ["/es/", "/en/"]);
    // primero el idioma del sistema; los de inglés cuelgan de su propia base
    assert!(
        found[0].1.starts_with(&format!("{}/es/wiki/", server.base)),
        "{found:?}"
    );
    let english = found.iter().find(|f| f.0 == "Borrow checker").unwrap();
    assert!(
        english.1.starts_with(&format!("{}/en/wiki/", server.base)),
        "{english:?}"
    );
}

#[test]
fn a_failed_request_does_not_drop_what_the_other_brought() {
    // la Wikipedia en inglés no responde (404 sin `missing_ok`): quedan los resultados locales
    let server = Server::start(&[("/es/w/api.php", "wikipedia.json")]);
    let wiki = source("wikipedia", &server).with_base(format!("{}/{{lang}}", server.base));
    assert_eq!(search(&wiki, "rust").unwrap().len(), 2);
    // si fallan todas, la fuente falla
    let none = Server::start(&[]);
    let wiki = source("wikipedia", &none).with_base(format!("{}/{{lang}}", none.base));
    assert!(search(&wiki, "rust").is_err());
}

#[test]
fn the_limit_caps_the_candidates() {
    let server = Server::start(&[("/2.3/similar", "stackoverflow.json")]);
    let store = store();
    let client = Client::with_loopback(Arc::clone(&store), true);
    let config = parse("[web]\ncandidates = 1\n", None);
    let source = WebSource::preset("stackoverflow", &client, store, &config)
        .unwrap()
        .with_base(&server.base);
    assert_eq!(search(&source, "borrow").unwrap().len(), 1);
}

#[test]
fn ddg_with_unrecognizable_html_reports_unknown_format() {
    let server = Server::start(&[("/html/", "ddg_unknown.html")]);
    let store = store();
    let ddg = ddg_with(&server, Arc::clone(&store));
    let err = search(&ddg, "rust").unwrap_err();
    assert_eq!(err.to_string(), "unknown format");
    // un cambio de diseño no es de la salud de la fuente
    assert!(!store.health("ddg", &ddg.hash()).unwrap().disabled);
}

#[test]
fn a_ddg_bot_check_is_reported_and_turns_ddg_off_for_a_while() {
    let server = Server::start(&[("/html/", "ddg_challenge.html")]);
    let store = store();
    let ddg = ddg_with(&server, Arc::clone(&store));
    let err = search(&ddg, "rust").unwrap_err();
    assert_eq!(err.to_string(), "blocked (bot check)");
    let health = store.health("ddg", &ddg.hash()).unwrap();
    assert!(health.disabled);
    assert_eq!(health.reason, "asked for a bot check");
}

fn ddg_with(server: &Server, store: Arc<Store>) -> WebSource {
    let client = Client::with_loopback(Arc::clone(&store), true);
    WebSource::preset("ddg", &client, store, &config())
        .unwrap()
        .with_base(&server.base)
}

#[test]
fn json_that_is_not_the_expected_shape_reports_unknown_format() {
    let server = Server::start(&[("/api/v1/search", "wikipedia.json")]);
    let err = search(&source("hackernews", &server), "rust").unwrap_err();
    assert_eq!(err.to_string(), "unknown format");
}

#[test]
fn a_second_identical_search_does_not_reach_the_server() {
    let server = Server::start(&[("/2.3/similar", "stackoverflow.json")]);
    let so = source("stackoverflow", &server);
    search(&so, "borrow").unwrap();
    let after_first = server.requests().len();
    search(&so, "borrow").unwrap();
    assert_eq!(server.requests().len(), after_first);
}

#[test]
fn the_presets_are_the_free_engines_and_brave() {
    let names: Vec<_> = web_presets().collect();
    assert_eq!(
        names,
        [
            "wikipedia",
            "stackoverflow",
            "hackernews",
            "ddg",
            "brave",
            "tavily",
            "exa",
            "perplexity-search"
        ]
    );
}

#[test]
fn registration_follows_the_health() {
    // sin key, las gratuitas
    let store = store();
    let mut all = Registry::new();
    register(&mut all, Arc::clone(&store), &NO_KEYS, &Apis::default());
    assert_eq!(
        names(&all),
        ["wikipedia", "stackoverflow", "hackernews", "ddg"]
    );

    // sin las desactivadas por la salud
    let cfg = config();
    let client = Client::with_loopback(Arc::clone(&store), true);
    let hn = WebSource::preset("hackernews", &client, Arc::clone(&store), &cfg).unwrap();
    store.disable("hackernews", &hn.hash(), "prueba").unwrap();
    let mut healthy = Registry::new();
    register(&mut healthy, store, &NO_KEYS, &Apis::default());
    assert_eq!(names(&healthy), ["wikipedia", "stackoverflow", "ddg"]);

    // pedir una desactivada dice por qué
    let mut q = Query::new("x");
    (q.paths, q.web) = (vec![], vec!["hackernews".to_owned()]);
    let err = healthy.retrieve(&q, Arc::new(NoLocal)).unwrap_err();
    assert_eq!(
        err.to_string(),
        "source `hackernews` disabled for a while: prueba"
    );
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
    let so = WebSource::preset("stackoverflow", &client, Arc::clone(&store), &cfg)
        .unwrap()
        .with_base(&base);
    assert!(search(&so, "borrow").is_err());
    assert_eq!(
        store.health("stackoverflow", &so.hash()).unwrap().timeouts,
        1
    );

    // un éxito corta la racha
    let server = Server::start(&[("/2.3/similar", "stackoverflow.json")]);
    let so = so.with_base(&server.base);
    store.record_timeout("stackoverflow", &so.hash()).unwrap();
    store.record_timeout("stackoverflow", &so.hash()).unwrap();
    assert!(search(&so, "borrow").is_ok());
    assert_eq!(
        store.health("stackoverflow", &so.hash()).unwrap().timeouts,
        0
    );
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
    register(&mut with, store(), &keys, &Apis::default());
    // los de pago van juntos en la cadena
    assert_eq!(names(&with).last().map(String::as_str), Some(PAID_CHAIN));

    // sin key ni aparece ni se menciona, ni siquiera al pedirla
    let mut without = Registry::new();
    register(&mut without, store(), &NO_KEYS, &Apis::default());
    assert!(!names(&without).contains(&PAID_CHAIN.to_owned()));
    let mut q = Query::new("x");
    (q.paths, q.web) = (vec![], vec!["brave".to_owned()]);
    let err = without.retrieve(&q, Arc::new(NoLocal)).unwrap_err();
    assert!(err.to_string().starts_with("unknown source `brave`"));
    assert!(!err.to_string().contains("disponibles: brave"));
    assert!(!err.to_string().contains(", brave"));
}

#[test]
fn apis_toml_points_an_engine_elsewhere_or_turns_it_off() {
    let keys = MemoryKeyStore::default().with(BRAVE_ID, "test-key");
    let server = Server::start(&[("/res/v1/web/search", "brave.json")]);
    let apis = Apis::parse(&format!("[brave]\nurl = \"{}\"", server.base));
    let store = store();
    let mut registry = Registry::new();
    let client = Client::with_loopback(Arc::clone(&store), true);
    register_web(&mut registry, &client, store, &config(), &keys, &apis).unwrap();
    let mut q = Query::new("rust async");
    (q.paths, q.web) = (vec![], vec![PAID_CHAIN.to_owned()]);
    let found = registry.retrieve(&q, Arc::new(NoLocal)).unwrap();
    assert!(!found.ranked.is_empty());
    assert_eq!(server.requests().len(), 1);

    // una entrada inválida la apaga aunque tenga key
    let mut off = Registry::new();
    register(
        &mut off,
        self::store(),
        &keys,
        &Apis::parse("[brave]\nmodel = \"x\""),
    );
    assert!(!names(&off).contains(&PAID_CHAIN.to_owned()));
}

#[test]
fn the_registered_chain_goes_brave_tavily_exa_perplexity() {
    // Brave y Tavily sin crédito: responde Exa y Perplexity ni se consulta
    let (brave, tavily, exa, perplexity) = (
        Server::rejecting(402),
        Server::rejecting(432),
        Server::start(&[("/search", "exa.json")]),
        Server::start(&[("/search", "perplexity.json")]),
    );
    let keys = MemoryKeyStore::default()
        .with(BRAVE_ID, "b")
        .with("UNICORN_KEY_TAVILY", "t")
        .with("UNICORN_KEY_EXA", "e")
        .with("UNICORN_KEY_PERPLEXITY_SEARCH", "p");
    let apis = Apis::parse(&format!(
        "[brave]
url = \"{}\"
[tavily]
url = \"{}\"
[exa]
url = \"{}\"
[perplexity-search]
url = \"{}\"",
        brave.base, tavily.base, exa.base, perplexity.base
    ));
    let store = store();
    let mut registry = Registry::new();
    let client = Client::with_loopback(Arc::clone(&store), true);
    register_web(&mut registry, &client, store, &config(), &keys, &apis).unwrap();
    let mut q = Query::new("rust async");
    (q.paths, q.web) = (vec![], vec![PAID_CHAIN.to_owned()]);
    let found = registry.retrieve(&q, Arc::new(NoLocal)).unwrap();
    assert!(!found.ranked.is_empty());
    let calls = [&brave, &tavily, &exa, &perplexity].map(|s| s.requests().len());
    assert_eq!(calls, [1, 1, 1, 0]);
}

#[test]
fn custom_priority_runs_one_provider_per_group_until_success_or_failure() {
    let (openai, answer_started, release_answer) = Server::held(&[], Some(402));
    let (tavily, search_started, release_search) =
        Server::held(&[("/search", "tavily.json")], None);
    let (native, native_started, release_native) = Server::held(&[], Some(404));
    let gemini = Server::start(&[("/v1beta/models/", "answer_gemini.json")]);
    let brave = Server::start(&[("/res/v1/web/search", "brave.json")]);
    let keys = MemoryKeyStore::default()
        .with(BRAVE_ID, "b")
        .with("UNICORN_KEY_TAVILY", "t")
        .with("UNICORN_KEY_GEMINI", "g")
        .with("UNICORN_KEY_OPENAI", "o");
    let apis = Apis::parse(&format!(
        r#"
        [priority]
        answers = ["grok", "openai"]
        search = ["exa", "tavily"]
        [tavily]
        url = "{}"
        [openai]
        url = "{}"
        [gemini]
        url = "{}"
        [brave]
        url = "{}"
    "#,
        tavily.base, openai.base, gemini.base, brave.base
    ));
    let store = store();
    let client = Client::with_loopback(Arc::clone(&store), true);
    let chain = configured(&client, &keys, &apis);
    assert_eq!(
        chain.iter().map(AnswerClient::name).collect::<Vec<_>>(),
        ["openai", "gemini"]
    );
    let mut registry = Registry::new();
    registry.register(source("hackernews", &native));
    register_web(&mut registry, &client, store, &config(), &keys, &apis).unwrap();
    let mut q = Query::new("rust");
    q.paths.clear();
    q.web = vec![PAID_CHAIN.into(), "hackernews".into()];
    thread::scope(|scope| {
        let answer = scope.spawn(|| first_answer(&chain, "rust", 100, &Output::default()));
        let search = scope.spawn(|| registry.retrieve(&q, Arc::new(NoLocal)));
        for started in [answer_started, search_started, native_started] {
            started.recv_timeout(Duration::from_secs(2)).unwrap();
        }
        assert!(gemini.requests().is_empty());
        assert!(brave.requests().is_empty());
        release_search.send(()).unwrap();
        release_native.send(()).unwrap();
        assert!(!search.join().unwrap().unwrap().ranked.is_empty());
        assert!(brave.requests().is_empty());
        assert!(gemini.requests().is_empty());
        release_answer.send(()).unwrap();
        assert_eq!(answer.join().unwrap().unwrap().provider, "gemini");
    });
    assert_eq!(
        first_answer(&chain, "another question", 100, &Output::default())
            .unwrap()
            .provider,
        "gemini"
    );
    assert_eq!(openai.requests().len(), 1);
    assert_eq!(gemini.requests().len(), 2);
}

#[test]
fn brave_reads_web_results_and_sends_the_key_only_in_the_header() {
    const KEY: &str = "test-key-12345";
    let server = Server::start(&[("/res/v1/web/search", "brave.json")]);
    let found = search(&brave(&server, store(), KEY), "rust async").unwrap();
    assert_eq!(found.len(), 2);

    let (requests, heads) = (server.requests(), server.heads());
    assert_eq!(requests, ["/res/v1/web/search?q=rust%20async&count=10"]);
    assert!(heads[0].contains(&format!("x-subscription-token: {KEY}")));
    assert!(requests.iter().all(|r| !r.contains(KEY)));
}

#[test]
fn a_rejected_key_disables_brave_with_a_clear_reason() {
    for status in [401, 403] {
        let server = Server::rejecting(status);
        let store = store();
        let source = brave(&server, Arc::clone(&store), "bad-key");
        assert!(search(&source, "rust").is_err());
        let (reason, _) = store.api_penalty("brave").unwrap().unwrap();
        assert_eq!(reason, "invalid key");
        assert!(search(&source, "different query").is_err());
        assert_eq!(server.requests().len(), 1);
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

/// Una fuente de pago con su key, contra el servidor local.
fn paid(name: &str, server: &Server, store: Arc<Store>) -> WebSource {
    let client = Client::with_loopback(Arc::clone(&store), true);
    WebSource::preset(name, &client, store, &config())
        .unwrap()
        .with_base(&server.base)
        .with_key("k-123")
}

#[test]
fn perplexity_posts_the_query_with_a_bearer_key() {
    let server = Server::start(&[("/search", "perplexity.json")]);
    let found = search(&paid("perplexity-search", &server, store()), "rust async").unwrap();
    assert_eq!(
        found,
        [
            (
                "Async in depth".into(),
                "https://tokio.rs/tokio/tutorial/async".into(),
                "How async works in Rust & Tokio.".into()
            ),
            (
                "No snippet".into(),
                "https://example.com/no-snippet".into(),
                String::new()
            ),
        ]
    );
    let head = &server.heads()[0];
    assert!(head.starts_with("post /search "), "{head}");
    assert!(head.contains("authorization: bearer k-123"), "{head}");
    assert!(head.contains("content-type: application/json"), "{head}");
    assert!(
        head.contains(r#"{"max_results":10,"query":"rust async"}"#),
        "{head}"
    );
}

#[test]
fn tavily_posts_a_basic_search_with_a_bearer_key() {
    let server = Server::start(&[("/search", "tavily.json")]);
    let found = search(&paid("tavily", &server, store()), "rust async").unwrap();
    assert_eq!(
        found,
        [
            (
                "Async in depth".into(),
                "https://tokio.rs/tokio/tutorial/async".into(),
                "How async works in Rust & Tokio.".into()
            ),
            (
                "No content".into(),
                "https://example.com/no-content".into(),
                String::new()
            ),
        ]
    );
    let head = &server.heads()[0];
    assert!(head.starts_with("post /search "), "{head}");
    assert!(head.contains("authorization: bearer k-123"), "{head}");
    assert!(head.contains("content-type: application/json"), "{head}");
    assert!(
        head.contains(
            r#"{"auto_parameters":false,"max_results":10,"query":"rust async","search_depth":"basic"}"#
        ),
        "{head}"
    );
}

#[test]
fn exa_posts_a_lite_search_and_joins_the_highlights() {
    let server = Server::start(&[("/search", "exa.json")]);
    let found = search(&paid("exa", &server, store()), "rust async").unwrap();
    assert_eq!(
        found,
        [
            (
                "Async in depth".into(),
                "https://tokio.rs/tokio/tutorial/async".into(),
                "How async works in Rust. … Tokio runs futures.".into()
            ),
            (
                "No highlights".into(),
                "https://example.com/no-highlights".into(),
                String::new()
            ),
        ]
    );
    let head = &server.heads()[0];
    assert!(head.starts_with("post /search "), "{head}");
    assert!(head.contains("x-api-key: k-123"), "{head}");
    assert!(!head.contains("authorization:"), "{head}");
    // el servidor de prueba guarda la petición en minúsculas (`numResults` → `numresults`)
    assert!(
        head.contains(
            r#"{"contents":{"highlights":true},"numresults":10,"query":"rust async","type":"lite"}"#
        ),
        "{head}"
    );
}

#[test]
fn empty_search_hits_advance_without_pausing_the_engine() {
    let empty = Server::start(&[("/search", "empty_search.json")]);
    let brave = Server::start(&[("/res/v1/web/search", "brave.json")]);
    let store = store();
    let chain = PaidChain::new(vec![
        paid("tavily", &empty, Arc::clone(&store)),
        paid("brave", &brave, Arc::clone(&store)),
    ]);
    for query in ["first term", "another term"] {
        assert_eq!(chain.search(&Query::new(query)).unwrap().len(), 2);
        assert!(store.api_penalty("tavily").unwrap().is_none());
    }
    assert_eq!(empty.requests().len(), 2);
    assert_eq!(brave.requests().len(), 2);
}

#[test]
fn malformed_answer_is_not_reused_from_cache() {
    let server = Server::start(&[("/v1/responses", "empty_search.json")]);
    let client = answering("openai", &server);
    for _ in 0..2 {
        assert!(
            client
                .ask("same question", 100, &Output::default())
                .is_err()
        );
    }
    assert_eq!(server.requests().len(), 2);
}

#[test]
fn the_paid_chain_tries_one_engine_at_a_time() {
    // Brave sin crédito (402): se usa Perplexity
    let (brave, perplexity) = (
        Server::rejecting(402),
        Server::start(&[("/search", "perplexity.json")]),
    );
    let store = store();
    let chain = PaidChain::new(vec![
        paid("brave", &brave, Arc::clone(&store)),
        paid("perplexity-search", &perplexity, Arc::clone(&store)),
    ]);
    let found = chain.search(&Query::new("rust async")).unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(
        (brave.requests().len(), perplexity.requests().len()),
        (1, 1)
    );

    // Brave responde: Perplexity ni se consulta
    let (brave, perplexity) = (
        Server::start(&[("/res/v1/web/search", "brave.json")]),
        Server::start(&[("/search", "perplexity.json")]),
    );
    let store = self::store();
    let chain = PaidChain::new(vec![
        paid("brave", &brave, Arc::clone(&store)),
        paid("perplexity-search", &perplexity, Arc::clone(&store)),
    ]);
    assert_eq!(chain.search(&Query::new("rust async")).unwrap().len(), 2);
    assert!(perplexity.requests().is_empty());

    // todos fallan: el error del último
    let (a, b) = (Server::rejecting(429), Server::rejecting(500));
    let chain = PaidChain::new(vec![
        paid("brave", &a, self::store()),
        paid("perplexity-search", &b, self::store()),
    ]);
    assert!(chain.search(&Query::new("x")).is_err());
}

/// Una API inteligente contra el servidor local.
fn answering(name: &str, server: &Server) -> AnswerClient {
    let provider = PROVIDERS.iter().find(|p| p.name == name).unwrap();
    let client = Client::with_loopback(store(), true);
    AnswerClient::new(provider, &client, "sk-test-777", None).with_base(&server.base)
}

#[test]
fn the_answer_chain_stops_at_the_first_useful_answer() {
    let gemini = Server::start(&[("/v1beta/models/", "answer_gemini.json")]);
    let openai = Server::start(&[("/v1/responses", "answer_openai.json")]);
    let chain = [answering("gemini", &gemini), answering("openai", &openai)];
    let a = first_answer(&chain, "who won euro 2024", 1000, &Output::default()).unwrap();
    assert_eq!(a.provider, "gemini");
    assert_eq!(a.text, "Spain won Euro 2024.");
    assert_eq!(
        a.citations,
        [("uefa.com".into(), "https://uefa.com/euro2024".into())]
    );
    // una sola llamada: OpenAI ni se consulta
    assert_eq!(gemini.requests().len(), 1);
    assert!(openai.requests().is_empty());
    // la key va solo en su cabecera
    let head = &gemini.heads()[0];
    assert!(head.contains("x-goog-api-key: sk-test-777"), "{head}");
    assert!(gemini.requests().iter().all(|r| !r.contains("sk-test")));
    assert!(
        head.contains("/v1beta/models/gemini-3.5-flash-lite:generatecontent"),
        "{head}"
    );
}

#[test]
fn the_default_models_are_the_lightest() {
    let (openai, perplexity) = (
        Server::start(&[("/v1/responses", "answer_openai.json")]),
        Server::start(&[("/v1/responses", "answer_openai.json")]),
    );
    first_answer(
        &[answering("openai", &openai)],
        "x",
        100,
        &Output::default(),
    )
    .unwrap();
    first_answer(
        &[answering("perplexity", &perplexity)],
        "x",
        100,
        &Output::default(),
    )
    .unwrap();
    let head = &openai.heads()[0];
    assert!(head.contains(r#""model":"gpt-6-luna""#), "{head}");
    let head = &perplexity.heads()[0];
    assert!(head.contains(r#""effort":"fast""#), "{head}");
    assert!(!head.contains(r#""model""#), "{head}");
}

#[test]
fn apis_toml_chooses_the_model_and_url_or_turns_an_api_off() {
    let server = Server::start(&[("/v1/responses", "answer_openai.json")]);
    let apis = Apis::parse(&format!(
        "[openai]\nmodel = \"gpt-6.1-terra\"\nurl = \"{}/\"\n[grok]\nmodel = \"\"",
        server.base
    ));
    let keys = MemoryKeyStore::default()
        .with("UNICORN_KEY_OPENAI", "sk-test-777")
        .with("UNICORN_KEY_GROK", "sk-test-777");
    let client = Client::with_loopback(store(), true);
    let chain = configured(&client, &keys, &apis);
    // grok quedó apagado por su entrada inválida
    let names: Vec<_> = chain.iter().map(AnswerClient::name).collect();
    assert_eq!(names, ["openai"]);
    let a = first_answer(&chain, "latest tokio", 1000, &Output::default()).unwrap();
    assert_eq!(a.provider, "openai");
    let head = &server.heads()[0];
    assert!(head.contains(r#""model":"gpt-6.1-terra""#), "{head}");

    // un modelo propio de perplexity va como `model`, sin `effort`
    let server = Server::start(&[("/v1/responses", "answer_openai.json")]);
    let apis = Apis::parse(&format!(
        "[perplexity]\nmodel = \"openai/gpt-6-luna\"\nurl = \"{}\"",
        server.base
    ));
    let keys = MemoryKeyStore::default().with("UNICORN_KEY_PERPLEXITY", "k");
    first_answer(
        &configured(&client, &keys, &apis),
        "x",
        100,
        &Output::default(),
    )
    .unwrap();
    let head = &server.heads()[0];
    assert!(head.contains(r#""model":"openai/gpt-6-luna""#) && !head.contains("effort"));
}

#[test]
fn a_failing_answer_api_passes_to_the_next_and_the_rest_wait() {
    let (brave, openai, grok) = (
        Server::rejecting(429),
        Server::start(&[("/v1/responses", "answer_openai.json")]),
        Server::start(&[("/v1/responses", "answer_openai.json")]),
    );
    let chain = [
        answering("brave-answers", &brave),
        answering("openai", &openai),
        answering("grok", &grok),
    ];
    let a = first_answer(&chain, "latest tokio", 1000, &Output::default()).unwrap();
    assert_eq!(a.provider, "openai");
    assert_eq!(brave.requests().len(), 1);
    assert_eq!(openai.requests().len(), 1);
    assert!(grok.requests().is_empty());
    assert!(openai.heads()[0].contains("authorization: bearer sk-test-777"));

    // todas fallan (o responden vacío): sin respuesta
    let (a, b) = (Server::rejecting(500), Server::start(&[]));
    assert!(
        first_answer(
            &[answering("gemini", &a), answering("perplexity", &b)],
            "x",
            100,
            &Output::default()
        )
        .is_none()
    );
    // sin ninguna configurada, tampoco
    assert!(first_answer(&[], "x", 100, &Output::default()).is_none());
}
