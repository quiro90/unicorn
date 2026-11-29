//! GitHub: búsqueda de repositorios e issues (sin búsqueda de código, que pide token).
use std::time::Duration;

use anyhow::Result;

use super::util::{json_hits, text_at};
use super::{Ctx, Hit, Parser, Reply, Request, Spec};

pub(super) static SPEC: Spec = Spec {
    name: "github",
    purpose: "Open-source repositories and issue threads: libraries, example projects, known bugs and workarounds. No code search.",
    base: "https://api.github.com",
    // el límite anónimo es de 10 búsquedas por minuto: se espacian y la caché amortigua
    interval: Duration::from_secs(1),
    parallel: 1,
    missing_ok: false,
    auth: None,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    // los cupos se reparten: repositorios primero, issues con el resto
    let repos = ctx.limit.div_ceil(2);
    let issues = ctx.limit - repos;
    let search = |kind: &str, q: &str, n: usize, parse: Parser| {
        let url = ctx.url(
            &format!("/search/{kind}"),
            &[("q", q), ("per_page", &n.to_string())],
        );
        Request::new(url, parse)
    };
    let mut found = vec![search("repositories", ctx.query, repos, parse_repository)];
    if issues > 0 {
        let q = format!("{} is:issue", ctx.query);
        found.push(search("issues", &q, issues, parse_issue));
    }
    found
}

fn parse_repository(body: &str, ctx: &Ctx) -> Result<Reply> {
    json_hits(body, "items", ctx, |item| {
        Some(Hit::new(
            text_at(item, "full_name")?,
            text_at(item, "description").unwrap_or(""),
            text_at(item, "html_url")?,
        ))
    })
}

fn parse_issue(body: &str, ctx: &Ctx) -> Result<Reply> {
    json_hits(body, "items", ctx, |item| {
        let repo = text_at(item, "repository_url")
            .and_then(|u| u.strip_prefix("https://api.github.com/repos/"))
            .unwrap_or("");
        let description = format!("{repo} · {}", text_at(item, "body").unwrap_or(""));
        Some(Hit::new(
            text_at(item, "title")?,
            &description,
            text_at(item, "html_url")?,
        ))
    })
}
