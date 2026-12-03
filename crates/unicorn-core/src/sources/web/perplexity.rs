//! Perplexity Search: búsqueda web con la API oficial (`POST /search`; pide una key en el
//! almacén seguro; el instalador puede apuntarla a la misma de la respuesta de Perplexity).
use std::time::Duration;

use anyhow::Result;

use super::util::{json_hits, text_at};
use super::{Auth, Ctx, Hit, Reply, Request, Spec};

/// Máximo de resultados por petición que se piden.
const MAX_RESULTS: usize = 20;

pub(super) static SPEC: Spec = Spec {
    name: "perplexity-search",
    purpose: "General web search via Perplexity Search API (needs your API key)",
    base: "https://api.perplexity.ai",
    interval: Duration::ZERO,
    parallel: 1,
    missing_ok: false,
    auth: Some(Auth {
        header: "Authorization",
        prefix: "Bearer ",
        key_id: "UNICORN_KEY_PERPLEXITY_SEARCH",
    }),
    api: true,
    paid: true,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    let body = serde_json::json!({
        "query": ctx.query,
        "max_results": ctx.limit.min(MAX_RESULTS),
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
            text_at(item, "snippet").unwrap_or(""),
            text_at(item, "url")?,
        ))
    })
}
