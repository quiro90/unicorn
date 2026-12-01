//! Lector genérico de páginas para `read`: baja una URL con la política de las fuentes web
//! (`robots.txt`, caché, tope de bytes) y la entrega como Markdown si era HTML.
use std::sync::Arc;

use anyhow::{Context, Result};

use super::super::extract::convert;
use super::super::{Client, Document, Opened, Policy, SourceClient, SourcesConfig, Store};
use crate::Origin;

/// Nombre de la fuente con el que se piden y se cachean las páginas.
const NAME: &str = "web";

pub struct WebReader {
    client: SourceClient,
    store: Arc<Store>,
}

impl WebReader {
    pub fn new(store: Arc<Store>, config: &SourcesConfig) -> Self {
        Self::with_client(Client::new(Arc::clone(&store)), store, config)
    }

    /// Lector con un cliente ya armado (las pruebas le dan uno con el loopback permitido).
    pub fn with_client(client: Client, store: Arc<Store>, config: &SourcesConfig) -> Self {
        let client = client.source(NAME, Policy::new(&config.limits));
        Self { client, store }
    }

    /// La página de `url` (sin fragmento). Si no es HTML (texto plano, JSON, Markdown) se
    /// entrega tal cual; si es HTML, como Markdown y vacía cuando no tiene texto que extraer.
    pub fn read(&self, url: &str) -> Result<Opened> {
        let url = url.split('#').next().unwrap_or_default();
        // las páginas de GitHub (commits, releases, issues) se leen por su API pública: el
        // HTML se arma con JS y `robots.txt` bloquea parte de él
        let fetch = github_api(url);
        let fetch_url = fetch.as_deref().unwrap_or(url);
        let page = self
            .client
            .get(fetch_url)
            .with_context(|| format!("no se pudo leer {fetch_url}"))?;
        let text = page.text();
        // la API de GitHub responde JSON en una línea: se entrega un campo por línea
        let (title, content) = match fetch.as_ref().and_then(|_| readable_json(&text)) {
            Some(json) => (None, json),
            None => convert(text, page.is_html()),
        };
        // una sola línea enorme no se puede recortar al presupuesto
        let content = wrap_long_lines(&content);
        let mut warnings = match page.truncated {
            true => vec![format!("página truncada a {} bytes", page.body.len())],
            false => vec![],
        };
        let origin = Origin::Web {
            source: NAME.to_owned(),
            url: url.to_owned(),
        };
        let document = Document {
            reference: origin.reference(),
            title,
            content,
        };
        let opened = Opened {
            origin,
            document,
            warnings: vec![],
        };
        // lo leído queda indexado para buscarlo después
        if let Err(e) = self.store.index_opened(&opened) {
            warnings.push(format!("no se pudo indexar la página: {e}"));
        }
        Ok(Opened { warnings, ..opened })
    }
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
        ["releases"] => format!("{repo}/releases?per_page=20"),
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
    let value: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    let mut out = String::new();
    json_lines(&value, "", &mut out);
    Some(out)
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
    fn long_lines_are_wrapped_at_spaces() {
        let long = "palabra ".repeat(100);
        let out = wrap_long_lines(&long);
        assert!(out.lines().count() > 1);
        assert!(out.lines().all(|l| l.chars().count() <= 300));
    }
}
