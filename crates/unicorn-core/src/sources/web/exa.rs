//! Exa: búsqueda web por significado con la API oficial (`POST /search`; pide una key en el
//! almacén seguro). Tiene índice propio.
use std::time::Duration;

use anyhow::Result;

use super::util::{at, json_hits, text_at};
use super::{Auth, Ctx, Hit, Reply, Request, Spec};

/// El precio base cubre hasta 10 resultados; cada uno más se cobra aparte.
const MAX_RESULTS: usize = 10;

pub(super) static SPEC: Spec = Spec {
    name: "exa",
    purpose: "Semantic web search via Exa Search API (needs your API key)",
    base: "https://api.exa.ai",
    interval: Duration::ZERO,
    parallel: 1,
    missing_ok: false,
    auth: Some(Auth {
        header: "x-api-key",
        prefix: "",
        key_id: "UNICORN_KEY_EXA",
    }),
    api: true,
    paid: true,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    // `lite` es el tipo más barato y los highlights entran en el precio base: alcanzan como
    // descripción, la página la lee el lector de unicorn.
    let body = serde_json::json!({
        "query": ctx.query,
        "numResults": ctx.limit.min(MAX_RESULTS),
        "type": "lite",
        "contents": {"highlights": true},
    });
    vec![Request::post(
        ctx.url("/search", &[]),
        body.to_string(),
        parse,
    )]
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    json_hits(body, "results", ctx, |item| {
        Some(Hit::new(
            text_at(item, "title")?,
            &highlights(item),
            text_at(item, "url")?,
        ))
    })
}

/// Las frases destacadas de la página, unidas; vacío si no vinieron.
fn highlights(item: &serde_json::Value) -> String {
    at(item, "highlights")
        .and_then(|v| v.as_array())
        .map(|list| {
            let parts: Vec<&str> = list.iter().filter_map(|h| h.as_str()).collect();
            parts.join(" … ")
        })
        .unwrap_or_default()
}
