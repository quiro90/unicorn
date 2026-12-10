//! Wikipedia: Action API `list=search`; el idioma elige el subdominio. Con un idioma que no es
//! el inglés se busca también en inglés: las consultas técnicas suelen estar en inglés aunque
//! el sistema no, y la Wikipedia local no las encuentra.
use std::time::Duration;

use anyhow::Result;

use super::util::{encode, json_hits, text_at};
use super::{Ctx, Hit, Reply, Request, Spec};

pub(super) static SPEC: Spec = Spec {
    name: "wikipedia",
    purpose: "Encyclopedic background: definitions, concepts, history, people, places and general reference.",
    base: "https://{lang}.wikipedia.org",
    interval: Duration::ZERO,
    // Wikimedia admite pocas peticiones en paralelo por cliente
    parallel: 3,
    missing_ok: false,
    auth: None,
    api: true,
    paid: false,
    requests,
};

/// Idioma que se suma al del sistema.
const ENGLISH: &str = "en";

fn requests(ctx: &Ctx) -> Vec<Request> {
    let mut requests = vec![search(ctx)];
    if ctx.language != ENGLISH {
        requests.push(search(&ctx.in_language(ENGLISH)).in_language(ENGLISH));
    }
    requests
}

fn search(ctx: &Ctx) -> Request {
    let url = ctx.url(
        "/w/api.php",
        &[
            ("action", "query"),
            ("list", "search"),
            ("srsearch", ctx.query),
            ("srlimit", &ctx.limit.to_string()),
            ("format", "json"),
            ("utf8", "1"),
        ],
    );
    Request::new(url, parse)
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    json_hits(body, "query.search", ctx, |item| {
        let title = text_at(item, "title")?;
        let page = format!("{}/wiki/{}", ctx.base, encode(&title.replace(' ', "_")));
        Some(Hit::new(
            title,
            text_at(item, "snippet").unwrap_or(""),
            page,
        ))
    })
}
