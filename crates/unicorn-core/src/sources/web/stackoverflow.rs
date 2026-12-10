//! Stack Overflow: `similar` de la API de Stack Exchange (respuesta gzip). Busca preguntas
//! parecidas a un título sin exigir todas sus palabras: `search/advanced` sí las exige y una
//! pregunta escrita como oración (o con el lenguaje, que suele ir como etiqueta) no encuentra
//! nada.
use std::time::Duration;

use anyhow::Result;

use super::util::{hits_at, json, text_at};
use super::{Ctx, Hit, Reply, Request, Spec};

pub(super) static SPEC: Spec = Spec {
    name: "stackoverflow",
    purpose: "Programming Q&A: error messages, how-to questions and library usage, with accepted answers.",
    base: "https://api.stackexchange.com",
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
        "/2.3/similar",
        &[
            ("title", ctx.query),
            ("site", "stackoverflow"),
            ("order", "desc"),
            ("sort", "relevance"),
            ("pagesize", &ctx.limit.to_string()),
        ],
    );
    vec![Request::new(url, parse)]
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    let root = json(body)?;
    let mut reply = hits_at(&root, "items", ctx, |item| {
        let tags: Vec<&str> = item["tags"]
            .as_array()?
            .iter()
            .filter_map(|t| t.as_str())
            .collect();
        let answers = item["answer_count"].as_u64().unwrap_or(0);
        let description = format!("{} · {answers} answers", tags.join(", "));
        Some(Hit::new(
            text_at(item, "title")?,
            &description,
            text_at(item, "link")?,
        ))
    })?;
    // el campo `backoff` pide silencio (en segundos) antes de la próxima petición
    reply.backoff = root["backoff"].as_u64().map(Duration::from_secs);
    Ok(reply)
}
