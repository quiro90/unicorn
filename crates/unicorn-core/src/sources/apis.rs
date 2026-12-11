//! `apis.toml`: el modelo y la URL que el usuario eligió para cada API inteligente y cada
//! motor de pago. Lo escribe el Manager y se puede editar a mano:
//!
//! ```toml
//! [openai]
//! model = "gpt-6.1-terra"
//! [grok]
//! model = "grok-5-mini"          # personalizado
//! url = "https://mi-proxy.dev"   # base de la API; ausente = la oficial
//! [brave]                        # motor de búsqueda: solo url
//! url = "https://mi-proxy.dev/brave"
//! ```
//!
//! Una API sin entrada usa el modelo recomendado de esta versión. Cada entrada se valida por
//! separado: una inválida apaga solo esa API, y un archivo que no se puede leer las apaga
//! todas (la búsqueda integrada sigue). Así un error a mano nunca frena el resto de Unicorn.
use std::collections::BTreeMap;
use std::path::Path;

use super::answers::PROVIDERS;
use super::web;

/// Nombre del archivo, en la carpeta de usuario de Unicorn.
pub const FILE: &str = "apis.toml";

/// Niveles de `effort` de Perplexity: con uno de estos, el modelo elegido es un nivel.
pub const PERPLEXITY_EFFORTS: [&str; 6] = ["fast", "low", "medium", "high", "xhigh", "ultra"];

/// Largo máximo de un modelo.
const MODEL_CHARS: usize = 100;

/// Lo que el usuario eligió para una API.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entry {
    pub model: Option<String>,
    /// Base de la API, sin `/` final.
    pub url: Option<String>,
}

/// `apis.toml` leído y validado.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Apis {
    priority_problems: BTreeMap<String, String>,
    priority: BTreeMap<String, Vec<String>>,
    entries: BTreeMap<String, Entry>,
    problems: BTreeMap<String, String>,
    unknown: Vec<String>,
    file_error: Option<String>,
}

impl Apis {
    /// El archivo de la carpeta de usuario; sin carpeta ni archivo, nada elegido.
    pub fn load() -> Self {
        crate::index::user_dir().map_or_else(Self::default, |dir| Self::load_from(&dir.join(FILE)))
    }

    pub fn load_from(path: &Path) -> Self {
        if !path.is_file() {
            return Self::default();
        }
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(e) => Self::unreadable(e.to_string()),
        }
    }

    pub fn parse(text: &str) -> Self {
        let table = match text.parse::<toml::Table>() {
            Ok(table) => table,
            Err(e) => return Self::unreadable(e.message().to_owned()),
        };
        let mut apis = Self::default();
        for (name, value) in table {
            if name == "priority" {
                apis.read_priority(&value);
                continue;
            }
            let Some(kind) = kind(&name) else {
                apis.unknown.push(name);
                continue;
            };
            match entry(kind, &value) {
                Ok(e) if e == Entry::default() => {}
                Ok(e) => {
                    apis.entries.insert(name, e);
                }
                Err(problem) => {
                    apis.problems.insert(name, problem);
                }
            }
        }
        apis
    }

    fn read_priority(&mut self, value: &toml::Value) {
        let Some(groups) = value.as_table() else {
            self.priority_problems
                .insert("priority".into(), "expected a table".into());
            return;
        };
        for (group, value) in groups {
            match provider_order(group, value) {
                Some(names) => {
                    self.priority.insert(group.clone(), names);
                }
                None => {
                    self.priority_problems.insert(
                        format!("priority.{group}"),
                        "expected unique provider IDs from this group".into(),
                    );
                }
            }
        }
    }

    pub fn priority_problem(&self) -> Option<String> {
        self.priority_problems
            .iter()
            .next()
            .map(|(key, problem)| format!("{key}: {problem}"))
    }

    pub fn priority(&self, group: &str, name: &str) -> usize {
        self.priority
            .get(group)
            .and_then(|names| names.iter().position(|p| p == name))
            .unwrap_or(usize::MAX)
    }

    fn unreadable(reason: String) -> Self {
        Self {
            file_error: Some(reason),
            ..Self::default()
        }
    }

    /// Lo elegido para `name`, si tiene una entrada válida.
    pub fn entry(&self, name: &str) -> Option<&Entry> {
        self.entries.get(name)
    }

    /// `name` se puede usar: el archivo se leyó y su entrada, si la hay, es válida.
    pub fn enabled(&self, name: &str) -> bool {
        self.file_error.is_none() && !self.problems.contains_key(name)
    }

    /// Por qué la entrada de `name` es inválida.
    pub fn problem(&self, name: &str) -> Option<&str> {
        self.problems.get(name).map(String::as_str)
    }

    /// Por qué no se pudo leer el archivo.
    pub fn file_error(&self) -> Option<&str> {
        self.file_error.as_deref()
    }

    /// Secciones que no son de ninguna API ni motor (se ignoran).
    pub fn unknown(&self) -> &[String] {
        &self.unknown
    }

    /// Aviso para la IA (inglés, una línea) cuando algo quedó apagado; si no, nada.
    pub fn notice(&self) -> Option<String> {
        if self.file_error.is_some() {
            return Some(format!(
                "-- {FILE} unreadable: smart answers and paid engines disabled; reset it in Unicorn Manager"
            ));
        }
        let order_notice = self
            .priority_problem()
            .map(|problem| format!("-- {FILE}: {problem}; using default priority"));
        if self.problems.is_empty() {
            return order_notice;
        }
        let names: Vec<&str> = self.problems.keys().map(String::as_str).collect();
        let what = if names.len() == 1 { "entry" } else { "entries" };
        let mut notice = format!(
            "-- {FILE}: {} disabled (invalid {what}); reset it in Unicorn Manager",
            names.join(", ")
        );
        if let Some(priority) = order_notice {
            notice.push('\n');
            notice.push_str(&priority);
        }
        Some(notice)
    }
}

fn provider_order(group: &str, value: &toml::Value) -> Option<Vec<String>> {
    let available: Vec<_> = match group {
        "answers" => PROVIDERS.iter().map(|provider| provider.name).collect(),
        "search" => web::keyed().collect(),
        _ => return None,
    };
    let mut order = Vec::new();
    for item in value.as_array()? {
        let name = item.as_str()?;
        if !available.contains(&name) || order.iter().any(|existing| existing == name) {
            return None;
        }
        order.push(name.to_owned());
    }
    Some(order)
}

/// Qué acepta cada sección.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// API inteligente: `model` y `url`. `path_model`: el modelo va en la ruta (Gemini).
    Answer { path_model: bool },
    /// Motor de pago: solo `url`.
    Engine,
}

fn kind(name: &str) -> Option<Kind> {
    if let Some(p) = PROVIDERS.iter().find(|p| p.name == name) {
        return Some(Kind::Answer {
            path_model: p.path_model,
        });
    }
    web::keyed().any(|n| n == name).then_some(Kind::Engine)
}

/// Valida una sección; el error es el motivo, corto y en inglés.
fn entry(kind: Kind, value: &toml::Value) -> Result<Entry, String> {
    let Some(table) = value.as_table() else {
        return Err("not a section".into());
    };
    let mut out = Entry::default();
    for (field, v) in table {
        let Some(text) = v.as_str() else {
            return Err(format!("{field} must be text"));
        };
        match (field.as_str(), kind) {
            ("model", Kind::Answer { path_model }) => out.model = Some(model(text, path_model)?),
            ("model", Kind::Engine) => return Err("a search engine has no model".into()),
            ("url", _) => out.url = Some(url(text)?),
            _ => return Err(format!("unknown field {field}")),
        }
    }
    Ok(out)
}

fn model(text: &str, path_model: bool) -> Result<String, String> {
    let ok_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/');
    if text.is_empty() || text.chars().count() > MODEL_CHARS || !text.chars().all(ok_char) {
        return Err(format!(
            "invalid model (1 to {MODEL_CHARS} characters: letters, digits, . _ - : /)"
        ));
    }
    // en Gemini el modelo es parte de la ruta: una `/` cambiaría el endpoint
    if path_model && text.contains('/') {
        return Err("invalid model (no / for this API)".into());
    }
    Ok(text.to_owned())
}

/// La base de una API: `https://`, o `http://` solo hacia la propia máquina (la key viaja ahí).
fn url(text: &str) -> Result<String, String> {
    let invalid = || Err("invalid url (https://, or http:// only for localhost)".to_owned());
    let (secure, rest) = match text.split_once("://") {
        Some(("https", rest)) => (true, rest),
        Some(("http", rest)) => (false, rest),
        _ => return invalid(),
    };
    if rest.contains(['?', '#']) || rest.chars().any(char::is_whitespace) {
        return invalid();
    }
    let authority = rest.split('/').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().map(|h| format!("[{h}]")),
        None => authority.split(':').next().map(str::to_owned),
    }
    .unwrap_or_default();
    if host.is_empty() || authority.contains('@') {
        return invalid();
    }
    if !secure && !matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") {
        return invalid();
    }
    Ok(text.trim_end_matches('/').to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_priority_falls_back_only_for_its_group() {
        for invalid in [
            r#"["gemini","gemini"]"#,
            r#"["tavily"]"#,
            r#"["unknown"]"#,
            "1",
        ] {
            let apis = Apis::parse(&format!(
                "[priority]\nanswers = {invalid}\nsearch = ['tavily']"
            ));
            assert!(apis.priority_problem().is_some());
            assert!(apis.enabled("gemini"));
            assert_eq!(apis.priority("answers", "gemini"), usize::MAX);
            assert_eq!(apis.priority("search", "tavily"), 0);
            assert_eq!(apis.priority("search", "brave"), usize::MAX);
        }
    }

    #[test]
    fn without_a_file_everything_is_enabled_and_nothing_is_chosen() {
        let apis = Apis::load_from(Path::new("no/existe/apis.toml"));
        assert!(apis.enabled("openai") && apis.entry("openai").is_none());
        assert_eq!(apis.notice(), None);
    }

    #[test]
    fn valid_entries_keep_model_and_url() {
        let apis = Apis::parse(
            "[openai]\nmodel = \"gpt-6.1-terra\"\n\
             [grok]\nmodel = \"grok-5-mini\"\nurl = \"https://proxy.dev/xai/\"\n\
             [brave]\nurl = \"http://localhost:8080\"\n\
             [perplexity]\nmodel = \"openai/gpt-6-luna\"\n[gemini]\n",
        );
        let openai = apis.entry("openai").unwrap();
        assert_eq!(openai.model.as_deref(), Some("gpt-6.1-terra"));
        assert_eq!(openai.url, None);
        assert_eq!(
            apis.entry("grok").unwrap().url.as_deref(),
            Some("https://proxy.dev/xai")
        );
        assert_eq!(
            apis.entry("brave").unwrap().url.as_deref(),
            Some("http://localhost:8080")
        );
        assert!(apis.entry("perplexity").is_some());
        // una sección vacía es como no tenerla
        assert!(apis.entry("gemini").is_none() && apis.enabled("gemini"));
        assert_eq!(apis.notice(), None);
    }

    #[test]
    fn an_invalid_entry_disables_only_that_api() {
        for bad in [
            "[openai]\nmodle = \"x\"",
            "[openai]\nmodel = \"\"",
            "[openai]\nmodel = \"gpt 6\"",
            "[openai]\nmodel = 6",
            "[openai]\nurl = \"http://proxy.dev\"",
            "[openai]\nurl = \"ftp://proxy.dev\"",
            "[openai]\nurl = \"https://proxy.dev/?x=1\"",
            "[openai]\nurl = \"https://user@proxy.dev\"",
            "openai = \"gpt-6-luna\"",
        ] {
            let apis = Apis::parse(&format!("{bad}\n[grok]\nmodel = \"grok-4.7\""));
            assert!(!apis.enabled("openai"), "{bad}");
            assert!(apis.problem("openai").is_some(), "{bad}");
            assert!(
                apis.enabled("grok") && apis.entry("grok").is_some(),
                "{bad}"
            );
        }
        // un motor no tiene modelo; en Gemini el modelo no lleva `/`
        for engine in ["brave", "tavily", "exa"] {
            let apis = Apis::parse(&format!("[{engine}]\nmodel = \"x\""));
            assert!(!apis.enabled(engine), "{engine}");
            let apis = Apis::parse(&format!("[{engine}]\nurl = \"https://proxy.test\""));
            assert!(
                apis.enabled(engine) && apis.unknown().is_empty(),
                "{engine}"
            );
        }
        assert!(!Apis::parse("[gemini]\nmodel = \"a/b\"").enabled("gemini"));
        let one = Apis::parse("[openai]\nmodel = \"\"").notice().unwrap();
        assert_eq!(
            one,
            "-- apis.toml: openai disabled (invalid entry); reset it in Unicorn Manager"
        );
    }

    #[test]
    fn local_http_is_allowed_and_ipv6_loopback_too() {
        for good in [
            "http://127.0.0.1:9000/v1",
            "http://[::1]:8080",
            "https://[2001:db8::1]",
        ] {
            assert!(url(good).is_ok(), "{good}");
        }
        assert!(url("http://[2001:db8::1]").is_err());
    }

    #[test]
    fn unknown_sections_are_reported_and_ignored() {
        let apis = Apis::parse("[claude]\nmodel = \"x\"\n[openai]\nmodel = \"gpt-6-luna\"");
        assert_eq!(apis.unknown(), ["claude"]);
        assert!(apis.enabled("claude") && apis.entry("openai").is_some());
        assert_eq!(apis.notice(), None);
    }

    #[test]
    fn an_unreadable_file_disables_every_api() {
        let apis = Apis::parse("[openai\nmodel = ");
        assert!(apis.file_error().is_some());
        assert!(!apis.enabled("openai") && !apis.enabled("brave"));
        assert!(apis.notice().unwrap().contains("unreadable"));
    }
}
