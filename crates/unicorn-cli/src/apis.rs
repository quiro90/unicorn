//! `unicorn apis` (oculto, lo usa el Manager): las API inteligentes y los motores de pago con
//! sus opciones de modelo y lo que eligió el usuario en `apis.toml`, y la validación de un
//! archivo antes de guardarlo. Así el Manager no repite modelos ni reglas.
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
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
    Ok(format!("{}\n", report(&Apis::load())))
}

/// El archivo sirve solo si se lee y todas sus entradas son válidas.
fn check(apis: &Apis) -> Result<()> {
    if let Some(reason) = apis.file_error() {
        bail!("apis.toml: {reason}");
    }
    let names = PROVIDERS.iter().map(|p| p.name).chain(keyed_engines());
    for name in names {
        if let Some(problem) = apis.problem(name) {
            bail!("apis.toml [{name}]: {problem}");
        }
    }
    Ok(())
}

/// Una fila por API inteligente (en el orden de la cadena) y por motor de pago.
fn report(apis: &Apis) -> Value {
    let row = |name: &str, stage: &str, recommended: &str, alternative: &str| {
        let entry = apis.entry(name).cloned().unwrap_or_default();
        json!({
            "name": name,
            "stage": stage,
            "recommended": recommended,
            "alternative": alternative,
            "model": entry.model.unwrap_or_default(),
            "url": entry.url.unwrap_or_default(),
            "problem": apis.problem(name).unwrap_or_default(),
        })
    };
    let mut rows: Vec<Value> = PROVIDERS
        .iter()
        .map(|p| row(p.name, "answer", p.model, p.alternative.unwrap_or_default()))
        .collect();
    rows.extend(keyed_engines().map(|name| row(name, "search", "", "")));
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
    fn without_a_file_it_lists_the_recommended_and_alternative_models() {
        let r = report(&Apis::default());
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
        let r = report(&apis);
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
        assert_ne!(report(&broken)["file_error"], "");
        assert!(check(&broken).is_err());
        assert!(check(&Apis::parse("[openai]\nmodel = \"gpt-6.1-terra\"")).is_ok());
    }
}
