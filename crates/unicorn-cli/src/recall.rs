//! `unicorn recall "tema"`: lo que se habló en sesiones anteriores del proyecto, desde la
//! memoria de sesiones (sin LLM; solo lee la base). Con `--since` y `--until`, solo lo de ese
//! período; sin tema, qué se trabajó en él.
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use unicorn_core::calendar;
use unicorn_core::memory::sessions::recall::{Query, recall};
use unicorn_core::neural::{Model, embed};

#[derive(clap::Args)]
pub struct RecallArgs {
    /// Qué recordar (un tema, una decisión, una pregunta). Sin tema, hace falta un período.
    #[arg(required_unless_present_any = ["since", "until"])]
    query: Option<String>,
    /// Desde qué día, en UTC: AAAA-MM-DD o Nd/Nw hacia atrás (los nombres de `git log`).
    #[arg(long, value_name = "DAY")]
    since: Option<String>,
    /// Hasta qué día, entero, en UTC: AAAA-MM-DD o Nd/Nw hacia atrás.
    #[arg(long, value_name = "DAY")]
    until: Option<String>,
    /// Proyecto donde buscar (por defecto, el de la carpeta actual).
    #[arg(long, conflicts_with = "all")]
    project: Option<PathBuf>,
    /// Buscar en todos los proyectos.
    #[arg(long)]
    all: bool,
    /// Mostrar también lo que fue reemplazado.
    #[arg(long)]
    history: bool,
}

pub fn run(a: RecallArgs) -> Result<String> {
    if !crate::memory::sessions_config().enabled {
        return Ok("session memory is off\n".into());
    }
    let now = unicorn_core::walk::unix_now();
    // antes que nada: una fecha mal escrita se corrige sin abrir la base
    let today = calendar::day_of(now as i64);
    let (since, until) = period(a.since.as_deref(), a.until.as_deref(), today)?;
    let dir = unicorn_core::memory::dir().context("no user folder for Unicorn")?;
    let start = match a.project {
        Some(p) => p,
        None => std::env::current_dir()?,
    };
    let root = unicorn_core::stats::project_root(&start)
        .to_string_lossy()
        .to_string();
    // el CLI no conoce la sesión del agente: un día cuenta como una sesión para el interés
    let session = format!("cli-{}", now / 86_400);
    let vector = |q: &str| {
        embed(Model::Text, "", &[q.to_string()])
            .and_then(|e| e.vectors.into_iter().next().flatten())
    };
    let config = unicorn_core::config::Config::load(&start).unwrap_or_default();
    let query = Query {
        text: a.query.as_deref(),
        since,
        until,
        project: (!a.all).then_some(root.as_str()),
        history: a.history,
        session: &session,
        limits: config.recall,
        output: config.output,
    };
    Ok(recall(&dir, &query, &vector, now))
}

/// Los días de `--since` y `--until`, los dos incluidos; los errores van en inglés porque los
/// lee la IA.
fn period(
    since: Option<&str>,
    until: Option<&str>,
    today: i64,
) -> Result<(Option<i64>, Option<i64>)> {
    let day = |flag: &str, text: Option<&str>| -> Result<Option<i64>> {
        let Some(text) = text else { return Ok(None) };
        match calendar::parse_day(text, today) {
            Some(day) => Ok(Some(day)),
            None => bail!("invalid {flag} \"{text}\": expected YYYY-MM-DD or Nd/Nw, e.g. 3d"),
        }
    };
    let (since, until) = (day("--since", since)?, day("--until", until)?);
    if let (Some(s), Some(u)) = (since, until)
        && s > u
    {
        bail!("--since must not be after --until");
    }
    Ok((since, until))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_period_is_whole_days_and_errors_name_the_flag() {
        let today = calendar::parse_date("2026-12-08").unwrap();
        let date = |d: Option<i64>| d.map(calendar::date);
        let (since, until) = period(Some("3d"), Some("2026-12-08"), today).unwrap();
        assert_eq!(
            (date(since), date(until)),
            (Some("2026-12-05".into()), Some("2026-12-08".into()))
        );
        // el mismo día es un período válido
        assert!(period(Some("0d"), Some("0d"), today).is_ok());
        let err = period(Some("ayer"), None, today).unwrap_err().to_string();
        assert_eq!(
            err,
            "invalid --since \"ayer\": expected YYYY-MM-DD or Nd/Nw, e.g. 3d"
        );
        let err = period(None, Some("6h"), today).unwrap_err().to_string();
        assert!(err.starts_with("invalid --until"), "{err}");
        let err = period(Some("1d"), Some("2d"), today)
            .unwrap_err()
            .to_string();
        assert_eq!(err, "--since must not be after --until");
    }
}
