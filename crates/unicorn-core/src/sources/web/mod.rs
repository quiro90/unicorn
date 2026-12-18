//! Fuentes web preseteadas.
//!
//! Cada fuente es un [`Spec`] (`web/<nombre>.rs`): su URL base, su ritmo y dos funciones, una
//! que arma las peticiones y otra que lee la respuesta como [`Hit`]. [`WebSource`] pone lo
//! común: la URL base inyectable, el cliente con su [`Policy`], la salud en el [`Store`], la
//! conversión a [`Candidate`] y el límite de candidatos.
mod brave;
mod ddg;
mod exa;
mod hackernews;
pub(crate) mod json;
mod perplexity;
pub(crate) mod reader;
mod stackoverflow;
mod tavily;
mod util;
mod wikipedia;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};

pub use reader::{WebReader, html_document};

use super::apis::Apis;
use super::keys::Auth;

use super::net::NetError;
use super::penalty::{Failure, Penalties};
use super::{
    Client, KeyStore, Policy, Registry, Source, SourceClient, SourceKind, Store, TIMEOUT_GRACE,
    WebLogContext, WebLogEntry,
};
use crate::config::WebConfig;
use crate::{Candidate, Origin, Query};

/// Todas las fuentes preseteadas, en el orden en que se registran: las gratuitas (en
/// paralelo) y las de pago, en el orden predeterminado (ver [`PaidChain`]).
/// Entre las de pago, primero las que tienen cupo gratis mensual y al final Perplexity, que
/// solo anda con saldo.
static SPECS: [&Spec; 8] = [
    &wikipedia::SPEC,
    &stackoverflow::SPEC,
    &hackernews::SPEC,
    &ddg::SPEC,
    &brave::SPEC,
    &tavily::SPEC,
    &exa::SPEC,
    &perplexity::SPEC,
];

/// Nombre de la cadena de motores de pago en el registro.
pub const PAID: &str = "search-api";

/// Nombres de las fuentes preseteadas.
pub fn presets() -> impl Iterator<Item = &'static str> {
    SPECS.iter().map(|s| s.name)
}

/// Nombres de las fuentes que piden key (las que admiten URL propia en `apis.toml`).
pub fn keyed() -> impl Iterator<Item = &'static str> {
    SPECS.iter().filter(|s| s.auth.is_some()).map(|s| s.name)
}

/// Datos de una consulta que necesitan los adaptadores.
pub(super) struct Ctx<'a> {
    /// URL base resuelta para `language` (sin `/` final).
    pub base: String,
    /// Idioma primario de la consulta (`es`, `en`).
    pub language: &'a str,
    /// URL base con `{lang}` sin resolver, para pedir en otro idioma.
    template: &'a str,
    pub query: &'a str,
    /// Candidatos máximos.
    pub limit: usize,
}

impl<'a> Ctx<'a> {
    fn new(template: &'a str, language: &'a str, query: &'a str, limit: usize) -> Self {
        Self {
            base: template.replace("{lang}", language),
            language,
            template,
            query,
            limit,
        }
    }

    /// La misma consulta en otro idioma: la base resuelta con `language`.
    pub fn in_language(&self, language: &'a str) -> Self {
        Self::new(self.template, language, self.query, self.limit)
    }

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

/// Una petición (GET, o POST con un cuerpo JSON) y cómo leer su respuesta.
pub(super) struct Request {
    pub url: String,
    pub body: Option<String>,
    pub parse: Parser,
    /// Idioma en que se lee la respuesta, si no es el de la consulta (los enlaces de la
    /// respuesta cuelgan de la base de ese idioma).
    pub language: Option<&'static str>,
}

impl Request {
    pub fn new(url: String, parse: Parser) -> Self {
        Self {
            url,
            body: None,
            parse,
            language: None,
        }
    }

    pub fn post(url: String, body: String, parse: Parser) -> Self {
        Self {
            body: Some(body),
            ..Self::new(url, parse)
        }
    }

    pub fn in_language(self, language: &'static str) -> Self {
        Self {
            language: Some(language),
            ..self
        }
    }
}

/// Motivo con el que queda desactivada una fuente que pidió un desafío anti-bot.
const BOT_CHECK_REASON: &str = "asked for a bot check";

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
    /// API oficial: no se consulta `robots.txt` (es para rastreadores; la API tiene sus reglas).
    pub api: bool,
    /// De pago: entra en la cadena que se prueba de a una ([`PaidChain`]).
    pub paid: bool,
    /// Peticiones de una consulta; ninguna si no hay nada que preguntar.
    pub requests: fn(&Ctx) -> Vec<Request>,
}

/// Una fuente web lista para buscar.
pub struct WebSource {
    spec: &'static Spec,
    /// URL base; puede llevar `{lang}`.
    base: String,
    /// Idioma primario del sistema o de `[web] language`.
    language: String,
    limit: usize,
    penalties: Penalties,
    timeout: Duration,
    client: SourceClient,
    store: Arc<Store>,
    log: WebLogContext,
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
                "unknown web source `{name}`; available: {}",
                names.join(", ")
            );
        };
        let mut policy = Policy::new(&config.limits);
        policy.min_interval = spec.interval;
        policy.max_parallel = spec.parallel;
        policy.robots = !spec.api;
        if spec.paid {
            policy.retries = 0;
        }
        Ok(Self {
            spec,
            base: spec.base.to_owned(),
            language: language(&config.language),
            limit: config.limits.candidates,
            penalties: Penalties::from(&config.limits),
            timeout: config.limits.timeout + TIMEOUT_GRACE,
            client: client.source(name, policy),
            store,
            log: WebLogContext {
                agent: String::new(),
                limit: config.limits.log_limit,
            },
        })
    }

    /// Contexto de registro web (asistente y tope de filas) para esta fuente.
    pub fn with_log(mut self, log: WebLogContext) -> Self {
        self.log = log;
        self
    }

    /// Autentica las peticiones con `key`, en la cabecera que declara la fuente. La key vive
    /// solo en memoria: no entra en la URL, la caché, la salud ni los mensajes.
    pub fn with_key(mut self, key: &str) -> Self {
        if let Some(auth) = &self.spec.auth {
            self.client = auth.apply(self.client, key);
        }
        self
    }

    /// Cambia la URL base (servidor local de los tests); puede llevar `{lang}`.
    pub fn with_base(mut self, base: impl Into<String>) -> Self {
        self.base = base.into().trim_end_matches('/').to_owned();
        self
    }

    /// Identifica la definición: si cambia la base, la salud guardada deja de valer.
    pub fn hash(&self) -> String {
        let base = self.base.replace("{lang}", &self.language);
        super::definition_hash(&format!("{}|{base}", self.spec.name))
    }

    /// Los resultados de todas las peticiones de la consulta, sin URLs repetidas. Una petición
    /// que falla no tira lo que trajeron las otras: la fuente falla solo si fallaron todas.
    fn hits(&self, ctx: &Ctx) -> Result<Vec<Hit>> {
        let mut hits: Vec<Hit> = vec![];
        let (mut answered, mut failure) = (false, None);
        for request in (self.spec.requests)(ctx) {
            let other = request.language.map(|l| ctx.in_language(l));
            match self.fetch(&request, other.as_ref().unwrap_or(ctx)) {
                Ok(found) => {
                    answered = true;
                    for hit in found {
                        if !hits.iter().any(|h| h.url == hit.url) {
                            hits.push(hit);
                        }
                    }
                }
                Err(e) => failure = Some(e),
            }
        }
        match failure {
            Some(e) if !answered => Err(e),
            _ => Ok(hits),
        }
    }

    /// Una petición y sus resultados. Un 404 es «sin resultados» si la fuente lo dice así.
    fn fetch(&self, request: &Request, ctx: &Ctx) -> Result<Vec<Hit>> {
        let page = match &request.body {
            Some(body) => self.client.post_json(&request.url, body),
            None => self.client.get(&request.url),
        };
        let page = match page {
            Err(e) if self.spec.missing_ok && is_not_found(&e) => return Ok(vec![]),
            page => page?,
        };
        let reply = (request.parse)(&page.text(), ctx).inspect_err(|_| {
            if self.spec.paid {
                self.client
                    .discard_invalid(&request.url, request.body.as_deref(), &page);
            }
        })?;
        if let Some(wait) = reply.backoff {
            self.client.defer(wait);
        }
        Ok(reply.hits)
    }

    /// Anota en la salud el resultado de una búsqueda: un éxito corta la racha de timeouts
    /// y una falla de conexión la suma. Un desafío anti-bot desactiva la fuente nativa.
    fn record(&self, result: &Result<Vec<Hit>>) {
        let (name, hash) = (self.spec.name, self.hash());
        let _ = match result {
            Ok(_) => self.store.record_ok(name, &hash),
            Err(e) if util::is_blocked(e) => self.store.disable(name, &hash, BOT_CHECK_REASON),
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
        let query = q.text.trim();
        let ctx = Ctx::new(&self.base, &self.language, query, self.limit);
        let (result, skipped_paused) = if self.spec.paid {
            if let Some((reason, until)) = self.client.paused()? {
                (
                    Err(anyhow::anyhow!(
                        "{} paused until {until}: {reason}",
                        self.spec.name
                    )),
                    true,
                )
            } else {
                let started = Instant::now();
                let res = self
                    .client
                    .api_attempt(&self.penalties, None, || self.hits(&ctx));
                let ms = started.elapsed().as_millis() as u64;
                self.log_result(query, &res, ms);
                (res, false)
            }
        } else {
            let started = Instant::now();
            let res = self.hits(&ctx);
            let ms = started.elapsed().as_millis() as u64;
            self.record(&res);
            self.log_result(query, &res, ms);
            (res, false)
        };
        let _ = skipped_paused;
        Ok(result?
            .into_iter()
            .take(self.limit)
            .map(|hit| hit.into_candidate(self.spec.name))
            .collect())
    }
}

impl WebSource {
    fn log_result(&self, query: &str, result: &Result<Vec<Hit>>, ms: u64) {
        match result {
            Ok(hits) => {
                let chars: usize = hits
                    .iter()
                    .take(self.limit)
                    .map(|h| h.title.chars().count() + h.description.chars().count())
                    .sum();
                self.log.record(
                    &self.store,
                    WebLogEntry {
                        query: query.to_owned(),
                        provider: self.spec.name.to_owned(),
                        ms,
                        chars,
                        ..Default::default()
                    },
                );
            }
            Err(err) => {
                let reason = if self.spec.paid {
                    Failure::of(err, None).code().to_owned()
                } else {
                    free_error_code(err)
                };
                self.log.record(
                    &self.store,
                    WebLogEntry {
                        query: query.to_owned(),
                        provider: self.spec.name.to_owned(),
                        error: reason,
                        ms,
                        ..Default::default()
                    },
                );
            }
        }
    }
}

/// Motivo corto y seguro de un error de motor gratuito (nunca incluye cuerpo ni cabeceras).
fn free_error_code(err: &anyhow::Error) -> String {
    if util::is_blocked(err) {
        return "blocked".to_owned();
    }
    match net_error(err) {
        Some(NetError::Timeout) => "timeout".to_owned(),
        Some(NetError::RateLimited { .. }) => "busy".to_owned(),
        Some(NetError::Status { code, .. }) => format!("http_{code}"),
        Some(NetError::Blocked { .. }) => "blocked".to_owned(),
        _ => "failed".to_owned(),
    }
}

/// Registra las fuentes web salvo las que la salud del `store` dejó desactivadas. Una fuente
/// que pide key solo se registra si `keys` (o el entorno) la tiene y `apis` no la apagó: si
/// no, ni aparece. La URL elegida en `apis` reemplaza a la oficial.
pub fn register(
    registry: &mut Registry,
    client: &Client,
    store: Arc<Store>,
    config: &WebConfig,
    keys: &dyn KeyStore,
    apis: &Apis,
) -> Result<()> {
    register_with_log(
        registry,
        client,
        store,
        config,
        keys,
        apis,
        &WebLogContext {
            agent: String::new(),
            limit: config.limits.log_limit,
        },
    )
}

/// Como [`register`], pasando el contexto de registro web (asistente y tope de filas).
pub fn register_with_log(
    registry: &mut Registry,
    client: &Client,
    store: Arc<Store>,
    config: &WebConfig,
    keys: &dyn KeyStore,
    apis: &Apis,
    log: &WebLogContext,
) -> Result<()> {
    let mut paid = vec![];
    for name in SPECS.iter().map(|s| s.name) {
        let mut source =
            WebSource::preset(name, client, Arc::clone(&store), config)?.with_log(log.clone());
        if let Some(auth) = &source.spec.auth {
            let key = apis.enabled(name).then(|| auth.key(keys)).flatten();
            match key {
                Some(key) => source = source.with_key(&key),
                None => continue,
            }
            if let Some(url) = apis.entry(name).and_then(|e| e.url.as_deref()) {
                source = source.with_base(url);
            }
        }
        if source.spec.paid {
            paid.push(source);
            continue;
        }
        let health = store.health(name, &source.hash())?;
        if health.disabled {
            registry.disable(SourceKind::Web, name, &health.reason);
        } else {
            registry.register(source);
        }
    }
    if !paid.is_empty() {
        paid.sort_by_key(|s| apis.priority("search", s.name()));
        registry.register(PaidChain(paid));
    }
    Ok(())
}

/// Los motores de pago configurados, de a uno y en orden: el primero que trae resultados
/// corta la cadena; si falla o viene vacío, el siguiente. Así nunca se gastan dos a la vez.
pub struct PaidChain(Vec<WebSource>);

impl PaidChain {
    /// Cadena con estos motores, en este orden.
    pub fn new(sources: Vec<WebSource>) -> Self {
        Self(sources)
    }
}

impl Source for PaidChain {
    fn name(&self) -> &str {
        PAID
    }

    fn kind(&self) -> SourceKind {
        SourceKind::Web
    }

    fn timeout(&self) -> Option<Duration> {
        Some(self.0.iter().filter_map(|s| s.timeout()).sum())
    }

    fn search(&self, q: &Query) -> Result<Vec<Candidate>> {
        let mut last = None;
        for source in &self.0 {
            match source.search(q) {
                Ok(found) if !found.is_empty() => return Ok(found),
                Ok(_) => {}
                Err(e) => last = Some(e),
            }
        }
        last.map_or(Ok(vec![]), Err)
    }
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
    matches!(net_error(e), Some(NetError::Status { code: 404, .. }))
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
