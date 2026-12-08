//! `unicorn settings` (oculto, lo usa el Manager): el catálogo de lo ajustable en
//! `unicorn.toml` con sus rangos, y la validación de un archivo antes de guardarlo (el Manager lo
//! escribe al lado, lo valida y recién entonces lo pone en su lugar). Así el
//! Manager no repite rangos ni valores por defecto.
use std::path::PathBuf;

use anyhow::{Context, Result};
use unicorn_core::config::{Config, catalog};

#[derive(clap::Args)]
pub struct SettingsArgs {
    /// Valida un `unicorn.toml` de usuario antes de guardarlo (sale con error si no sirve).
    #[arg(long, value_name = "FILE")]
    check: Option<PathBuf>,
    /// Para reinstalar: responde true/false al validar el contenido. Un error de lectura sigue siendo un error.
    #[arg(long, requires = "check")]
    compatible: bool,
}

pub fn run(a: SettingsArgs) -> Result<String> {
    if let Some(file) = a.check {
        let text = std::fs::read_to_string(&file).with_context(|| file.display().to_string())?;
        let valid = check(&text);
        if a.compatible {
            return Ok(valid.is_ok().to_string());
        }
        valid?;
        return Ok(String::new());
    }
    let cfg = Config::load_user()?;
    Ok(format!("{}\n", serde_json::to_string(&catalog(&cfg))?))
}

/// El texto como archivo del usuario: mismo parseo y mismos rangos que al buscar.
fn check(text: &str) -> Result<()> {
    Config::parse(Some(text), None, None).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_accepts_values_in_range_and_rejects_the_rest() {
        assert!(check("[output]\nmax_candidates = 5\n").is_ok());
        let err = check("[output]\nmax_candidates = 0\n").unwrap_err();
        assert!(format!("{err:#}").contains("output.max_candidates must be between 1 and 30"));
        assert!(check("[output]\ntypo = 1\n").is_err());
    }
}
