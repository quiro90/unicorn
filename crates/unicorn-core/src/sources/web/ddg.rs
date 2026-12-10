//! DuckDuckGo: versión HTML del buscador. Best effort: un desafío anti-bot es [`Blocked`] (la
//! fuente se apaga un rato) y cualquier otro HTML que no se entiende, `formato desconocido`.
use std::time::Duration;

use anyhow::Result;
use scraper::{CaseSensitivity, ElementRef, Html, Selector};

use super::util::{Blocked, decode, unknown_format};
use super::{Ctx, Hit, Reply, Request, Spec};

pub(super) static SPEC: Spec = Spec {
    name: "ddg",
    purpose: "General web search (best effort): documentation, blog posts and anything the other sources do not cover.",
    base: "https://html.duckduckgo.com",
    interval: Duration::from_secs(1),
    parallel: 1,
    missing_ok: false,
    auth: None,
    api: false,
    paid: false,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    vec![Request::new(ctx.url("/html/", &[("q", ctx.query)]), parse)]
}

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("selector constante válido")
}

/// URL real de un enlace de resultado: DuckDuckGo lo envuelve en `/l/?uddg=<url>`.
fn target(href: &str) -> Option<String> {
    let url = match href.split_once("uddg=") {
        Some((_, rest)) => decode(rest.split('&').next()?),
        None => href.to_owned(),
    };
    url.starts_with("http").then_some(url)
}

fn text(element: ElementRef) -> String {
    element.text().collect()
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    let page = Html::parse_document(body);
    let results: Vec<_> = page.select(&selector("div.result")).collect();
    if results.is_empty() {
        // sin resultados legítimos la página lo dice; un desafío se reconoce por su modal o su
        // formulario; cualquier otra cosa (cambio de diseño) no se entiende
        if page.select(&selector("div.no-results")).next().is_some() {
            return Ok(Reply::hits(vec![]));
        }
        let challenge = selector("[class^='anomaly-modal'], form[action*='anomaly']");
        if page.select(&challenge).next().is_some() {
            return Err(Blocked.into());
        }
        return Err(unknown_format());
    }
    let (link, snippet) = (selector("a.result__a"), selector("a.result__snippet"));
    let hits: Vec<Hit> = results
        .into_iter()
        .filter(|r| {
            !r.value()
                .has_class("result--ad", CaseSensitivity::CaseSensitive)
        })
        .filter_map(|r| {
            let a = r.select(&link).next()?;
            let url = target(a.value().attr("href")?)?;
            let description = r.select(&snippet).next().map(text).unwrap_or_default();
            Some(Hit::new(&text(a), &description, url))
        })
        .take(ctx.limit)
        .collect();
    // había resultados pero ninguno legible: el diseño cambió
    if hits.is_empty() {
        return Err(unknown_format());
    }
    Ok(Reply::hits(hits))
}
