//! `unicorn apis` (oculto, lo usa el Manager): las API inteligentes y los motores de pago con
//! sus opciones de modelo y lo que eligió el usuario en `apis.toml`, y la validación de un
//! archivo antes de guardarlo. Así el Manager no repite modelos ni reglas.
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use unicorn_core::config::Config;
use unicorn_core::sources::Store;
use unicorn_core::sources::answers::PROVIDERS;
use unicorn_core::sources::apis::Apis;
use unicorn_core::sources::keyed_engines;

#[derive(clap::Args)]
pub struct ApisArgs {
    /// Valida un `apis.toml` antes de guardarlo (sale con error si algo no se reconoce).
    #[arg(long, value_name = "FILE")]
    check: Option<PathBuf>,
    /// Para reinstalar: responde true/false al validar el contenido. Un error de lectura sigue siendo un error.
    #[arg(long, requires = "check")]
    compatible: bool,
    /// Levanta la pausa de una API (al guardar otra clave).
    #[arg(long, value_name = "NAME", conflicts_with_all = ["check", "log", "log_clear", "log_trim"])]
    resume: Option<String>,
    /// Devuelve los últimos registros de búsquedas web en JSON.
    #[arg(long, conflicts_with_all = ["check", "resume", "log_clear", "log_trim"])]
    log: bool,
    /// Vacía el registro de búsquedas web.
    #[arg(long, conflicts_with_all = ["check", "resume", "log", "log_trim"])]
    log_clear: bool,
    /// Recorta el registro de búsquedas web al límite vigente de `unicorn.toml`.
    #[arg(long, conflicts_with_all = ["check", "resume", "log", "log_clear"])]
    log_trim: bool,
}

pub fn run(a: ApisArgs) -> Result<String> {
    if let Some(file) = a.check {
        let text = std::fs::read_to_string(&file).with_context(|| file.display().to_string())?;
        let valid = check(&Apis::parse(&text));
        if a.compatible {
            return Ok(valid.is_ok().to_string());
        }
        valid?;
        return Ok(String::new());
    }
    if let Some(name) = a.resume {
        if !names().any(|n| n == name) {
            bail!("unknown API `{name}`");
        }
        Store::open_default()?.resume_api(&name)?;
        return Ok(String::new());
    }
    if a.log {
        let limit = Config::load_user().unwrap_or_default().web.limits.log_limit;
        return Ok(format!(
            "{}\n",
            log_report(Store::open_default_existing()?.as_ref(), limit)?
        ));
    }
    if a.log_clear {
        if let Some(store) = Store::open_default_existing()? {
            store.clear_web_logs()?;
        }
        return Ok(String::new());
    }
    if a.log_trim {
        let limit = Config::load_user().unwrap_or_default().web.limits.log_limit;
        if let Some(store) = Store::open_default_existing()? {
            store.trim_web_logs(limit)?;
        }
        return Ok(String::new());
    }
    Ok(format!(
        "{}\n",
        report(&Apis::load(), Some(&Store::open_default()?))
    ))
}

fn log_report(store: Option<&Store>, limit: usize) -> Result<Value> {
    let entries = match store {
        Some(store) => store.web_logs(limit)?,
        None => vec![],
    };
    Ok(json!({ "limit": limit, "entries": entries }))
}

/// Las API que Unicorn conoce: las inteligentes y los motores de pago.
fn names() -> impl Iterator<Item = &'static str> {
    PROVIDERS.iter().map(|p| p.name).chain(keyed_engines())
}

/// El archivo sirve solo si se lee y todas sus entradas son válidas.
fn check(apis: &Apis) -> Result<()> {
    if let Some(reason) = apis.file_error() {
        bail!("apis.toml: {reason}");
    }
    if let Some(problem) = apis.priority_problem() {
        bail!("{problem}");
    }
    for name in names() {
        if let Some(problem) = apis.problem(name) {
            bail!("apis.toml [{name}]: {problem}");
        }
    }
    Ok(())
}

/// Una fila por API inteligente (en el orden de la cadena) y por motor de pago.
fn report(apis: &Apis, store: Option<&unicorn_core::sources::Store>) -> Value {
    let row = |name: &str, stage: &str, recommended: &str, alternative: &str| {
        let entry = apis.entry(name).cloned().unwrap_or_default();
        let (reason, expires) = store
            .and_then(|s| s.api_penalty(name).ok().flatten())
            .unwrap_or_default();
        json!({
            "pause_reason": reason,
            "pause_until": expires,
            "name": name,
            "stage": stage,
            "recommended": recommended,
            "alternative": alternative,
            "model": entry.model.unwrap_or_default(),
            "url": entry.url.unwrap_or_default(),
            "problem": apis.problem(name).unwrap_or_default(),
        })
    };
    let mut answers: Vec<_> = PROVIDERS.iter().collect();
    answers.sort_by_key(|p| apis.priority("answers", p.name));
    let mut engines: Vec<_> = keyed_engines().collect();
    engines.sort_by_key(|name| apis.priority("search", name));
    let rows: Vec<_> = answers
        .into_iter()
        .map(|p| row(p.name, "answer", p.model, p.alternative.unwrap_or_default()))
        .chain(engines.into_iter().map(|name| row(name, "search", "", "")))
        .collect();
    json!({
        "file_error": apis.file_error().unwrap_or_default(),
        "apis": rows,
        "unknown": apis.unknown(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row<'a>(report: &'a Value, name: &str) -> &'a Value {
        report["apis"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == name)
            .unwrap()
    }

    #[test]
    fn catalog_reports_custom_order_within_each_group() {
        let apis = Apis::parse("[priority]\nanswers=['gemini']\nsearch=['tavily']");
        check(&apis).unwrap();
        let catalog = report(&apis, None);
        let names: Vec<_> = catalog["apis"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "gemini",
                "brave-answers",
                "perplexity",
                "openai",
                "grok",
                "tavily",
                "brave",
                "exa",
                "perplexity-search"
            ]
        );
        assert!(check(&Apis::parse("[priority]\nsearch=['gemini']")).is_err());
    }

    #[test]
    fn without_a_file_it_lists_the_recommended_and_alternative_models() {
        let r = report(&Apis::default(), None);
        assert_eq!(r["file_error"], "");
        let openai = row(&r, "openai");
        assert_eq!(
            (
                &openai["recommended"],
                &openai["alternative"],
                &openai["model"]
            ),
            (&json!("gpt-6-luna"), &json!("gpt-6.1-terra"), &json!(""))
        );
        assert_eq!(row(&r, "grok")["alternative"], "");
        assert_eq!(row(&r, "brave")["stage"], "search");
        let names: Vec<_> = r["apis"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "brave-answers",
                "gemini",
                "perplexity",
                "openai",
                "grok",
                "brave",
                "tavily",
                "exa",
                "perplexity-search"
            ]
        );
    }

    #[test]
    fn it_shows_choices_problems_unknown_sections_and_an_unreadable_file() {
        let apis = Apis::parse(
            "[openai]\nmodel = \"gpt-6.1-terra\"\n[grok]\nmodel = \"\"\n[claude]\nmodel = \"x\"",
        );
        let r = report(&apis, None);
        assert_eq!(row(&r, "openai")["model"], "gpt-6.1-terra");
        assert!(
            row(&r, "grok")["problem"]
                .as_str()
                .unwrap()
                .contains("model")
        );
        assert_eq!(r["unknown"], json!(["claude"]));
        assert!(check(&apis).unwrap_err().to_string().contains("[grok]"));

        let broken = Apis::parse("[openai");
        assert_ne!(report(&broken, None)["file_error"], "");
        assert!(check(&broken).is_err());
        assert!(check(&Apis::parse("[openai]\nmodel = \"gpt-6.1-terra\"")).is_ok());
    }

    #[test]
    fn log_report_handles_missing_store_and_lists_entries() {
        let empty = log_report(None, 50).unwrap();
        assert_eq!(empty, json!({ "limit": 50, "entries": [] }));

        let store = Store::open(std::path::Path::new(":memory:")).unwrap();
        let row = unicorn_core::sources::WebLogEntry {
            id: 0,
            at: 1_700_000_000,
            agent: "codex".into(),
            query: "wails bindings".into(),
            url: String::new(),
            provider: "tavily".into(),
            error: String::new(),
            ms: 85,
            chars: 420,
        };
        store.record_web_log(&row, 50).unwrap();
        let report = log_report(Some(&store), 50).unwrap();
        assert_eq!(report["limit"], 50);
        let entries = report["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["provider"], "tavily");
        assert_eq!(entries[0]["agent"], "codex");
    }
}
