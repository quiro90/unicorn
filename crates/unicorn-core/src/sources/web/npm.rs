//! npm: búsqueda de paquetes en el registro.
use std::time::Duration;

use anyhow::Result;

use super::util::{encode, json_hits, text_at};
use super::{Ctx, Hit, Reply, Request, Spec};

pub(super) static SPEC: Spec = Spec {
    name: "npm",
    purpose: "JavaScript/TypeScript packages on npm: find a package by name or purpose.",
    base: "https://registry.npmjs.org",
    interval: Duration::ZERO,
    parallel: 2,
    missing_ok: false,
    auth: None,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    let url = ctx.url(
        "/-/v1/search",
        &[("text", ctx.query), ("size", &ctx.limit.to_string())],
    );
    vec![Request::new(url, parse)]
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    json_hits(body, "objects", ctx, |item| {
        let name = text_at(item, "package.name")?;
        let url = text_at(item, "package.links.npm").map_or_else(
            || format!("https://www.npmjs.com/package/{}", encode(name)),
            str::to_owned,
        );
        Some(Hit::new(
            name,
            text_at(item, "package.description").unwrap_or(""),
            url,
        ))
    })
}
