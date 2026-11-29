//! Fuentes externas desde la CLI: arma el registro que pide cada comando y las muestra
//! (`unicorn sources`, la línea `SOURCES` de `status` y las fuentes que ofrece el MCP).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
#[cfg(not(feature = "web"))]
use anyhow::bail;
use serde::Serialize;
use unicorn_core::Query;
use unicorn_core::sources::{
    self, ClientEnv, KeyStore, Opened, Registry, Source, SourceKind, SourcesConfig, Store,
};

use crate::FormatArg;

/// Tipos de fuente externa, con el nombre con el que se muestran.
const KINDS: [(SourceKind, &str); 2] = [(SourceKind::Web, "web"), (SourceKind::Mcp, "mcp")];

/// Fuentes externas que nombra la consulta (`--web` / `--mcp`).
pub fn registry(q: &Query) -> Result<Registry> {
    let start = q.paths.first().map_or(Path::new("."), PathBuf::as_path);
    build(start, !q.web.is_empty(), !q.mcp.is_empty())
}

/// Registra las fuentes web y MCP pedidas. Solo se prepara lo que se pide: una búsqueda local
/// no abre el estado de las fuentes ni lee `sources.toml`, y las configuraciones de los
/// clientes MCP solo se leen con `--mcp`. Registrar no arranca ningún servidor ni usa la red.
pub fn build(start: &Path, web: bool, mcp: bool) -> Result<Registry> {
    if !web && !mcp {
        return Ok(Registry::new());
    }
    populate(start, Arc::new(Store::open_default()?), web, mcp)
}

fn populate(start: &Path, store: Arc<Store>, web: bool, mcp: bool) -> Result<Registry> {
    let config = SourcesConfig::load(start)?;
    let keys = sources::default_store();
    let mut registry = Registry::with_store(Arc::clone(&store));
    if web {
        register_web(&mut registry, Arc::clone(&store), &config, keys.as_ref())?;
    }
    if mcp {
        sources::register_mcp(
            &mut registry,
            store,
            &config,
            &ClientEnv::from_process(),
            keys.as_ref(),
            start,
        )?;
    }
    Ok(registry)
}

#[cfg(feature = "web")]
fn register_web(
    registry: &mut Registry,
    store: Arc<Store>,
    config: &SourcesConfig,
    keys: &dyn KeyStore,
) -> Result<()> {
    sources::register_web(registry, store, config, keys)
}

/// Sin el feature `web` no hay fuentes web que registrar.
#[cfg(not(feature = "web"))]
fn register_web(
    _: &mut Registry,
    _: Arc<Store>,
    _: &SourcesConfig,
    _: &dyn KeyStore,
) -> Result<()> {
    Ok(())
}

#[cfg(feature = "web")]
pub fn open_web(url: &str) -> Result<Opened> {
    let config = SourcesConfig::load(Path::new("."))?;
    let store = Arc::new(Store::open_default()?);
    sources::WebReader::new(store, &config).read(url)
}

/// Sin el feature `web` no se lee ninguna URL.
#[cfg(not(feature = "web"))]
pub fn open_web(url: &str) -> Result<Opened> {
    bail!("no se puede leer {url}: esta compilación no incluye la característica `web`")
}

/// Una fuente activa: su nombre y para qué sirve.
#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub purpose: String,
    /// Herramientas de búsqueda y lectura (solo MCP, y solo si se conocen).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<String>,
}

impl Entry {
    fn of(source: &dyn Source) -> Self {
        Self {
            name: source.name().to_owned(),
            purpose: source.purpose().unwrap_or_default().to_owned(),
            tools: source.tools(),
        }
    }
}

/// Fuentes externas activas y sanas: lo que se le ofrece a la IA.
#[derive(Default, Serialize)]
pub struct Active {
    pub web: Vec<Entry>,
    pub mcp: Vec<Entry>,
}

impl Active {
    fn of(registry: &Registry) -> Self {
        let entries = |kind| registry.sources(kind).map(Entry::of).collect();
        Self {
            web: entries(SourceKind::Web),
            mcp: entries(SourceKind::Mcp),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.web.is_empty() && self.mcp.is_empty()
    }
}

/// Las fuentes activas del directorio actual, sin red ni arrancar servidores. Si no se pueden
/// leer (configuración inválida), no se ofrece ninguna y se avisa por stderr.
pub fn active() -> Active {
    match build(Path::new("."), true, true) {
        Ok(registry) => Active::of(&registry),
        Err(e) => {
            eprintln!("aviso: fuentes externas no disponibles: {e:#}");
            Active::default()
        }
    }
}

/// Línea `SOURCES` de `status` (`web 9 · mcp 2 (1 disabled)`), vacía si no hay fuentes.
pub fn summary(start: &Path) -> Result<String> {
    let registry = build(start, true, true)?;
    let parts: Vec<String> = KINDS
        .iter()
        .filter_map(|&(kind, label)| {
            let on = registry.sources(kind).count();
            let off = registry.disabled(kind).count();
            match (on + off, off) {
                (0, _) => None,
                (_, 0) => Some(format!("{label} {on}")),
                _ => Some(format!("{label} {on} ({off} disabled)")),
            }
        })
        .collect();
    Ok(match parts.is_empty() {
        true => String::new(),
        false => format!("SOURCES: {}\n", parts.join(" · ")),
    })
}

#[derive(clap::Args)]
pub struct SourcesArgs {
    /// Reactiva las fuentes desactivadas y prueba los servidores MCP (los arranca).
    #[arg(long)]
    refresh: bool,
    /// Vacía los documentos indexados de las fuentes externas.
    #[arg(long)]
    clear: bool,
    /// Formato de salida.
    #[arg(long, value_enum, default_value = "compact")]
    format: FormatArg,
}

/// Una fuente desactivada y su motivo.
#[derive(Serialize)]
struct Off {
    kind: &'static str,
    name: String,
    reason: String,
}

/// Lo que muestra `unicorn sources`.
#[derive(Serialize)]
struct Listing {
    local: &'static str,
    #[serde(flatten)]
    active: Active,
    disabled: Vec<Off>,
    indexed: usize,
}

/// `unicorn sources`: las fuentes que se pueden nombrar y las desactivadas con su motivo.
/// Sin `--refresh` no se arranca ningún servidor MCP: las herramientas salen del mapeo de
/// `sources.toml` o de la última prueba.
pub fn sources_cmd(a: SourcesArgs) -> Result<String> {
    let start = Path::new(".");
    let store = Arc::new(Store::open_default()?);
    if a.refresh {
        store.refresh()?;
    }
    if a.clear {
        store.clear_documents()?;
    }
    let mut registry = populate(start, Arc::clone(&store), true, true)?;
    if a.refresh {
        // la prueba puede desactivar un servidor (autenticación, no arranca): se vuelve a leer
        registry.probe(SourceKind::Mcp);
        registry = populate(start, Arc::clone(&store), true, true)?;
    }
    let disabled = KINDS.iter().flat_map(|&(kind, label)| {
        registry.disabled(kind).map(move |(name, reason)| Off {
            kind: label,
            name: name.to_owned(),
            reason: reason.to_owned(),
        })
    });
    let listing = Listing {
        local: ".",
        active: Active::of(&registry),
        disabled: disabled.collect(),
        indexed: store.document_count()?,
    };
    Ok(match a.format {
        FormatArg::Compact => render_compact(&listing),
        FormatArg::Json => serde_json::to_string(&listing)? + "\n",
    })
}

fn render_compact(listing: &Listing) -> String {
    let with_purpose = |e: &Entry| format!("{} — {}", e.name, e.purpose);
    let with_tools = |e: &Entry| match &e.tools {
        Some(tools) => format!("{} ({tools})", e.name),
        None => e.name.clone(),
    };
    let mut out = format!("LOCAL: {}\n", listing.local);
    block(&mut out, "WEB", listing.active.web.iter().map(with_purpose));
    block(&mut out, "MCP", listing.active.mcp.iter().map(with_tools));
    let off = listing.disabled.iter();
    block(
        &mut out,
        "DISABLED",
        off.map(|d| format!("{} — {}", d.name, d.reason)),
    );
    let _ = writeln!(out, "INDEXED: {} documentos", listing.indexed);
    out
}

/// `ETIQUETA: línea`, y las siguientes alineadas debajo de la primera.
fn block(out: &mut String, label: &str, lines: impl Iterator<Item = String>) {
    let indent = " ".repeat(label.len() + 2);
    for (i, line) in lines.enumerate() {
        if i == 0 {
            let _ = write!(out, "{label}: ");
        } else {
            out.push_str(&indent);
        }
        out.push_str(&line);
        out.push('\n');
    }
}
