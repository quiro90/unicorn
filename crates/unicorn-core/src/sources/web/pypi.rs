//! PyPI: no tiene API de búsqueda; solo responde por nombre exacto de paquete.
use std::time::Duration;

use anyhow::Result;

use super::util::{encode, json, text_at, unknown_format};
use super::{Ctx, Hit, Reply, Request, Spec};

pub(super) static SPEC: Spec = Spec {
    name: "pypi",
    purpose: "Python package lookup on PyPI by exact package name (it has no search).",
    base: "https://pypi.org",
    interval: Duration::ZERO,
    parallel: 2,
    // un nombre que no existe es un 404: simplemente no hay resultado
    missing_ok: true,
    auth: None,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    let name = ctx.query.trim();
    // un nombre de paquete no lleva espacios: con varias palabras no hay nada que consultar
    if name.is_empty() || name.contains(char::is_whitespace) {
        return vec![];
    }
    let url = ctx.url(&format!("/pypi/{}/json", encode(name)), &[]);
    vec![Request::new(url, parse)]
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    let root = json(body)?;
    let name = text_at(&root, "info.name").ok_or_else(unknown_format)?;
    let summary = text_at(&root, "info.summary").unwrap_or("");
    let url = format!("{}/project/{}/", ctx.base, encode(name));
    Ok(Reply::hits(vec![Hit::new(name, summary, url)]))
}
