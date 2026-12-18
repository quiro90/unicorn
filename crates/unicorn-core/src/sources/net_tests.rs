//! Pruebas del cliente HTTP contra un servidor en 127.0.0.1 levantado por cada test:
//! ninguna sale de la máquina.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::Penalties;
use super::Store;
use super::net::{Client, Detail, NetError, Policy, user_agent};
use crate::config::WebLimits as Limits;

/// Respuesta que da el servidor de prueba.
struct Reply {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
    delay: Duration,
}

impl Reply {
    fn new(status: u16, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: body.into(),
            delay: Duration::ZERO,
        }
    }

    fn with_header(mut self, name: &'static str, value: &str) -> Self {
        self.headers.push((name, value.to_owned()));
        self
    }

    fn after(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
}

type Log = Arc<Mutex<Vec<(String, String)>>>;

/// Servidor HTTP en 127.0.0.1; `handler` recibe la ruta y cuántas veces se pidió.
struct Server {
    base: String,
    /// `(ruta, User-Agent)` de cada petición recibida.
    hits: Log,
}

impl Server {
    fn start(handler: impl Fn(&str, usize) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let hits = Log::default();
        let (log, handler) = (hits.clone(), Arc::new(handler));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (log, handler) = (log.clone(), handler.clone());
                thread::spawn(move || answer(stream, &log, &*handler));
            }
        });
        Self { base, hits }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    fn count(&self, path: &str) -> usize {
        self.hits
            .lock()
            .unwrap()
            .iter()
            .filter(|(p, _)| p == path)
            .count()
    }
}

fn answer(mut stream: TcpStream, log: &Log, handler: &dyn Fn(&str, usize) -> Reply) {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head);
    let body_len = head
        .lines()
        .find_map(|l| {
            l.to_ascii_lowercase()
                .starts_with("content-length:")
                .then(|| l[15..].trim().parse::<usize>().ok())
                .flatten()
        })
        .unwrap_or(0);
    if body_len > 0 {
        let mut req_body = vec![0u8; body_len];
        let _ = stream.read_exact(&mut req_body);
    }
    let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
    let agent = head
        .lines()
        .find_map(|l| {
            l.to_ascii_lowercase()
                .starts_with("user-agent:")
                .then(|| l[11..].trim().to_owned())
        })
        .unwrap_or_default();
    let seen = {
        let mut log = log.lock().unwrap();
        log.push((path.clone(), agent));
        log.iter().filter(|(p, _)| *p == path).count()
    };

    let reply = handler(&path, seen);
    thread::sleep(reply.delay);
    let mut out = format!("HTTP/1.1 {} X\r\nConnection: close\r\n", reply.status);
    for (name, value) in &reply.headers {
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    out.push_str(&format!("Content-Length: {}\r\n\r\n", reply.body.len()));
    let _ = stream.write_all(out.as_bytes());
    let _ = stream.write_all(&reply.body);
}

/// Servidor sin `robots.txt`; el resto lo decide `page`.
fn open_site(page: impl Fn(&str, usize) -> Reply + Send + Sync + 'static) -> Server {
    Server::start(move |path, seen| match path {
        "/robots.txt" => Reply::new(404, ""),
        _ => page(path, seen),
    })
}

fn store() -> Arc<Store> {
    Arc::new(Store::open(Path::new(":memory:")).unwrap())
}

/// Cliente con la excepción de loopback: el servidor de prueba vive en 127.0.0.1.
fn client() -> Client {
    Client::with_loopback(store(), true)
}

/// Cliente sin excepciones, como el de producción.
fn strict_client() -> Client {
    Client::with_loopback(store(), false)
}

fn policy() -> Policy {
    Policy {
        backoff: Duration::from_millis(50),
        ..Policy::new(&Limits::default())
    }
}

fn net_error(err: &anyhow::Error) -> &NetError {
    err.downcast_ref::<NetError>()
        .expect("debía ser un NetError")
}

#[test]
fn sends_user_agent_and_caches_the_second_request() {
    let server = open_site(|_, _| Reply::new(200, "hola"));
    let http = client();
    let src = http.source("t", policy());

    let first = src.get(&server.url("/a?q=1")).unwrap();
    assert_eq!((first.text().as_str(), first.cached), ("hola", false));
    let second = src.get(&server.url("/a?q=1")).unwrap();
    assert_eq!((second.text().as_str(), second.cached), ("hola", true));

    // La segunda petición no llegó al servidor, y robots.txt se bajó una sola vez.
    assert_eq!(server.count("/a?q=1"), 1);
    assert_eq!(server.count("/robots.txt"), 1);
    let agent = server.hits.lock().unwrap()[0].1.clone();
    assert_eq!(agent, user_agent());
    assert!(agent.starts_with("unicorn/"));
    assert!(agent.ends_with("(+https://github.com/quiro90/unicorn)"));
}

#[test]
fn robots_txt_blocks_without_downloading() {
    let server = Server::start(|path, _| match path {
        "/robots.txt" => Reply::new(200, "User-agent: *\nDisallow: /secreto\n"),
        _ => Reply::new(200, "contenido"),
    });
    let src = client().source("t", policy());

    let err = src.get(&server.url("/secreto/x")).unwrap_err();
    assert!(matches!(net_error(&err), NetError::Blocked { .. }));
    assert!(err.to_string().contains("robots.txt"));
    assert_eq!(server.count("/secreto/x"), 0);
    assert!(src.get(&server.url("/publico")).is_ok());
}

#[test]
fn api_failure_penalty_uses_configured_minutes_or_longer_retry_after() {
    let config =
        crate::config::Config::parse(Some("[web]\napi_penalty_minutes = 3"), None, None).unwrap();
    let store = store();
    let client = Client::with_loopback(Arc::clone(&store), true);
    let custom = Penalties::from(&config.web.limits);
    let default = Penalties::from(&Limits::default());
    assert_eq!(default, Penalties::new(20, 24));
    for (name, penalties, wait, expected) in [
        ("default", default, 1, 1200),
        ("custom", custom, 1, 180),
        ("limited", custom, 600, 600),
    ] {
        let src = client.source(name, policy());
        let start = crate::walk::unix_now() as i64;
        src.api_attempt(&penalties, None, || {
            Err::<(), _>(
                NetError::RateLimited {
                    code: 429,
                    wait: Some(Duration::from_secs(wait)),
                    detail: Detail::default(),
                }
                .into(),
            )
        })
        .unwrap_err();
        let (_, until) = store.api_penalty(name).unwrap().unwrap();
        assert!((start + expected..=crate::walk::unix_now() as i64 + expected).contains(&until));
    }
}

#[test]
fn absolute_retry_after_pauses_only_the_failed_api() {
    let server = open_site(|_, _| {
        Reply::new(429, "").with_header("Retry-After", "Fri, 01 Jan 2100 00:00:00 GMT")
    });
    let store = store();
    let client = Client::with_loopback(Arc::clone(&store), true);
    let src = client.source("limited", policy());
    let penalties = Penalties::from(&Limits::default());
    let start = crate::walk::unix_now() as i64;
    assert!(
        src.api_attempt(&penalties, None, || src.get(&server.url("/x")))
            .is_err()
    );
    let (_, until) = store.api_penalty("limited").unwrap().unwrap();
    // un vencimiento absurdo vale una semana, como mucho
    let expected = start + 7 * crate::calendar::DAY_SECS;
    assert!((expected..=expected + 2).contains(&until));
    assert!(store.api_penalty("other").unwrap().is_none());
}

#[test]
fn retries_after_429_honoring_retry_after() {
    let server = open_site(|_, seen| match seen {
        1 => Reply::new(429, "").with_header("Retry-After", "1"),
        _ => Reply::new(200, "ok"),
    });
    let src = client().source("t", policy());

    let started = Instant::now();
    assert_eq!(src.get(&server.url("/x")).unwrap().text(), "ok");
    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_eq!(server.count("/x"), 2);
}

#[test]
fn gives_up_when_the_requested_wait_is_too_long() {
    let server = open_site(|_, _| Reply::new(429, "").with_header("Retry-After", "100"));
    let src = client().source(
        "t",
        Policy {
            max_wait: Duration::from_secs(2),
            ..policy()
        },
    );

    let err = src.get(&server.url("/x")).unwrap_err();
    let wait = Duration::from_secs(100);
    assert!(matches!(net_error(&err), NetError::RateLimited { wait: Some(w), .. } if *w == wait));
    assert_eq!(server.count("/x"), 1);
}

#[test]
fn times_out_on_a_slow_server() {
    let server = open_site(|_, _| Reply::new(200, "tarde").after(Duration::from_millis(800)));
    let src = client().source(
        "t",
        Policy {
            read_timeout: Duration::from_millis(200),
            ..policy()
        },
    );

    let err = src.get(&server.url("/lento")).unwrap_err();
    assert_eq!(*net_error(&err), NetError::Timeout);
}

#[test]
fn truncates_at_the_byte_limit() {
    let server = open_site(|_, _| Reply::new(200, vec![b'a'; 1000]));
    let src = client().source(
        "t",
        Policy {
            max_bytes: 100,
            ..policy()
        },
    );

    let page = src.get(&server.url("/grande")).unwrap();
    assert_eq!((page.body.len(), page.truncated), (100, true));
    // La caché conserva el truncado.
    let again = src.get(&server.url("/grande")).unwrap();
    assert_eq!(
        (again.body.len(), again.truncated, again.cached),
        (100, true, true)
    );
}

#[test]
fn rejects_http_errors_and_foreign_schemes() {
    let server = open_site(|_, _| Reply::new(500, "boom"));
    let src = client().source("t", policy());

    let err = src.get(&server.url("/roto")).unwrap_err();
    assert!(matches!(
        net_error(&err),
        NetError::Status { code: 500, .. }
    ));
    // el cuerpo sirve para clasificar, pero no se muestra
    assert!(!format!("{err:?}").contains("boom"));
    // lo que lee el agente, en inglés
    assert_eq!(net_error(&err).to_string(), "HTTP 500");
    assert!(src.get("ftp://127.0.0.1/x").is_err());
}

#[test]
fn spaces_requests_by_the_minimum_interval() {
    let server = open_site(|_, _| Reply::new(200, "ok"));
    let src = client().source(
        "t",
        Policy {
            min_interval: Duration::from_millis(300),
            ..policy()
        },
    );

    // robots.txt y las dos páginas pasan por el mismo limitador: dos esperas completas.
    let started = Instant::now();
    src.get(&server.url("/1")).unwrap();
    src.get(&server.url("/2")).unwrap();
    assert!(started.elapsed() >= Duration::from_millis(600));
}

#[test]
fn defer_postpones_the_next_request() {
    let server = open_site(|_, _| Reply::new(200, "ok"));
    let src = client().source("t", policy());
    src.get(&server.url("/1")).unwrap();

    src.defer(Duration::from_millis(400));
    let started = Instant::now();
    src.get(&server.url("/2")).unwrap();
    assert!(started.elapsed() >= Duration::from_millis(400));
}

#[test]
fn reading_a_page_returns_its_text_as_markdown() {
    // el extractor descarta las páginas con muy poco texto
    let html = format!(
        "<html><head><title>Guía</title></head><body><main><h2>Fauna</h2>         <p>El ornitorrinco pone huevos. {}</p></main></body></html>",
        "palabra ".repeat(40)
    );
    let server = open_site(move |_, _| {
        Reply::new(200, html.clone()).with_header("Content-Type", "text/html")
    });
    let reader = super::WebReader::with_client(client(), &crate::config::WebConfig::default());
    let page = reader.read(&server.url("/guia")).unwrap();
    assert!(page.warnings.is_empty(), "{:?}", page.warnings);
    assert_eq!(page.title.as_deref(), Some("Guía"));
    assert!(page.content.contains("ornitorrinco"), "{}", page.content);
}

/// El error es un bloqueo por dirección interna.
fn assert_internal(err: &anyhow::Error) {
    assert!(
        matches!(net_error(err), NetError::Blocked { reason, .. } if reason.contains("internal")),
        "{err}"
    );
}

#[test]
fn blocks_internal_addresses_without_connecting() {
    let server = open_site(|_, _| Reply::new(200, "secreto"));
    let src = strict_client().source("t", policy());

    // loopback por IP, por nombre y redes privadas: ninguna llega al servidor
    let started = Instant::now();
    for url in [
        server.url("/x"),
        "http://localhost/".to_owned(),
        "http://10.0.0.1/".to_owned(),
        "http://169.254.169.254/latest".to_owned(),
        "http://[::1]/".to_owned(),
    ] {
        assert_internal(&src.get(&url).unwrap_err());
    }
    assert_eq!(server.count("/x"), 0);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn blocks_a_redirect_to_an_internal_address() {
    let server = open_site(|path, _| match path {
        "/salto" => Reply::new(302, "").with_header("Location", "http://10.0.0.1/interno"),
        _ => Reply::new(200, "ok"),
    });
    // el loopback del servidor de prueba está permitido; el destino del redirect, no
    let src = client().source("t", policy());

    let started = Instant::now();
    assert_internal(&src.get(&server.url("/salto")).unwrap_err());
    // 10.0.0.1 no responde: si se hubiera intentado conectar, tardaría el connect timeout
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn follows_redirects_up_to_the_limit() {
    let server = open_site(|path, _| match path {
        "/ok" => Reply::new(200, "llegué"),
        "/rel" => Reply::new(301, "").with_header("Location", "ok"),
        _ => Reply::new(302, "").with_header("Location", "/bucle"),
    });
    let src = client().source("t", policy());

    assert_eq!(src.get(&server.url("/rel")).unwrap().text(), "llegué");
    let err = src.get(&server.url("/bucle")).unwrap_err();
    assert!(err.to_string().contains("redirects"), "{err}");
    // el original más cinco saltos
    assert_eq!(server.count("/bucle"), 6);
}

#[test]
fn rejects_credentials_in_the_url() {
    let server = open_site(|_, _| Reply::new(200, "ok"));
    let src = client().source("t", policy());

    let url = server.url("/x").replace("http://", "http://user:pw@");
    let err = src.get(&url).unwrap_err();
    assert!(err.to_string().contains("credentials"), "{err}");
    assert!(!err.to_string().contains("pw"));
    assert_eq!(server.count("/x"), 0);
}

#[test]
fn rejects_non_textual_content() {
    let server = open_site(|path, _| match path {
        "/foto" => Reply::new(200, vec![0x89, b'P']).with_header("Content-Type", "image/png"),
        "/api" => Reply::new(200, "{}").with_header("Content-Type", "application/vnd.api+json"),
        _ => Reply::new(200, "texto"),
    });
    let src = client().source("t", policy());

    let err = src.get(&server.url("/foto")).unwrap_err();
    assert!(err.to_string().contains("not text"), "{err}");
    let api = src.get(&server.url("/api")).unwrap();
    assert_eq!(
        api.content_type.as_deref(),
        Some("application/vnd.api+json")
    );
    assert!(!api.is_html());
    // sin `Content-Type` también se acepta
    assert!(src.get(&server.url("/sin-tipo")).is_ok());
}

#[test]
fn robots_txt_is_checked_on_every_redirect_hop() {
    let target = Server::start(|path, _| match path {
        "/robots.txt" => Reply::new(200, "User-agent: *\nDisallow: /privado\n"),
        _ => Reply::new(200, "contenido"),
    });
    let (to_blocked, to_allowed) = (target.url("/privado/x"), target.url("/publico"));
    let origin = open_site(move |path, _| match path {
        "/a" => Reply::new(302, "").with_header("Location", &to_blocked),
        _ => Reply::new(302, "").with_header("Location", &to_allowed),
    });
    let src = client().source("t", policy());

    let err = src.get(&origin.url("/a")).unwrap_err();
    assert!(matches!(net_error(&err), NetError::Blocked { .. }), "{err}");
    assert_eq!(target.count("/privado/x"), 0);
    // un destino permitido sí se sigue
    assert_eq!(src.get(&origin.url("/b")).unwrap().text(), "contenido");
}

#[test]
fn documents_by_url_become_markdown() {
    use crate::content::office::tests::{docx, para};
    use crate::sources::WebReader;
    let body = docx(&[para("Ttulo1", "Plazos"), para("", "Vence a 30 días.")].concat());
    // texto que no comprime: el zip pasa el tope de página
    let mut seed = 7u64;
    let noise: String = (0..20_000)
        .map(|_| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            char::from(b'a' + (seed >> 59) as u8 % 26)
        })
        .collect();
    let big = docx(&para("", &noise));
    let site = open_site(move |path, _| match path {
        "/informe" => Reply::new(200, body.clone()).with_header(
            "Content-Type",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        "/files/informe.docx" => {
            Reply::new(200, body.clone()).with_header("Content-Type", "application/octet-stream")
        }
        "/grande.docx" => Reply::new(200, big.clone()),
        _ => Reply::new(404, ""),
    });
    let mut config = crate::config::WebConfig::default();
    config.limits.page_bytes = 8 * 1024;
    let reader = WebReader::with_client(client(), &config);
    for url in [site.url("/informe"), site.url("/files/informe.docx")] {
        let doc = reader.read(&url).unwrap();
        assert_eq!(doc.content, "# Plazos\n\nVence a 30 días.\n", "{url}");
        assert_eq!(doc.warnings, ["converted from docx, 1 headings, 0 tables"]);
    }
    let err = reader.read(&site.url("/grande.docx")).unwrap_err();
    assert!(
        format!("{err:#}").contains("larger than the page limit"),
        "{err:#}"
    );
}

#[cfg(feature = "dev-log")]
#[test]
fn with_dev_log_each_fetch_is_logged_without_its_headers() {
    let server = open_site(|_, _| Reply::new(200, "hola"));
    let src = client()
        .source("t", policy())
        .with_auth("x-api-key", "secreto-123");
    let ((), lines) = crate::devlog::capture::events(|| {
        src.get(&server.url("/a")).unwrap();
        src.get(&server.url("/a")).unwrap();
    });
    let fetches: Vec<_> = lines.iter().filter(|l| l["event"] == "fetch").collect();
    assert_eq!(fetches.len(), 2);
    assert_eq!(
        (&fetches[0]["source"], &fetches[0]["method"]),
        (&"t".into(), &"GET".into())
    );
    assert_eq!(
        (&fetches[0]["cached"], &fetches[1]["cached"]),
        (&false.into(), &true.into())
    );
    assert_eq!(fetches[0]["bytes"], 4);
    assert!(fetches[0]["url"].as_str().unwrap().ends_with("/a"));
    assert!(lines.iter().all(|l| !l.to_string().contains("secreto-123")));
}

#[test]
fn web_log_records_each_provider_in_chain_and_parallel_search_without_leaking_secrets() {
    use super::answers::{AnswerClient, PROVIDERS, first_answer_with_log};
    use super::{Source, WebLogContext, WebSource};

    let api_server = Server::start(|path, _| match path {
        "/res/v1/chat/completions" => Reply::new(402, r#"{"error":"secret-quota-body"}"#),
        p if p.contains(":generateContent") => Reply::new(
            200,
            r#"{"candidates":[{"content":{"parts":[{"text":"Rust 1.90 answer body."}]}}]}"#,
        ),
        _ => Reply::new(404, ""),
    });
    let search_server = open_site(|path, _| {
        if path.starts_with("/api/v1/search") {
            Reply::new(
                200,
                r#"{"hits":[{"title":"HN hit","url":"https://hn.dev/1","objectID":"1"}]}"#,
            )
        } else if path == "/search" {
            Reply::new(
                200,
                r#"{"results":[{"title":"Tavily hit","url":"https://t.dev/1","content":"Summary text"}]}"#,
            )
        } else {
            Reply::new(404, "")
        }
    });

    let store = Arc::new(Store::open(Path::new(":memory:")).unwrap());
    let c = Client::with_loopback(Arc::clone(&store), true);
    let log = WebLogContext {
        agent: "claude".into(),
        limit: 50,
    };

    // Cadena de API inteligentes: brave-answers falla (quota), gemini responde.
    let chain = vec![
        AnswerClient::new(&PROVIDERS[0], &c, "super-secret-brave-key", None)
            .with_base(&api_server.base),
        AnswerClient::new(&PROVIDERS[1], &c, "super-secret-gemini-key", None)
            .with_base(&api_server.base),
    ];
    let ans =
        first_answer_with_log(&chain, "rust release", 300, &Penalties::new(20, 24), &log).unwrap();
    assert_eq!(ans.provider, "gemini");

    // Una segunda llamada saltea a brave-answers (ya en pausa) sin anotarlo de nuevo.
    let _ = first_answer_with_log(&chain, "rust release 2", 300, &Penalties::new(20, 24), &log);

    // Motores web (gratuito + con clave) anotan 1 fila cada uno.
    let cfg = crate::config::WebConfig::default();
    let hn = WebSource::preset("hackernews", &c, Arc::clone(&store), &cfg)
        .unwrap()
        .with_base(&search_server.base)
        .with_log(log.clone());
    let tavily = WebSource::preset("tavily", &c, Arc::clone(&store), &cfg)
        .unwrap()
        .with_key("super-secret-tavily-key")
        .with_base(&search_server.base)
        .with_log(log);
    let q = crate::Query::new("rust release");
    assert!(!hn.search(&q).unwrap().is_empty());
    assert!(!tavily.search(&q).unwrap().is_empty());

    let rows = store.web_logs(50).unwrap();
    // Orden inverso: tavily, hackernews, gemini (2.ª), gemini (1.ª), brave-answers (fallo)
    let summary: Vec<(&str, &str, bool)> = rows
        .iter()
        .map(|r| (r.provider.as_str(), r.error.as_str(), r.chars > 0))
        .collect();
    assert_eq!(
        summary,
        [
            ("tavily", "", true),
            ("hackernews", "", true),
            ("gemini", "", true),
            ("gemini", "", true),
            ("brave-answers", "quota", false),
        ]
    );
    assert!(rows.iter().all(|r| r.agent == "claude"));
    let serialized = serde_json::to_string(&rows).unwrap();
    for secret in [
        "super-secret-brave-key",
        "super-secret-gemini-key",
        "super-secret-tavily-key",
        "secret-quota-body",
        "Rust 1.90 answer body.",
    ] {
        assert!(
            !serialized.contains(secret),
            "filtró {secret}: {serialized}"
        );
    }
}
