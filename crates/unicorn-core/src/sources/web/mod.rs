//! Fuentes web preseteadas.
//!
//! Cada fuente es un [`Spec`] (`web/<nombre>.rs`): su URL base, su ritmo y dos funciones, una
//! que arma las peticiones y otra que lee la respuesta como [`Hit`]. [`WebSource`] pone lo
//! común: la URL base inyectable, el cliente con su [`Policy`], la salud en el [`Store`], la
//! conversión a [`Candidate`] y el límite de candidatos.
mod arxiv;
mod brave;
mod crates;
mod ddg;
mod github;
mod hackernews;
mod npm;
mod pypi;
pub(crate) mod reader;
mod stackoverflow;
mod util;
mod wikipedia;

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, bail};

pub use reader::WebReader;

use super::net::NetError;
use super::{
    Client, KeyStore, Policy, Registry, Source, SourceClient, SourceKind, Store, TIMEOUT_GRACE,
    resolve_key,
};
use crate::config::WebConfig;
use crate::{Candidate, Origin, Query};

/// Todas las fuentes preseteadas, en el orden en que se registran.
static SPECS: [&Spec; 10] = [
    &wikipedia::SPEC,
    &stackoverflow::SPEC,
    &github::SPEC,
    &hackernews::SPEC,
    &arxiv::SPEC,
    &crates::SPEC,
    &npm::SPEC,
    &pypi::SPEC,
    &ddg::SPEC,
    &brave::SPEC,
];

/// Nombre y "para qué sirve" (en inglés, para la IA) de cada fuente preseteada.
pub fn presets() -> impl Iterator<Item = (&'static str, &'static str)> {
    SPECS.iter().map(|s| (s.name, s.purpose))
}

/// Datos de una consulta que necesitan los adaptadores.
pub(super) struct Ctx<'a> {
    /// URL base ya resuelta (sin `/` final).
    pub base: &'a str,
    pub query: &'a str,
    /// Candidatos máximos.
    pub limit: usize,
}

impl Ctx<'_> {
    /// `base` + `path` + parámetros codificados.
    pub fn url(&self, path: &str, params: &[(&str, &str)]) -> String {
        let query: Vec<String> = params
            .iter()
            .map(|(k, v)| format!("{k}={}", util::encode(v)))
            .collect();
        match query.is_empty() {
            true => format!("{}{path}", self.base),
            false => format!("{}{path}?{}", self.base, query.join("&")),
        }
    }
}

/// Resultado de una fuente, ya sin HTML.
pub(super) struct Hit {
    pub title: String,
    pub description: String,
    pub url: String,
}

impl Hit {
    /// Título y descripción pueden traer HTML o entidades: se dejan en texto plano.
    pub fn new(title: &str, description: &str, url: impl Into<String>) -> Self {
        Self {
            title: util::plain(title),
            description: util::plain(description),
            url: url.into(),
        }
    }

    fn into_candidate(self, source: &str) -> Candidate {
        let origin = Origin::Web {
            source: source.to_owned(),
            url: self.url,
        };
        Candidate::external(origin, self.title, self.description)
    }
}

/// Lo que se entendió de una respuesta.
pub(super) struct Reply {
    pub hits: Vec<Hit>,
    /// Silencio que pide el servidor antes de la próxima petición (Stack Exchange).
    pub backoff: Option<Duration>,
}

impl Reply {
    pub fn hits(hits: Vec<Hit>) -> Self {
        Self {
            hits,
            backoff: None,
        }
    }
}

/// Lee el cuerpo de una respuesta.
pub(super) type Parser = fn(&str, &Ctx) -> Result<Reply>;

/// Una petición y cómo leer su respuesta.
pub(super) struct Request {
    pub url: String,
    pub parse: Parser,
}

impl Request {
    pub fn new(url: String, parse: Parser) -> Self {
        Self { url, parse }
    }
}

/// Autenticación de una fuente que pide una key de API.
pub(super) struct Auth {
    /// Cabecera con la que viaja la key.
    pub header: &'static str,
    /// Id de la key por defecto (`[web.keys]` de `unicorn.toml` lo cambia).
    pub key_id: &'static str,
}

/// Motivo con el que queda desactivada una fuente cuya key rechaza el servidor.
const INVALID_KEY_REASON: &str = "key inválida";

/// Definición de una fuente web.
pub(super) struct Spec {
    pub name: &'static str,
    /// Para qué sirve, en inglés y en una línea (la usa la IA para elegir fuente).
    pub purpose: &'static str,
    /// URL base; `{lang}` se reemplaza por el idioma primario.
    pub base: &'static str,
    /// Intervalo mínimo entre peticiones.
    pub interval: Duration,
    /// Peticiones simultáneas.
    pub parallel: usize,
    /// Un 404 significa "sin resultados" y no un error.
    pub missing_ok: bool,
    /// Key de API que pide la fuente; sin ella no se registra.
    pub auth: Option<Auth>,
    /// Peticiones de una consulta; ninguna si no hay nada que preguntar.
    pub requests: fn(&Ctx) -> Vec<Request>,
}

/// Una fuente web lista para buscar.
pub struct WebSource {
    spec: &'static Spec,
    base: String,
    limit: usize,
    timeout: Duration,
    client: SourceClient,
    store: Arc<Store>,
}

impl WebSource {
    /// La fuente preseteada `name` con los límites e idioma de `config`.
    pub fn preset(
        name: &str,
        client: &Client,
        store: Arc<Store>,
        config: &WebConfig,
    ) -> Result<Self> {
        let Some(spec) = SPECS.iter().find(|s| s.name == name) else {
            let names: Vec<_> = SPECS.iter().map(|s| s.name).collect();
            bail!(
                "fuente web desconocida `{name}`; disponibles: {}",
                names.join(", ")
            );
        };
        let mut policy = Policy::new(&config.limits);
        policy.min_interval = spec.interval;
        policy.max_parallel = spec.parallel;
        Ok(Self {
            spec,
            base: spec.base.replace("{lang}", &language(&config.language)),
            limit: config.limits.candidates,
            timeout: config.limits.timeout + TIMEOUT_GRACE,
            client: client.source(name, policy),
            store,
        })
    }

    /// Autentica las peticiones con `key`, en la cabecera que declara la fuente. La key vive
    /// solo en memoria: no entra en la URL, la caché, la salud ni los mensajes.
    pub fn with_key(mut self, key: &str) -> Self {
        if let Some(auth) = &self.spec.auth {
            self.client = self.client.with_auth(auth.header, key);
        }
        self
    }

    /// Cambia la URL base (servidor local de los tests).
    pub fn with_base(mut self, base: impl Into<String>) -> Self {
        self.base = base.into().trim_end_matches('/').to_owned();
        self
    }

    /// Identifica la definición: si cambia la base, la salud guardada deja de valer.
    pub fn hash(&self) -> String {
        super::definition_hash(&format!("{}|{}", self.spec.name, self.base))
    }

    fn hits(&self, ctx: &Ctx) -> Result<Vec<Hit>> {
        let mut hits = vec![];
        for request in (self.spec.requests)(ctx) {
            let page = match self.client.get(&request.url) {
                Err(e) if self.spec.missing_ok && is_not_found(&e) => continue,
                page => page?,
            };
            let reply = (request.parse)(&page.text(), ctx)?;
            if let Some(wait) = reply.backoff {
                self.client.defer(wait);
            }
            hits.extend(reply.hits);
        }
        Ok(hits)
    }

    /// Anota en la salud el resultado de una búsqueda: un éxito corta la racha de timeouts
    /// y una falla de conexión la suma, y una key rechazada desactiva la fuente. Los demás
    /// fallos (formato, límite, robots) no son de la salud de la fuente.
    fn record(&self, result: &Result<Vec<Hit>>) {
        let (name, hash) = (self.spec.name, self.hash());
        let _ = match result {
            Ok(_) => self.store.record_ok(name, &hash),
            Err(e) if self.spec.auth.is_some() && is_rejected_key(e) => {
                self.store.disable(name, &hash, INVALID_KEY_REASON)
            }
            Err(e) if is_connection_failure(e) => self.store.record_timeout(name, &hash),
            Err(_) => Ok(()),
        };
    }
}

impl Source for WebSource {
    fn name(&self) -> &str {
        self.spec.name
    }

    fn kind(&self) -> SourceKind {
        SourceKind::Web
    }

    fn timeout(&self) -> Option<Duration> {
        Some(self.timeout)
    }

    fn purpose(&self) -> Option<&str> {
        Some(self.spec.purpose)
    }

    fn search(&self, q: &Query) -> Result<Vec<Candidate>> {
        let ctx = Ctx {
            base: &self.base,
            query: q.text.trim(),
            limit: self.limit,
        };
        let result = self.hits(&ctx);
        self.record(&result);
        Ok(result?
            .into_iter()
            .take(self.limit)
            .map(|hit| hit.into_candidate(self.spec.name))
            .collect())
    }
}

/// Registra las fuentes web activas de `config` (o todas las preseteadas si no se
/// configuró ninguna) salvo las que la salud del `store` dejó desactivadas. Una fuente que
/// pide key solo se registra si `keys` (o el entorno) la tiene: sin ella ni aparece.
pub fn register(
    registry: &mut Registry,
    store: Arc<Store>,
    config: &WebConfig,
    keys: &dyn KeyStore,
) -> Result<()> {
    let client = Client::new(Arc::clone(&store));
    let names: Vec<&str> = match &config.sources {
        Some(names) => names.iter().map(String::as_str).collect(),
        None => SPECS.iter().map(|s| s.name).collect(),
    };
    for name in names {
        let mut source = WebSource::preset(name, &client, Arc::clone(&store), config)?;
        if let Some(auth) = &source.spec.auth {
            let id = config.keys.get(name).map_or(auth.key_id, String::as_str);
            match resolve_key(keys, id) {
                Some(key) => source = source.with_key(&key),
                None => continue,
            }
        }
        let health = store.health(name, &source.hash())?;
        if health.disabled {
            registry.disable(SourceKind::Web, name, &health.reason);
        } else {
            registry.register(source);
        }
    }
    Ok(())
}

/// Idioma primario de una etiqueta (`es-AR` → `es`); lo que no lo parece (`C`, `POSIX`)
/// vale inglés.
fn language(tag: &str) -> String {
    let primary = tag.split(['-', '_', '.']).next().unwrap_or_default();
    match primary.len() {
        2 | 3 if primary.chars().all(|c| c.is_ascii_alphabetic()) => primary.to_ascii_lowercase(),
        _ => "en".to_owned(),
    }
}

fn net_error(e: &anyhow::Error) -> Option<&NetError> {
    e.downcast_ref::<NetError>()
}

fn is_not_found(e: &anyhow::Error) -> bool {
    matches!(net_error(e), Some(NetError::Status(404)))
}

fn is_rejected_key(e: &anyhow::Error) -> bool {
    matches!(net_error(e), Some(NetError::Status(401 | 403)))
}

fn is_connection_failure(e: &anyhow::Error) -> bool {
    matches!(net_error(e), Some(NetError::Timeout | NetError::Other(_)))
}

#[cfg(test)]
mod tests {
    use super::language;

    #[test]
    fn language_keeps_only_the_primary_subtag() {
        assert_eq!(language("es-AR"), "es");
        assert_eq!(language("en_US.UTF-8"), "en");
        assert_eq!(language("PT"), "pt");
        assert_eq!(language("C"), "en");
        assert_eq!(language("POSIX"), "en");
    }
}
