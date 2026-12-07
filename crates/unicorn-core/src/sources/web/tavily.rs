//! Tavily: búsqueda web con la API oficial (`POST /search`; pide una key en el almacén seguro).
//! Junta resultados de otros buscadores y los ordena para un LLM.
use std::time::Duration;

use anyhow::Result;

use super::util::{json_hits, text_at};
use super::{Auth, Ctx, Hit, Reply, Request, Spec};

/// Máximo de resultados por petición que admite la API.
const MAX_RESULTS: usize = 20;

pub(super) static SPEC: Spec = Spec {
    name: "tavily",
    purpose: "General web search via Tavily Search API (needs your API key)",
    base: "https://api.tavily.com",
    interval: Duration::ZERO,
    parallel: 1,
    missing_ok: false,
    auth: Some(Auth {
        header: "Authorization",
        prefix: "Bearer ",
        key_id: "UNICORN_KEY_TAVILY",
    }),
    api: true,
    paid: true,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    // `basic` cuesta un crédito; sin fijarlo (y sin apagar `auto_parameters`) la API puede
    // pasar sola a `advanced`, que cuesta dos.
    let body = serde_json::json!({
        "query": ctx.query,
        "max_results": ctx.limit.min(MAX_RESULTS),
        "search_depth": "basic",
        "auto_parameters": false,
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
            text_at(item, "content").unwrap_or(""),
            text_at(item, "url")?,
        ))
    })
}
