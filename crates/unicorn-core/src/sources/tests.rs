//! Pruebas del orquestador con fuentes falsas en memoria.
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use anyhow::Result;

use super::*;
use crate::memory::Memory;
use crate::{Candidate, Origin, Query, Retrieved, SourceStatus, Status, build_context};
use crate::{render_compact, render_json};

/// Fuente en memoria: devuelve `found` tras `delay`, y se corta a los `timeout`.
struct Fake {
    name: &'static str,
    kind: SourceKind,
    delay: Duration,
    timeout: Option<Duration>,
    found: Vec<Candidate>,
    /// Si está, la fuente falla con este motivo.
    error: Option<&'static str>,
}

impl Fake {
    fn new(name: &'static str, kind: SourceKind, found: Vec<Candidate>) -> Self {
        Self {
            name,
            kind,
            delay: Duration::ZERO,
            timeout: None,
            found,
            error: None,
        }
    }

    fn web(name: &'static str, found: Vec<Candidate>) -> Self {
        Self::new(name, SourceKind::Web, found)
    }

    /// La fuente está caída: falla con `reason`.
    fn down(mut self, reason: &'static str) -> Self {
        self.error = Some(reason);
        self
    }

    /// Tarda `delay` y su timeout es `timeout`.
    fn slow(mut self, delay: Duration, timeout: Duration) -> Self {
        self.delay = delay;
        self.timeout = Some(timeout);
        self
    }
}

impl Source for Fake {
    fn name(&self) -> &str {
        self.name
    }
    fn kind(&self) -> SourceKind {
        self.kind
    }
    fn timeout(&self) -> Option<Duration> {
        self.timeout
    }
    fn search(&self, _: &Query) -> Result<Vec<Candidate>> {
        thread::sleep(self.delay);
        match self.error {
            Some(reason) => anyhow::bail!(reason),
            None => Ok(self.found.clone()),
        }
    }
}

fn candidate(origin: Origin, title: &str, description: &str) -> Candidate {
    Candidate {
        origin,
        content: description.into(),
        symbol: Some(title.into()),
        kind: None,
        matches: vec![],
        signature: None,
        name_match: false,
        decl_line: 0,
        members: vec![],
    }
}

fn page(url: &str, title: &str, description: &str) -> Candidate {
    let origin = Origin::Web {
        source: "fake".into(),
        url: url.into(),
    };
    candidate(origin, title, description)
}

fn file(path: &str, title: &str, description: &str) -> Candidate {
    candidate(Origin::local(path, 1, 3), title, description)
}

/// Consulta que solo nombra fuentes web.
fn web_query(text: &str, names: &[&str]) -> Query {
    let mut q = Query::new(text);
    q.paths.clear();
    q.web = names.iter().map(|n| n.to_string()).collect();
    q
}

fn local() -> Arc<dyn Source> {
    Arc::new(Fake::new("local", SourceKind::Local, vec![]))
}

fn refs(r: &Retrieved) -> Vec<String> {
    r.ranked
        .iter()
        .map(|x| x.candidate.origin.reference().to_string())
        .collect()
}

fn numbered_pages(n: usize) -> Vec<Candidate> {
    (0..n)
        .map(|i| page(&format!("https://x.dev/{i}"), "rust", "rust"))
        .collect()
}

#[test]
fn a_slow_source_fails_without_breaking_the_search() {
    let mut registry = Registry::new();
    registry.register(Fake::web(
        "ok",
        vec![
            page("https://a.dev/rust", "Rust guide", "learn rust"),
            page("https://a.dev/go", "Go guide", "learn go"),
        ],
    ));
    registry.register(
        Fake::web("fake", vec![page("https://b.dev", "Rust", "rust")])
            .slow(Duration::from_millis(600), Duration::from_millis(50)),
    );
    let q = web_query("rust guide", &["ok", "fake"]);
    let found = registry.retrieve(&q, local()).unwrap();
    assert_eq!(
        found.sources,
        vec![
            SourceStatus::found("ok", 2),
            SourceStatus::failed("fake", "timeout")
        ]
    );
    let response = build_context(&q, found);
    assert_ne!(response.status, Status::Empty);
    assert!(render_compact(&response).contains("SOURCES: ok ✓2 · fake ✗ timeout\n"));
    assert!(render_json(&response).contains(r#""error":"timeout""#));
}

#[test]
fn an_unknown_source_lists_the_available_ones() {
    let mut registry = Registry::new();
    let error = |registry: &Registry| {
        let q = web_query("rust", &["nope"]);
        registry.retrieve(&q, local()).unwrap_err().to_string()
    };
    let none = error(&registry);
    assert!(
        none.contains("`nope`") && none.contains("disponibles: ninguna"),
        "{none}"
    );
    registry.register(Fake::web("wikipedia", vec![]));
    registry.register(Fake::new("jira", SourceKind::Mcp, vec![]));
    let message = error(&registry);
    assert!(
        message.contains("wikipedia") && !message.contains("jira"),
        "{message}"
    );
}

#[test]
fn only_local_is_the_search_as_is() {
    let mut registry = Registry::new();
    registry.register(Fake::web(
        "wiki",
        vec![page("https://a.dev", "Rust", "rust")],
    ));
    let only = Fake::new(
        "local",
        SourceKind::Local,
        vec![file("src/a.rs", "Rust", "rust")],
    );
    let found = registry
        .retrieve(&Query::new("rust"), Arc::new(only))
        .unwrap();
    assert_eq!(refs(&found), vec!["src/a.rs:1-3"]);
    assert!(found.sources.is_empty());
}

#[test]
fn what_is_named_is_what_is_searched() {
    let mut registry = Registry::new();
    registry.register(Fake::web(
        "wiki",
        vec![page("https://a.dev", "Rust", "rust")],
    ));
    let project = || -> Arc<dyn Source> {
        Arc::new(Fake::new(
            "local",
            SourceKind::Local,
            vec![file("src/a.rs", "Rust", "rust")],
        ))
    };
    let only_web = registry.retrieve(&web_query("rust", &["wiki"]), project());
    assert_eq!(refs(&only_web.unwrap()), vec!["web:https://a.dev"]);
    // con `--path` explícito, el proyecto también entra (primero)
    let mut both = web_query("rust", &["wiki"]);
    both.paths = vec![".".into()];
    let found = registry.retrieve(&both, project()).unwrap();
    let names: Vec<_> = found.sources.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["local", "wiki"]);
    assert_eq!(found.ranked.len(), 2);
}

#[test]
fn sources_fuse_by_rank_and_dedup_by_ref() {
    let mut registry = Registry::new();
    // `shared` es la 2ª de ambas listas, con otra grafía de la URL en la segunda
    registry.register(Fake::web(
        "a",
        vec![
            page("https://x.dev/only-a", "rust rust", "rust rust rust"),
            page("https://x.dev/shared", "rust", "rust and more words"),
        ],
    ));
    registry.register(Fake::web(
        "b",
        vec![
            page("https://x.dev/only-b", "rust rust", "rust rust rust"),
            page("HTTPS://X.dev/shared/#top", "rust", "rust and more words"),
        ],
    ));
    let q = web_query("rust", &["a", "b"]);
    let found = registry.retrieve(&q, local()).unwrap();
    // tres resultados únicos, y el que coinciden las dos fuentes va primero
    assert_eq!(found.ranked.len(), 3, "{:?}", refs(&found));
    assert_eq!(refs(&found)[0], "web:https://x.dev/shared");
}

#[test]
fn offset_skips_fused_results() {
    let mut registry = Registry::new();
    registry.register(Fake::web("wiki", numbered_pages(4)));
    let mut q = web_query("rust", &["wiki"]);
    q.offset = 3;
    let mut found = registry.retrieve(&q, local()).unwrap();
    found.skip(q.offset);
    let response = build_context(&q, found);
    assert_eq!(response.fragments.len(), 1);
    assert_eq!(response.offset, 3);
    assert!(render_compact(&response).contains("OFFSET: 3"));
}

#[test]
fn memory_continues_a_search_with_external_results() {
    let dir = std::env::temp_dir().join(format!("unicorn-sources-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut registry = Registry::new();
    registry.register(Fake::web("wiki", numbered_pages(3)));
    let mut q = web_query("memory external", &["wiki"]);
    q.index_dir = Some(dir.clone());
    let ranked = registry.retrieve(&q, local()).unwrap().ranked;

    let first = Memory::open(&q, "", &ranked, true).unwrap();
    assert_eq!(first.delivered, 0);
    first.record(2).unwrap();
    // la misma lista sigue donde quedó; otra lista (otras refs) empieza de cero
    assert_eq!(Memory::open(&q, "", &ranked, false).unwrap().delivered, 2);
    assert_eq!(
        Memory::open(&q, "", &ranked[1..], false).unwrap().delivered,
        0
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn external_scores_are_normalized_against_the_best() {
    let mut registry = Registry::new();
    registry.register(Fake::web(
        "wiki",
        vec![
            page("https://x.dev/desc", "unrelated", "rust"),
            page("https://x.dev/title", "rust", "unrelated"),
            page("https://x.dev/none", "unrelated", "unrelated"),
        ],
    ));
    let found = registry
        .retrieve(&web_query("rust", &["wiki"]), local())
        .unwrap();
    let scores: Vec<f32> = found.ranked.iter().map(|r| r.score).collect();
    // el título pesa más que la descripción; sin términos, 0
    assert_eq!(refs(&found)[0], "web:https://x.dev/title");
    assert_eq!(scores[0], 1.0);
    assert!(scores[1] > 0.0 && scores[1] < 1.0);
    assert_eq!(scores[2], 0.0);
    assert_eq!(found.terms, vec!["rust".to_string()]);
}

#[test]
fn an_mcp_server_order_is_one_more_signal() {
    let tied = || {
        (0..3)
            .map(|i| {
                let origin = Origin::Mcp {
                    server: "jira".into(),
                    id: format!("T-{i}"),
                    url: None,
                };
                candidate(origin, "rust", "rust")
            })
            .collect()
    };
    let mut registry = Registry::new();
    registry.register(Fake::new("jira", SourceKind::Mcp, tied()));
    let mut q = Query::new("rust");
    q.paths.clear();
    q.mcp = vec!["jira".into()];
    let found = registry.retrieve(&q, local()).unwrap();
    assert_eq!(
        refs(&found),
        vec!["mcp:jira:T-0", "mcp:jira:T-1", "mcp:jira:T-2"]
    );
}

#[test]
fn indexed_documents_answer_when_the_source_goes_down() {
    let store = Arc::new(Store::open(std::path::Path::new(":memory:")).unwrap());
    let pages = || {
        vec![
            page("https://a.dev/rust", "Rust guide", "learn rust"),
            page("https://a.dev/go", "Go guide", "learn go"),
        ]
    };
    let q = web_query("rust guide", &["fake"]);

    let mut up = Registry::with_store(Arc::clone(&store));
    up.register(Fake::web("fake", pages()));
    let live = up.retrieve(&q, local()).unwrap();
    assert_eq!(live.sources, vec![SourceStatus::found("fake", 2)]);

    // la misma fuente apagada: salen los indexados y el estado lo dice
    let mut down = Registry::with_store(Arc::clone(&store));
    down.register(Fake::web("fake", pages()).down("timeout"));
    let found = down.retrieve(&q, local()).unwrap();
    assert_eq!(found.sources.len(), 1);
    assert_eq!(found.sources[0].name, "fake");
    assert_eq!(
        found.sources[0].error.as_deref(),
        Some("timeout (2 indexados)")
    );
    assert_eq!(
        refs(&found),
        vec!["web:https://a.dev/rust", "web:https://a.dev/go"]
    );
    let response = build_context(&q, found);
    assert_ne!(response.status, Status::Empty);
    assert!(render_compact(&response).contains(
        "SOURCES: fake ✗ timeout (2 indexados)
"
    ));

    // sin nada indexado, el estado es el de siempre
    let mut empty = Registry::with_store(Arc::new(
        Store::open(std::path::Path::new(":memory:")).unwrap(),
    ));
    empty.register(Fake::web("fake", pages()).down("timeout"));
    let found = empty.retrieve(&q, local()).unwrap();
    assert_eq!(found.sources, vec![SourceStatus::failed("fake", "timeout")]);
    assert!(found.ranked.is_empty());
}

#[test]
fn indexing_never_stores_the_local_project() {
    let store = Arc::new(Store::open(std::path::Path::new(":memory:")).unwrap());
    let mut registry = Registry::with_store(Arc::clone(&store));
    registry.register(Fake::web(
        "wiki",
        vec![page("https://a.dev", "Rust", "rust")],
    ));
    let project: Arc<dyn Source> = Arc::new(Fake::new(
        "local",
        SourceKind::Local,
        vec![file("src/a.rs", "Rust", "rust")],
    ));
    let mut q = web_query("rust", &["wiki"]);
    q.paths = vec![".".into()];
    registry.retrieve(&q, project).unwrap();
    assert_eq!(store.document_count().unwrap(), 1);
}
