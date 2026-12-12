//! Proveedores cloud gratuitos para la memoria de sesiones: opcionales, apagados por defecto y
//! siempre antes que el modelo local, que queda de última opción.
//!
//! `catalog` dice qué proveedores hay y cómo se les habla; `chain` los prueba de a uno, en el orden
//! que eligió la persona. Sus claves y sus pausas son propias: no comparten nada con las API web.
mod catalog;
mod chain;

use anyhow::{Context, Result};
use serde::Serialize;

pub use catalog::{GPT_OSS, PROVIDERS, Provider};
pub use chain::{Chain, Reply, check};

use crate::config::SessionsCloud;
use crate::sources::{KeyStore, Store};

/// Fuente de las pausas de un proveedor en `sources.db`.
fn source(name: &str) -> String {
    format!("sessions:{name}")
}

pub fn provider(name: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.name == name)
}

/// Un proveedor como lo muestra el Manager.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ProviderStatus {
    pub name: &'static str,
    /// Está en la lista de activos.
    pub active: bool,
    /// Lo que le falta para usarse: `key`, `account` o nada.
    pub missing: &'static str,
    /// Además de la clave, pide una cuenta.
    pub needs_account: bool,
    /// Modelo recomendado, la alternativa (o nada) y el elegido.
    pub recommended: &'static str,
    pub alternative: &'static str,
    pub model: &'static str,
    pub pause_reason: String,
    pub pause_until: i64,
}

/// El catálogo con su estado: primero los activos, en su orden.
pub fn status(cfg: &SessionsCloud, keys: &dyn KeyStore, store: &Store) -> Vec<ProviderStatus> {
    let mut rows: Vec<_> = PROVIDERS
        .iter()
        .map(|p| {
            let (pause_reason, pause_until) = store
                .api_penalty(&source(p.name))
                .ok()
                .flatten()
                .unwrap_or_default();
            ProviderStatus {
                name: p.name,
                active: cfg.providers.iter().any(|n| n == p.name),
                missing: missing(p, cfg, keys),
                needs_account: p.needs_account(),
                recommended: p.recommended.id,
                alternative: p.alternative.as_ref().map_or("", |m| m.id),
                model: p.model(cfg).id,
                pause_reason,
                pause_until,
            }
        })
        .collect();
    rows.sort_by_key(|r| {
        let place = cfg.providers.iter().position(|n| n == r.name);
        place.unwrap_or(usize::MAX)
    });
    rows
}

fn missing(p: &Provider, cfg: &SessionsCloud, keys: &dyn KeyStore) -> &'static str {
    if p.auth.key(keys).is_none() {
        "key"
    } else if p.needs_account() && cfg.cloudflare_account.is_none() {
        "account"
    } else {
        ""
    }
}

/// Levanta la pausa de un proveedor.
pub fn resume(name: &str, store: &Store) -> Result<()> {
    let p = provider(name).with_context(|| format!("unknown provider `{name}`"))?;
    store.resume_api(&source(p.name))
}
