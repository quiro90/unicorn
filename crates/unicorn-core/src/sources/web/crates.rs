//! crates.io: búsqueda de paquetes de Rust.
use std::time::Duration;

use anyhow::Result;

use super::util::{json_hits, text_at};
use super::{Ctx, Hit, Reply, Request, Spec};

pub(super) static SPEC: Spec = Spec {
    name: "crates",
    purpose: "Rust packages on crates.io: find a crate by name or purpose.",
    base: "https://crates.io",
    // la política de acceso de crates.io pide como máximo 1 petición por segundo
    interval: Duration::from_secs(1),
    parallel: 1,
    missing_ok: false,
    auth: None,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    let url = ctx.url(
        "/api/v1/crates",
        &[("q", ctx.query), ("per_page", &ctx.limit.to_string())],
    );
    vec![Request::new(url, parse)]
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    json_hits(body, "crates", ctx, |item| {
        let name = text_at(item, "name")?;
        let version = text_at(item, "max_version").unwrap_or("");
        let description = text_at(item, "description").unwrap_or("");
        Some(Hit::new(
            &format!("{name} {version}"),
            description,
            format!("{}/crates/{name}", ctx.base),
        ))
    })
}
