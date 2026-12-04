//! Lector genérico de páginas para `web URL`: baja una URL con la política de las fuentes web
//! (`robots.txt`, caché, tope de bytes) y la entrega como Markdown si era HTML.
use std::sync::Arc;

use anyhow::{Context, Result};

use crate::config::WebConfig;
use crate::sources::extract::{Extracted, convert};
use crate::sources::{Client, Document, Policy, SourceClient, Store};

/// Nombre de la fuente con el que se piden y se cachean las páginas.
const NAME: &str = "web";

pub struct WebReader {
    client: SourceClient,
    /// Para las API oficiales que reemplazan a una página (Stack Exchange): sin `robots.txt`.
    api: SourceClient,
}

impl WebReader {
    pub fn new(store: Arc<Store>, config: &WebConfig) -> Self {
        Self::with_client(Client::new(store), config)
    }

    /// Lector con un cliente ya armado (las pruebas le dan uno con el loopback permitido).
    pub fn with_client(client: Client, config: &WebConfig) -> Self {
        let api = {
            let mut policy = Policy::new(&config.limits);
            policy.robots = false;
            client.source(API_NAME, policy)
        };
        let client = client.source(NAME, Policy::new(&config.limits));
        Self { client, api }
    }

    /// La página de `url` (sin fragmento). Si no es HTML (texto plano, JSON, Markdown) se
    /// entrega tal cual; si es HTML, como Markdown y vacía cuando no tiene texto que extraer.
    pub fn read(&self, url: &str) -> Result<Document> {
        let url = url.split('#').next().unwrap_or_default();
        // Stack Overflow y los sitios de Stack Exchange rechazan a los clientes que no son un
        // navegador (403): la pregunta y sus mejores respuestas salen de la API oficial
        if let Some((site, id)) = stack_exchange(url) {
            return self.read_stack_exchange(url, site, id);
        }
        // las páginas de GitHub (commits, releases, issues) se leen por su API pública: el
        // HTML se arma con JS y `robots.txt` bloquea parte de él
        let fetch = github_api(url);
        let fetch_url = fetch.as_deref().unwrap_or(url);
        let page = self
            .client
            .get(fetch_url)
            .with_context(|| format!("no se pudo leer {fetch_url}"))?;
        let text = page.text();
        // JSON (APIs): se entrega un campo por línea
        let json = (!page.is_html()).then(|| readable_json(&text)).flatten();
        let is_json = json.is_some();
        let extracted = match json {
            Some(json) => Extracted {
                markdown: json,
                ..Default::default()
            },
            None => convert(text, page.is_html()),
        };
        let warnings = match page.truncated {
            true => vec![format!("página truncada a {} bytes", page.body.len())],
            false => vec![],
        };
        Ok(document(url, extracted, is_json, warnings))
    }
}

/// Una página HTML ya descargada (o guardada en disco) como documento, igual que `read`.
pub fn html_document(url: &str, html: String) -> Document {
    document(url, convert(html, true), false, vec![])
}

fn document(url: &str, extracted: Extracted, json: bool, warnings: Vec<String>) -> Document {
    // una sola línea enorme no se puede recortar al presupuesto
    let content = wrap_long_lines(&extracted.markdown);
    let mut links: Vec<(String, String)> = vec![];
    for (text, href) in extracted.links {
        if let Some(abs) = absolute_url(url, &href)
            && abs != url
            && !links.iter().any(|(_, u)| *u == abs)
        {
            links.push((text, abs));
        }
    }
    Document {
        url: url.to_owned(),
        title: extracted.title,
        content,
        warnings,
        images: extracted.images,
        links,
        json,
        anchors: extracted.anchors,
    }
}

impl WebReader {
    /// Pregunta y hasta [`SE_ANSWERS`] respuestas (por votos) como una página HTML.
    fn read_stack_exchange(&self, url: &str, site: &str, id: &str) -> Result<Document> {
        let base = "https://api.stackexchange.com/2.3/questions";
        let get = |api: String| -> Result<serde_json::Value> {
            let page = self
                .api
                .get(&api)
                .with_context(|| format!("no se pudo leer {url}"))?;
            Ok(serde_json::from_slice(&page.body)?)
        };
        let question = get(format!("{base}/{id}?site={site}&filter=withbody"))?;
        let q = question["items"]
            .get(0)
            .with_context(|| format!("no se pudo leer {url}: la pregunta no existe"))?;
        let answers = get(format!(
            "{base}/{id}/answers?site={site}&sort=votes&order=desc&pagesize={SE_ANSWERS}&filter=withbody"
        ))?;
        let text = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
        let title = crate::sources::web::util::plain(&text(q, "title"));
        let mut html = format!("<h1>{title}</h1>{}", text(q, "body"));
        for a in answers["items"].as_array().into_iter().flatten() {
            let accepted = if a["is_accepted"].as_bool() == Some(true) {
                ", accepted"
            } else {
                ""
            };
            html.push_str(&format!(
                "<h2>Answer ({} votes{accepted})</h2>{}",
                a["score"].as_i64().unwrap_or(0),
                text(a, "body")
            ));
        }
        let extracted = convert(html, true);
        Ok(Document {
            url: url.to_owned(),
            title: Some(title),
            content: wrap_long_lines(&extracted.markdown),
            warnings: vec![],
            images: extracted.images,
            links: vec![],
            json: false,
            anchors: extracted.anchors,
        })
    }
}

/// Respuestas de Stack Exchange que se leen con la pregunta.
const SE_ANSWERS: usize = 3;
/// Nombre con el que se piden y se cachean las API que reemplazan a una página.
const API_NAME: &str = "web-api";

/// Sitio de la API y número de pregunta de una URL de Stack Overflow o de Stack Exchange
/// (`https://stackoverflow.com/questions/123/titulo`).
fn stack_exchange(url: &str) -> Option<(&str, &str)> {
    let rest = url.split_once("://")?.1;
    let (host, path) = rest.split_once('/')?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    let site = match host {
        "stackoverflow.com" => "stackoverflow",
        "superuser.com" => "superuser",
        "serverfault.com" => "serverfault",
        "askubuntu.com" => "askubuntu",
        h => h.strip_suffix(".stackexchange.com")?,
    };
    let mut parts = path.split('/');
    let id = match (parts.next()?, parts.next()?) {
        ("questions" | "q", id) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => id,
        _ => return None,
    };
    Some((site, id))
}

/// `href` como URL absoluta (sin fragmento) respecto de `base`; `None` si no es http(s).
pub fn absolute_url(base: &str, href: &str) -> Option<String> {
    let href = href.split('#').next().unwrap_or_default();
    if href.is_empty() || href.starts_with("javascript:") || href.starts_with("mailto:") {
        return None;
    }
    if href.starts_with("http://") || href.starts_with("https://") {
        return Some(href.to_owned());
    }
    let (scheme, rest) = base.split_once("://")?;
    let host_end = rest.find('/').unwrap_or(rest.len());
    let origin = format!("{scheme}://{}", &rest[..host_end]);
    if let Some(path) = href.strip_prefix("//") {
        return Some(format!("{scheme}://{path}"));
    }
    if href.starts_with('/') {
        return Some(format!("{origin}{href}"));
    }
    let path = rest[host_end..].split(['?', '#']).next().unwrap_or("/");
    let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for seg in href.split('/') {
        match seg {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    Some(format!("{origin}/{}", parts.join("/")))
}

/// URL de la API pública de GitHub equivalente a una página de `github.com/{dueño}/{repo}`.
fn github_api(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("http://github.com/"))?;
    let parts: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
    let repo = format!(
        "https://api.github.com/repos/{}/{}",
        parts.first()?,
        parts.get(1)?
    );
    Some(match parts.get(2..)? {
        ["commits"] => format!("{repo}/commits?per_page=10"),
        ["commits", branch @ ..] => format!("{repo}/commits?sha={}&per_page=10", branch.join("/")),
        ["commit", sha] => format!("{repo}/commits/{sha}"),
        ["releases"] => format!("{repo}/releases?per_page=10"),
        ["releases", "latest"] => format!("{repo}/releases/latest"),
        ["releases", "tag", tag] => format!("{repo}/releases/tags/{tag}"),
        ["tags"] => format!("{repo}/tags?per_page=20"),
        ["issues", n] | ["pull", n] => format!("{repo}/issues/{n}"),
        [] => repo,
        _ => return None,
    })
}

/// JSON como texto legible: una línea `clave: valor` por campo, sin las URLs de la API ni
/// los identificadores internos; `None` si no es JSON.
fn readable_json(text: &str) -> Option<String> {
    let trimmed = text.trim_start();
    if !trimmed.starts_with(['{', '[']) {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(trimmed)
        .ok()
        .or_else(|| serde_json::from_str(&complete_prefix(trimmed)?).ok())?;
    let mut out = String::new();
    json_lines(&value, "", &mut out);
    Some(out)
}

/// Un arreglo JSON cortado por el tope de bytes, hasta su último elemento completo y cerrado.
fn complete_prefix(text: &str) -> Option<String> {
    if !text.starts_with('[') {
        return None;
    }
    let (mut depth, mut in_str, mut escaped) = (0i32, false, false);
    let mut last_end = None;
    for (i, c) in text.char_indices() {
        if in_str {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '[' | '{' => depth += 1,
            ']' | '}' => {
                depth -= 1;
                if depth == 1 {
                    last_end = Some(i + c.len_utf8());
                }
            }
            _ => {}
        }
    }
    last_end.map(|end| format!("{}]", &text[..end]))
}

fn json_lines(value: &serde_json::Value, prefix: &str, out: &mut String) {
    use serde_json::Value;
    let noise = |k: &str| {
        k == "url"
            || k.ends_with("_url")
            || k == "node_id"
            || k == "gravatar_id"
            || k == "id"
            || k == "verification"
            || k == "signature"
            || k == "payload"
            || k == "site_admin"
            || k == "user_view_type"
            || k == "tree"
            || k == "parents"
            || k == "comment_count"
            || k == "reactions"
    };
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                if noise(k) || v.is_null() {
                    continue;
                }
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                json_lines(v, &key, out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                if prefix.is_empty() {
                    // listas de la raíz (commits, releases): un bloque por elemento
                    out.push_str(&format!("## [{}]\n", i + 1));
                    json_lines(v, "", out);
                } else {
                    json_lines(v, &format!("{prefix}[{i}]"), out);
                }
            }
        }
        Value::String(s) if s.contains('\n') => {
            out.push_str(&format!("{prefix}:\n{s}\n"));
        }
        Value::String(s) => out.push_str(&format!("{prefix}: {s}\n")),
        other => out.push_str(&format!("{prefix}: {other}\n")),
    }
}

/// Parte las líneas de más de `WRAP` caracteres en los espacios: una sola línea enorme
/// no se puede recortar al presupuesto y la lectura quedaría vacía.
fn wrap_long_lines(text: &str) -> String {
    const WRAP: usize = 300;
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let mut current = String::new();
        for word in line.split(' ') {
            if !current.is_empty() && current.chars().count() + word.chars().count() >= WRAP {
                out.push_str(&current);
                out.push('\n');
                current.clear();
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        out.push_str(&current);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_exchange_questions_map_to_the_api() {
        assert_eq!(
            stack_exchange("https://stackoverflow.com/questions/70552754/how-can-i"),
            Some(("stackoverflow", "70552754"))
        );
        assert_eq!(
            stack_exchange("https://unix.stackexchange.com/q/42"),
            Some(("unix", "42"))
        );
        assert_eq!(stack_exchange("https://stackoverflow.com/tags/rust"), None);
        assert_eq!(stack_exchange("https://example.com/questions/1"), None);
    }

    #[test]
    fn github_pages_map_to_the_public_api() {
        let api = |u: &str| github_api(u).unwrap_or_default();
        assert_eq!(
            api("https://github.com/o/r/commits/master"),
            "https://api.github.com/repos/o/r/commits?sha=master&per_page=10"
        );
        assert_eq!(
            api("https://github.com/o/r/releases/tag/v1.1.0"),
            "https://api.github.com/repos/o/r/releases/tags/v1.1.0"
        );
        assert_eq!(
            api("https://github.com/o/r/pull/7"),
            "https://api.github.com/repos/o/r/issues/7"
        );
        assert!(github_api("https://github.com/o/r/blob/main/a.rs").is_none());
        assert!(github_api("https://example.com/o/r").is_none());
    }

    #[test]
    fn json_becomes_one_field_per_line_without_api_urls() {
        let text = r#"[{"sha":"abc","url":"https://api","commit":{"author":{"name":"Ana","date":"2026-11-30"},"message":"fix"}}]"#;
        let out = readable_json(text).unwrap();
        assert!(
            out.starts_with("## [1]\n") && out.contains("\nsha: abc\n"),
            "{out}"
        );
        assert!(out.contains("commit.author.name: Ana\n"));
        assert!(!out.contains("https://api"));
        assert!(readable_json("<html>").is_none());
    }

    #[test]
    fn a_cut_json_array_keeps_its_complete_items() {
        let cut = r#"[{"tag_name":"b2","body":"a \"q\" }"},{"tag_name":"b1","bo"#;
        let out = readable_json(cut).unwrap();
        assert!(out.contains("tag_name: b2") && !out.contains("b1"), "{out}");
    }

    #[test]
    fn links_become_absolute() {
        let base = "https://docs.rs/serde/latest/serde/de/index.html";
        assert_eq!(
            absolute_url(base, "../ser/trait.Serialize.html").unwrap(),
            "https://docs.rs/serde/latest/serde/ser/trait.Serialize.html"
        );
        assert_eq!(
            absolute_url(base, "/about").unwrap(),
            "https://docs.rs/about"
        );
        assert_eq!(
            absolute_url(base, "https://x.dev/a#b").unwrap(),
            "https://x.dev/a"
        );
        assert!(absolute_url(base, "#top").is_none());
    }

    #[test]
    fn long_lines_are_wrapped_at_spaces() {
        let long = "palabra ".repeat(100);
        let out = wrap_long_lines(&long);
        assert!(out.lines().count() > 1);
        assert!(out.lines().all(|l| l.chars().count() <= 300));
    }
}
