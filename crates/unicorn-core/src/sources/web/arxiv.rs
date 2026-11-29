//! arXiv: API de consulta, que responde en Atom.
use std::time::Duration;

use anyhow::Result;
use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::reader::Reader;

use super::util::unknown_format;
use super::{Ctx, Hit, Reply, Request, Spec};

pub(super) static SPEC: Spec = Spec {
    name: "arxiv",
    purpose: "Scientific preprints: papers and abstracts on computer science, mathematics, physics and related fields.",
    base: "https://export.arxiv.org",
    // los términos de uso piden 1 petición cada 3 segundos
    interval: Duration::from_secs(3),
    parallel: 1,
    missing_ok: false,
    auth: None,
    requests,
};

fn requests(ctx: &Ctx) -> Vec<Request> {
    let search = format!("all:{}", ctx.query);
    let url = ctx.url(
        "/api/query",
        &[
            ("search_query", &search),
            ("max_results", &ctx.limit.to_string()),
        ],
    );
    vec![Request::new(url, parse)]
}

/// Campos de un `<entry>` mientras se lee el feed.
#[derive(Default)]
struct Entry {
    id: String,
    title: String,
    summary: String,
}

fn parse(body: &str, ctx: &Ctx) -> Result<Reply> {
    let mut reader = Reader::from_str(body);
    let (mut entries, mut current, mut feed) = (vec![], None::<Entry>, false);
    loop {
        match reader.read_event().map_err(|_| unknown_format())? {
            Event::Start(tag) => match (tag.local_name().as_ref(), current.as_mut()) {
                ("feed", _) => feed = true,
                ("entry", _) => current = Some(Entry::default()),
                (name @ ("id" | "title" | "summary"), Some(entry)) => {
                    let end = tag.to_end().into_owned();
                    let raw = reader.read_text(end.name()).map_err(|_| unknown_format())?;
                    let text = unescape(&raw.xml10_content())
                        .map_err(|_| unknown_format())?
                        .into_owned();
                    match name {
                        "id" => entry.id = text,
                        "title" => entry.title = text,
                        _ => entry.summary = text,
                    }
                }
                _ => {}
            },
            Event::End(tag) if tag.local_name().as_ref() == "entry" => {
                entries.extend(current.take());
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !feed {
        return Err(unknown_format());
    }
    let hits = entries
        .iter()
        .filter(|e| !e.id.is_empty() && !e.title.is_empty())
        .take(ctx.limit)
        .map(|e| Hit::new(&e.title, &e.summary, e.id.trim()))
        .collect();
    Ok(Reply::hits(hits))
}
