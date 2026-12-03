//! Brave Search: búsqueda web general con la API oficial (pide una key en el almacén seguro).
use std::time::Duration;

use anyhow::Result;

use super::util::{json_hits, text_at};
use super::{Auth, Ctx, Hit, Reply, Request, Spec};

/// Máximo de resultados por petición que admite la API.
const MAX_COUNT: usize = 20;

pub(super) static SPEC: Spec = Spec {
    name: "brave",
    purpose: "General web search via Brave Search API (needs your API key)",
    base: "https://api.search.brave.com",
    // el plan gratuito admite una consulta por segundo
    interval: Duration::from_secs(1),
    parallel: 1,
    missing_ok: false,
    auth: Some(Auth {
        header: "X-Subscription-Token",
        prefix: "",
        key_id: "UNICORN_KEY_BRAVE",
    }),
    api: true,
    paid: true,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    let count = ctx.limit.min(MAX_COUNT).to_string();
    let url = ctx.url("/res/v1/web/search", &[("q", ctx.query), ("count", &count)]);
    vec![Request::new(url, parse)]
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    json_hits(body, "web.results", ctx, |item| {
        Some(Hit::new(
            text_at(item, "title")?,
            text_at(item, "description").unwrap_or(""),
            text_at(item, "url")?,
        ))
    })
}
