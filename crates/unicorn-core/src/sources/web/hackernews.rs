//! Hacker News: búsqueda de historias en el índice de Algolia.
use std::time::Duration;

use anyhow::Result;

use super::util::{json_hits, text_at};
use super::{Ctx, Hit, Reply, Request, Spec};

pub(super) static SPEC: Spec = Spec {
    name: "hackernews",
    purpose: "Tech community discussions and linked articles: opinions, comparisons, post-mortems and news.",
    base: "https://hn.algolia.com",
    interval: Duration::ZERO,
    parallel: 2,
    missing_ok: false,
    auth: None,
    api: true,
    paid: false,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    let url = ctx.url(
        "/api/v1/search",
        &[
            ("query", ctx.query),
            ("tags", "story"),
            ("hitsPerPage", &ctx.limit.to_string()),
        ],
    );
    vec![Request::new(url, parse)]
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    json_hits(body, "hits", ctx, |item| {
        // sin enlace externo (Ask HN, texto propio) vale la página de la discusión
        let url = text_at(item, "url").map(str::to_owned).or_else(|| {
            let id = text_at(item, "objectID")?;
            Some(format!("https://news.ycombinator.com/item?id={id}"))
        })?;
        let points = item["points"].as_u64().unwrap_or(0);
        let comments = item["num_comments"].as_u64().unwrap_or(0);
        let summary = format!("{points} points · {comments} comments");
        let description = text_at(item, "story_text").unwrap_or(&summary);
        Some(Hit::new(text_at(item, "title")?, description, url))
    })
}
