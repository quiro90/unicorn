//! API inteligentes: una respuesta corta con citas para `unicorn web "pregunta"`.
//!
//! Solo las que el usuario configuró (con su key en el almacén seguro), de a una. El orden predeterminado es:
//! Brave Answers → Gemini → Perplexity → OpenAI → Grok. La primera con texto corta la cadena;
//! un error, un tiempo agotado o una respuesta vacía pasa a la siguiente. Formatos confirmados
//! en la documentación oficial (paso 00 de `unicorn-web`). Unicorn no corre ningún LLM: son
//! servicios de terceros que el usuario eligió.
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use serde_json::{Value, json};

use super::apis::{Apis, PERPLEXITY_EFFORTS};
use super::keys::Auth;
use super::penalty::{self, Classifier, Failure, Penalties};
use super::{Client, KeyStore, Policy, SourceClient, WebLogContext, WebLogEntry};
use crate::tokens::chars_for;

/// Tiempo máximo de una respuesta: buscan y redactan, tardan más que una búsqueda.
const TIMEOUT: Duration = Duration::from_secs(25);

/// Una API inteligente.
pub struct Provider {
    /// Nombre de su sección en `apis.toml`.
    pub name: &'static str,
    base: &'static str,
    /// Modelo recomendado: el más liviano y reciente que busca bien (en Perplexity, un nivel
    /// de `effort`).
    pub model: &'static str,
    /// La otra opción que ofrece el Manager, si la hay.
    pub alternative: Option<&'static str>,
    /// El modelo va dentro de la ruta del pedido (no admite `/`).
    pub(crate) path_model: bool,
    /// Cabecera, prefijo e id de la key.
    auth: Auth,
    /// Ruta y cuerpo del pedido.
    request: fn(&str, &str, usize) -> (String, Value),
    /// Texto y citas de la respuesta.
    parse: fn(&str) -> Result<Answer>,
    /// Lectura propia de sus errores (ver [`super::penalty`]).
    classifier: Option<Classifier>,
}

/// Las API inteligentes, en el orden en que se prueban.
pub static PROVIDERS: [Provider; 5] = [
    Provider {
        name: "brave-answers",
        base: "https://api.search.brave.com",
        model: "brave",
        alternative: None,
        path_model: false,
        auth: Auth {
            header: "x-subscription-token",
            prefix: "",
            key_id: "UNICORN_KEY_BRAVE_ANSWERS",
        },
        request: brave_request,
        parse: brave_parse,
        classifier: None,
    },
    Provider {
        name: "gemini",
        base: "https://generativelanguage.googleapis.com",
        model: "gemini-3.5-flash-lite",
        alternative: Some("gemini-3.8-flash"),
        path_model: true,
        auth: Auth {
            header: "x-goog-api-key",
            prefix: "",
            key_id: "UNICORN_KEY_GEMINI",
        },
        request: gemini_request,
        parse: gemini_parse,
        classifier: Some(penalty::google),
    },
    Provider {
        name: "perplexity",
        base: "https://api.perplexity.ai",
        model: "fast",
        alternative: Some("low"),
        path_model: false,
        auth: Auth {
            header: "Authorization",
            prefix: "Bearer ",
            key_id: "UNICORN_KEY_PERPLEXITY",
        },
        request: perplexity_request,
        parse: responses_parse,
        classifier: None,
    },
    Provider {
        name: "openai",
        base: "https://api.openai.com",
        model: "gpt-6-luna",
        alternative: Some("gpt-6.1-terra"),
        path_model: false,
        auth: Auth {
            header: "Authorization",
            prefix: "Bearer ",
            key_id: "UNICORN_KEY_OPENAI",
        },
        request: openai_request,
        parse: responses_parse,
        classifier: None,
    },
    Provider {
        name: "grok",
        base: "https://api.x.ai",
        model: "grok-4.7",
        alternative: None,
        path_model: false,
        auth: Auth {
            header: "Authorization",
            prefix: "Bearer ",
            key_id: "UNICORN_KEY_GROK",
        },
        request: grok_request,
        parse: responses_parse,
        classifier: None,
    },
];

/// Respuesta de una API: texto y citas `(título, URL)`, sin repetir URLs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// Quién respondió.
    pub provider: String,
    pub text: String,
    pub citations: Vec<(String, String)>,
}

impl Answer {
    fn cite(&mut self, title: &str, url: &str) {
        if !url.is_empty() && !self.citations.iter().any(|(_, u)| u == url) {
            self.citations
                .push((title.trim().to_owned(), url.to_owned()));
        }
    }
}

/// Instrucción para la API: corta, concreta y en el idioma de la pregunta.
fn prompt(question: &str, max_tokens: usize) -> String {
    let words = max_tokens * 3 / 4;
    format!(
        "Answer briefly and concretely (at most {words} words), in the language of the \
         question, with the key facts and their sources. Question: {question}"
    )
}

fn brave_request(q: &str, model: &str, max: usize) -> (String, Value) {
    // un solo mensaje de usuario (con system o historia responde 422); las citas solo llegan
    // en streaming
    let body = json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt(q, max)}],
        "stream": true,
        "enable_citations": true,
    });
    ("/res/v1/chat/completions".into(), body)
}

/// Streaming de chat (ver [`super::sse`]); las citas vienen como
/// `<citation>{json}</citation>` dentro del texto y el uso como `<usage>…</usage>`.
fn brave_parse(body: &str) -> Result<Answer> {
    let raw = super::read_chat(body).text;
    let mut answer = Answer::default();
    let mut text = String::new();
    let mut rest = raw.as_str();
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        let tail = &rest[start..];
        let tag = ["citation", "usage", "progress", "enum_item", "entity"]
            .into_iter()
            .find(|t| tail.starts_with(&format!("<{t}>")));
        let Some(tag) = tag else {
            text.push('<');
            rest = &tail[1..];
            continue;
        };
        let close = format!("</{tag}>");
        let Some(end) = tail.find(&close) else {
            rest = "";
            break;
        };
        let inner = &tail[tag.len() + 2..end];
        if tag == "citation"
            && let Ok(c) = serde_json::from_str::<Value>(inner)
        {
            let url = c["url"].as_str().unwrap_or_default();
            answer.cite("", url);
            if let Some(n) = answer.citations.iter().position(|(_, u)| u == url) {
                text.push_str(&format!("[{}]", n + 1));
            }
        }
        rest = &tail[end + close.len()..];
    }
    text.push_str(rest);
    answer.text = text;
    Ok(answer)
}

fn gemini_request(q: &str, model: &str, max: usize) -> (String, Value) {
    let body = json!({
        "contents": [{"parts": [{"text": prompt(q, max)}]}],
        "tools": [{"google_search": {}}],
        "generationConfig": {"maxOutputTokens": max},
    });
    (format!("/v1beta/models/{model}:generateContent"), body)
}

fn gemini_parse(body: &str) -> Result<Answer> {
    let v: Value = serde_json::from_str(body)?;
    let candidate = &v["candidates"][0];
    let mut answer = Answer::default();
    for part in candidate["content"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
    {
        answer
            .text
            .push_str(part["text"].as_str().unwrap_or_default());
    }
    for chunk in candidate["groundingMetadata"]["groundingChunks"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let web = &chunk["web"];
        answer.cite(
            web["title"].as_str().unwrap_or_default(),
            web["uri"].as_str().unwrap_or_default(),
        );
    }
    Ok(answer)
}

/// Un nivel (`fast`, `low`…) va como `effort` y Perplexity elige el modelo; cualquier otro
/// valor es un modelo propio (`openai/gpt-6-luna`).
fn perplexity_request(q: &str, model: &str, max: usize) -> (String, Value) {
    let field = match PERPLEXITY_EFFORTS.contains(&model) {
        true => "effort",
        false => "model",
    };
    let body = json!({"input": prompt(q, max), field: model});
    ("/v1/responses".into(), body)
}

fn openai_request(q: &str, model: &str, max: usize) -> (String, Value) {
    let body = json!({
        "model": model,
        "tools": [{"type": "web_search"}],
        "input": prompt(q, max),
        "max_output_tokens": max,
    });
    ("/v1/responses".into(), body)
}

fn grok_request(q: &str, model: &str, max: usize) -> (String, Value) {
    let body = json!({
        "model": model,
        "input": [{"role": "user", "content": prompt(q, max)}],
        "tools": [{"type": "web_search"}],
        "include": ["no_inline_citations"],
    });
    ("/v1/responses".into(), body)
}

/// Formato "Responses" (OpenAI, Grok, Perplexity): ítems `message` con `content[]` de tipo
/// `output_text` y anotaciones `url_citation`; Perplexity agrega un ítem `search_results` y
/// marca las citas como `[web:n]`; Grok, una lista `citations` de URLs.
fn responses_parse(body: &str) -> Result<Answer> {
    let v: Value = serde_json::from_str(body)?;
    let mut answer = Answer::default();
    for item in v["output"].as_array().into_iter().flatten() {
        match item["type"].as_str() {
            Some("message") => {
                for c in item["content"].as_array().into_iter().flatten() {
                    if c["type"] == "output_text" {
                        answer.text.push_str(c["text"].as_str().unwrap_or_default());
                        for a in c["annotations"].as_array().into_iter().flatten() {
                            if a["type"] == "url_citation" {
                                answer.cite(
                                    a["title"].as_str().unwrap_or_default(),
                                    a["url"].as_str().unwrap_or_default(),
                                );
                            }
                        }
                    }
                }
            }
            Some("search_results") => {
                for r in item["results"].as_array().into_iter().flatten() {
                    answer.cite(
                        r["title"].as_str().unwrap_or_default(),
                        r["url"].as_str().unwrap_or_default(),
                    );
                }
            }
            _ => {}
        }
    }
    for url in v["citations"].as_array().into_iter().flatten() {
        answer.cite("", url.as_str().unwrap_or_default());
    }
    // `[web:3]` → `[3]`
    static WEB_REF: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\[web:(\d+)\]").expect("regex fija"));
    answer.text = WEB_REF.replace_all(&answer.text, "[$1]").into_owned();
    Ok(answer)
}

/// Una API lista para preguntar: su key y su modelo.
pub struct AnswerClient {
    provider: &'static Provider,
    base: String,
    model: String,
    client: SourceClient,
}

impl AnswerClient {
    pub fn new(
        provider: &'static Provider,
        client: &Client,
        key: &str,
        model: Option<String>,
    ) -> Self {
        let mut policy = Policy::new(&Default::default());
        policy.robots = false;
        policy.read_timeout = TIMEOUT;
        policy.retries = 0;
        Self {
            provider,
            base: provider.base.to_owned(),
            model: model.unwrap_or_else(|| provider.model.to_owned()),
            client: provider
                .auth
                .apply(client.source(provider.name, policy), key),
        }
    }

    /// Cambia la URL base (servidor local de los tests).
    pub fn with_base(mut self, base: impl Into<String>) -> Self {
        self.base = base.into().trim_end_matches('/').to_owned();
        self
    }

    pub fn name(&self) -> &'static str {
        self.provider.name
    }

    /// Pregunta por `max_tokens` y devuelve el texto dentro de ese techo indicativo (cortado en
    /// límite de oración o línea); vacío es un error.
    pub fn ask(&self, question: &str, max_tokens: usize) -> Result<Answer> {
        let (path, body) = (self.provider.request)(question, &self.model, max_tokens);
        let url = format!("{}{path}", self.base);
        let body = body.to_string();
        let page = self.client.post_json(&url, &body)?;
        self.parse_answer(&page.text(), max_tokens)
            .inspect_err(|_| {
                self.client.discard_invalid(&url, Some(&body), &page);
            })
    }

    fn parse_answer(&self, text: &str, max_tokens: usize) -> Result<Answer> {
        let mut answer = (self.provider.parse)(text)?;
        answer.text = tidy(&answer.text, max_tokens);
        if answer.text.is_empty() {
            bail!("empty answer");
        }
        answer.provider = self.provider.name.to_owned();
        Ok(answer)
    }
}

/// Sin líneas vacías repetidas ni espacios al final, y dentro de `max_tokens` (cortado en el
/// último fin de oración o de línea que entra).
fn tidy(text: &str, max_tokens: usize) -> String {
    let mut out = String::new();
    let mut blank = false;
    for line in text.trim().lines().map(str::trim_end) {
        if line.is_empty() {
            if !blank && !out.is_empty() {
                out.push('\n');
            }
            blank = true;
            continue;
        }
        blank = false;
        out.push_str(line);
        out.push('\n');
    }
    let max = chars_for(max_tokens);
    if out.chars().count() <= max {
        return out.trim_end().to_owned();
    }
    let cut: String = out.chars().take(max).collect();
    let end = cut
        .rfind(['.', '\n'])
        .filter(|&i| i > max / 2)
        .map_or(cut.len(), |i| i + 1);
    format!("{}…", cut[..end].trim_end())
}

/// Las API configuradas (las que tienen key y no quedaron apagadas en `apis.toml`), en orden,
/// con el modelo y la URL elegidos.
pub fn configured(client: &Client, keys: &dyn KeyStore, apis: &Apis) -> Vec<AnswerClient> {
    let mut chain: Vec<_> = PROVIDERS
        .iter()
        .filter(|p| apis.enabled(p.name))
        .filter_map(|p| {
            let key = p.auth.key(keys)?;
            let entry = apis.entry(p.name);
            let answering = AnswerClient::new(p, client, &key, entry.and_then(|e| e.model.clone()));
            Some(match entry.and_then(|e| e.url.as_deref()) {
                Some(url) => answering.with_base(url),
                None => answering,
            })
        })
        .collect();
    chain.sort_by_key(|c| apis.priority("answers", c.name()));
    chain
}

/// La primera respuesta útil de la cadena, de a una API por vez; `None` si no hay ninguna
/// configurada o todas fallaron.
pub fn first_answer(chain: &[AnswerClient], question: &str, max_tokens: usize) -> Option<Answer> {
    first_answer_with_penalty(
        chain,
        question,
        max_tokens,
        &Penalties::from(&crate::config::WebLimits::default()),
    )
}

pub(crate) fn first_answer_with_penalty(
    chain: &[AnswerClient],
    question: &str,
    max_tokens: usize,
    penalties: &Penalties,
) -> Option<Answer> {
    first_answer_with_log(
        chain,
        question,
        max_tokens,
        penalties,
        &WebLogContext::default(),
    )
}

/// Como [`first_answer_with_penalty`], anotando 1 fila en `web_log` por cada proveedor
/// efectivamente consultado (omite los que ya estaban en pausa).
pub(crate) fn first_answer_with_log(
    chain: &[AnswerClient],
    question: &str,
    max_tokens: usize,
    penalties: &Penalties,
    log: &WebLogContext,
) -> Option<Answer> {
    chain.iter().find_map(|c| {
        if c.client.paused().ok().flatten().is_some() {
            return None;
        }
        let started = Instant::now();
        let result = c.client.api_attempt(penalties, c.provider.classifier, || {
            c.ask(question, max_tokens)
        });
        let ms = started.elapsed().as_millis() as u64;
        match result {
            Ok(ans) => {
                log.record(
                    c.client.store(),
                    WebLogEntry {
                        query: question.to_owned(),
                        provider: c.name().to_owned(),
                        ms,
                        chars: ans.text.chars().count(),
                        ..Default::default()
                    },
                );
                Some(ans)
            }
            Err(err) => {
                let reason = Failure::of(&err, c.provider.classifier).code();
                log.record(
                    c.client.store(),
                    WebLogEntry {
                        query: question.to_owned(),
                        provider: c.name().to_owned(),
                        error: reason.to_owned(),
                        ms,
                        ..Default::default()
                    },
                );
                None
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brave_streaming_turns_citation_tags_into_numbers() {
        let body = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Rust 1.90 shipped\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"<citation>{\\\"number\\\":1,\\\"url\\\":\\\"https://blog.rust-lang.org/1.90\\\"}</citation>\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\" in September.\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"<usage>{\\\"x\\\":1}</usage>\"}}]}\n\n",
            "data: [DONE]\n"
        );
        let a = brave_parse(body).unwrap();
        assert_eq!(a.text, "Rust 1.90 shipped[1] in September.");
        assert_eq!(
            a.citations,
            [(String::new(), "https://blog.rust-lang.org/1.90".into())]
        );
    }

    #[test]
    fn gemini_reads_parts_and_grounding_chunks() {
        let body = r#"{"candidates":[{"content":{"parts":[{"text":"Spain won "},{"text":"Euro 2024."}]},
            "groundingMetadata":{"groundingChunks":[{"web":{"uri":"https://a.dev/x","title":"a.dev"}},
            {"web":{"uri":"https://a.dev/x","title":"a.dev"}}]}}]}"#;
        let a = gemini_parse(body).unwrap();
        assert_eq!(a.text, "Spain won Euro 2024.");
        assert_eq!(a.citations, [("a.dev".into(), "https://a.dev/x".into())]);
    }

    #[test]
    fn responses_format_reads_text_annotations_and_search_results() {
        let openai = r#"{"output":[{"type":"web_search_call"},{"type":"message","content":[{"type":"output_text",
            "text":"Tokio 1.45 is the latest.","annotations":[{"type":"url_citation","url":"https://tokio.rs","title":"Tokio"}]}]}]}"#;
        let a = responses_parse(openai).unwrap();
        assert_eq!(a.text, "Tokio 1.45 is the latest.");
        assert_eq!(a.citations, [("Tokio".into(), "https://tokio.rs".into())]);

        let perplexity = r#"{"output":[{"type":"search_results","results":[{"id":1,"title":"Doc","url":"https://d.dev"}]},
            {"type":"message","content":[{"type":"output_text","text":"It is X [web:1]."}]}]}"#;
        let a = responses_parse(perplexity).unwrap();
        assert_eq!(a.text, "It is X [1].");
        assert_eq!(a.citations, [("Doc".into(), "https://d.dev".into())]);

        let grok = r#"{"output":[{"type":"message","content":[{"type":"output_text","text":"Y."}]}],
            "citations":["https://x.dev/a"]}"#;
        assert_eq!(
            responses_parse(grok).unwrap().citations[0].1,
            "https://x.dev/a"
        );
    }

    #[test]
    fn perplexity_sends_a_level_as_effort_and_anything_else_as_model() {
        let (path, body) = perplexity_request("q", "fast", 100);
        assert_eq!(path, "/v1/responses");
        assert_eq!(
            (body["effort"].as_str(), body.get("model")),
            (Some("fast"), None)
        );
        let (_, body) = perplexity_request("q", "openai/gpt-6-luna", 100);
        assert_eq!(
            (body["model"].as_str(), body.get("effort")),
            (Some("openai/gpt-6-luna"), None)
        );
    }

    #[test]
    fn the_defaults_are_the_lightest_models() {
        let model = |name: &str| PROVIDERS.iter().find(|p| p.name == name).unwrap().model;
        assert_eq!(model("openai"), "gpt-6-luna");
        assert_eq!(model("perplexity"), "fast");
        assert_eq!(model("gemini"), "gemini-3.5-flash-lite");
        assert_eq!(model("grok"), "grok-4.7");
        // el Manager ofrece como mucho una alternativa, distinta del recomendado
        assert!(PROVIDERS.iter().all(|p| p.alternative != Some(p.model)));
    }

    #[test]
    fn a_long_answer_is_cut_cleanly_at_the_indicative_ceiling() {
        let sentence = "The runtime polls each task once. ";
        let long = tidy(&sentence.repeat(400), 1500);
        let n = long.chars().count();
        assert!(n <= chars_for(1500) + 1, "{n}");
        assert!(long.ends_with(".…"), "{long}");
    }

    #[test]
    fn tidy_collapses_blank_lines_and_cuts_at_a_sentence() {
        assert_eq!(tidy("a\n\n\n\nb  \n", 100), "a\n\nb");
        let long = "First sentence here. ".repeat(40);
        let cut = tidy(&long, 20);
        assert!(cut.ends_with(".…"), "{cut}");
        assert!(cut.chars().count() <= chars_for(20) + 1);
    }

    #[test]
    fn the_prompt_asks_for_a_short_answer_in_the_question_language() {
        let p = prompt("¿qué es blink?", 1000);
        assert!(p.contains("at most 750 words") && p.contains("language of the question"));
        assert!(p.ends_with("¿qué es blink?"));
    }
}
