//! Cliente HTTP compartido por las fuentes web y `read`.
//!
//! Un único User-Agent, sin cookies; GET con la consulta (y POST JSON para las API de respuestas). Cada fuente tiene su propio
//! limitador (intervalo mínimo y paralelismo), timeouts, tope de bytes y backoff en 429;
//! se respeta `robots.txt` de cada host (se baja una vez y se cachea) y las respuestas se
//! guardan en la caché de [`Store`] con su TTL.
//!
//! Seguridad (ver `guard`): solo http(s) sin credenciales, ninguna dirección interna (ni en
//! los redirects, que se siguen a mano) y solo contenido textual.
use std::collections::HashMap;
use std::fmt;
use std::io::Read;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::Result;
use ureq::http::Uri;
use ureq::unversioned::transport::DefaultConnector;

use super::guard::{self, GuardedResolver};
use super::penalty::{Classifier, Failure, Penalties};
use super::robots::Robots;
use super::store::{Cached, Store};
use crate::config::WebLimits as Limits;
use crate::content::office;

/// URL del proyecto: el contacto que piden las APIs (Wikimedia) sin datos de la persona.
const REPOSITORY: &str = "https://github.com/quiro90/unicorn";

/// `unicorn/<versión> (+<repositorio>)`.
pub fn user_agent() -> String {
    format!("unicorn/{} (+{REPOSITORY})", env!("CARGO_PKG_VERSION"))
}

/// Fuente de las entradas de `robots.txt` en la caché.
const ROBOTS: &str = "robots.txt";
const ROBOTS_TTL: Duration = Duration::from_secs(24 * 3600);
const ROBOTS_MAX_BYTES: usize = 512 * 1024;
/// Respuestas que piden esperar y reintentar.
const RETRY_STATUS: [u16; 2] = [429, 503];
/// Respuestas que mandan a otra URL con `Location`.
const REDIRECT_STATUS: [u16; 5] = [301, 302, 303, 307, 308];
/// Saltos de redirect que se siguen antes de rendirse.
const MAX_REDIRECTS: usize = 5;
/// Motivo de un bloqueo por `robots.txt`.
const ROBOTS_REASON: &str = "robots.txt no lo permite";

/// Fallos de red que las fuentes distinguen (para la salud y el mensaje en `SOURCES`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    /// La URL no se descarga: `robots.txt` no lo permite o es una dirección interna.
    Blocked {
        url: String,
        reason: &'static str,
    },
    Timeout,
    /// 429/503 sostenido; `wait` es lo que pidió el servidor, si lo dijo.
    RateLimited {
        code: u16,
        wait: Option<Duration>,
        detail: Detail,
    },
    Status {
        code: u16,
        detail: Detail,
    },
    /// La respuesta no es texto (imagen, binario, comprimido…): es una descarga.
    NotText(String),
    Other(String),
}

/// Comienzo del cuerpo de un error: dice si fue el cupo o el límite del minuto. Puede repetir lo
/// que se envió (una pregunta, una conversación), así que nunca se muestra ni se registra.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Detail(String);

impl Detail {
    const MAX_CHARS: usize = 2048;

    pub fn new(body: &str) -> Self {
        Self(body.chars().take(Self::MAX_CHARS).collect())
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Detail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{} bytes>", self.0.len())
    }
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blocked { url, reason } => write!(f, "not downloaded {url}: {reason}"),
            Self::Timeout => f.write_str("timed out"),
            Self::RateLimited {
                wait: Some(wait), ..
            } => write!(f, "rate limited (retry in {}s)", wait.as_secs()),
            Self::RateLimited { .. } => f.write_str("rate limited"),
            Self::Status { code, .. } => write!(f, "HTTP {code}"),
            Self::NotText(mime) => write!(f, "not text ({mime})"),
            Self::Other(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for NetError {}

impl From<ureq::Error> for NetError {
    fn from(e: ureq::Error) -> Self {
        match e {
            ureq::Error::Timeout(_) => Self::Timeout,
            // el resolver con filtro devuelve su bloqueo dentro de un error de E/S
            ureq::Error::Io(io) => match io.get_ref().and_then(|e| e.downcast_ref::<Self>()) {
                Some(blocked) => blocked.clone(),
                None => Self::Other(io.to_string()),
            },
            e => Self::Other(e.to_string()),
        }
    }
}

impl From<std::io::Error> for NetError {
    fn from(e: std::io::Error) -> Self {
        if e.kind() == std::io::ErrorKind::TimedOut {
            Self::Timeout
        } else {
            Self::Other(e.to_string())
        }
    }
}

/// Reglas de cortesía y de tamaño de una fuente.
#[derive(Debug, Clone)]
pub struct Policy {
    /// Intervalo mínimo entre el inicio de dos peticiones.
    pub min_interval: Duration,
    /// Peticiones simultáneas.
    pub max_parallel: usize,
    pub connect_timeout: Duration,
    /// Lo que puede tardar el servidor en empezar a responder; `None`: solo vale el total.
    pub response_timeout: Option<Duration>,
    /// Tiempo total de una petición, cuerpo incluido.
    pub read_timeout: Duration,
    /// Bytes máximos del cuerpo; el resto se descarta y se marca `truncated`.
    pub max_bytes: usize,
    /// Espera inicial ante 429/503 sin `Retry-After` (se duplica en cada reintento).
    pub backoff: Duration,
    /// Si la espera pedida supera esto, se informa `RateLimited` sin esperar.
    pub max_wait: Duration,
    pub retries: u32,
    /// Vigencia de la caché; cero la desactiva.
    pub cache_ttl: Duration,
    /// Consultar `robots.txt` antes de pedir. Las API oficiales (Wikipedia, Stack Exchange,
    /// Brave…) tienen sus propias reglas de uso y no lo piden: `robots.txt` es para rastreadores.
    pub robots: bool,
}

impl Policy {
    /// Política base con los límites de `[web.limits]` de `unicorn.toml` (5 s y 1 MB por defecto).
    pub fn new(limits: &Limits) -> Self {
        Self {
            min_interval: Duration::ZERO,
            max_parallel: 4,
            connect_timeout: Duration::from_secs(3).min(limits.timeout),
            response_timeout: None,
            read_timeout: limits.timeout,
            max_bytes: limits.page_bytes,
            backoff: Duration::from_secs(5),
            max_wait: Duration::from_secs(30),
            retries: 2,
            cache_ttl: Duration::from_secs(3600),
            robots: true,
        }
    }
}

/// Respuesta de una petición.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub body: Vec<u8>,
    /// El cuerpo se cortó en `max_bytes`.
    pub truncated: bool,
    /// Salió de la caché: no hubo petición.
    pub cached: bool,
    /// Tipo MIME declarado (en minúsculas y sin parámetros), si el servidor lo informó.
    pub content_type: Option<String>,
}

impl Page {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// El servidor declaró HTML (`text/html` o `application/xhtml+xml`).
    pub fn is_html(&self) -> bool {
        matches!(
            self.content_type.as_deref(),
            Some("text/html" | "application/xhtml+xml")
        )
    }
}

/// Intervalo mínimo y paralelismo máximo de una fuente.
struct Limiter {
    min_interval: Duration,
    max_parallel: usize,
    state: Mutex<LimiterState>,
    freed: Condvar,
}

struct LimiterState {
    active: usize,
    /// Instante más temprano para iniciar la próxima petición.
    next: Instant,
}

/// Cupo en uso: se libera al soltarlo.
struct Permit<'a>(&'a Limiter);

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.lock().active -= 1;
        self.0.freed.notify_one();
    }
}

impl Limiter {
    fn new(policy: &Policy) -> Self {
        Self {
            min_interval: policy.min_interval,
            max_parallel: policy.max_parallel.max(1),
            state: Mutex::new(LimiterState {
                active: 0,
                next: Instant::now(),
            }),
            freed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, LimiterState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Bloquea hasta que hay cupo y pasó el intervalo mínimo.
    fn acquire(&self) -> Permit<'_> {
        let mut state = self.lock();
        loop {
            let now = Instant::now();
            if state.active >= self.max_parallel {
                state = self.freed.wait(state).unwrap_or_else(|e| e.into_inner());
            } else if now < state.next {
                let wait = state.next - now;
                state = self
                    .freed
                    .wait_timeout(state, wait)
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            } else {
                state.active += 1;
                state.next = now + self.min_interval;
                return Permit(self);
            }
        }
    }

    /// Nada se pide antes de `wait` (backoff).
    fn defer(&self, wait: Duration) {
        let mut state = self.lock();
        state.next = state.next.max(Instant::now() + wait);
    }
}

struct Shared {
    agent: ureq::Agent,
    store: Arc<Store>,
    limiters: Mutex<HashMap<String, Arc<Limiter>>>,
}

/// Cliente HTTP; se clona barato y se comparte entre fuentes.
#[derive(Clone)]
pub struct Client(Arc<Shared>);

impl Client {
    /// Cliente que nunca llega a direcciones internas. Con la feature `test-loopback` (solo
    /// la activan las pruebas de la CLI) deja pasar 127.0.0.1 para hablar con servidores de
    /// prueba.
    pub fn new(store: Arc<Store>) -> Self {
        Self::with_loopback(store, cfg!(feature = "test-loopback"))
    }

    /// Como [`Client::new`], con el loopback permitido o no de forma explícita. Es la
    /// excepción de las pruebas: el resto de las direcciones internas sigue bloqueado.
    pub fn with_loopback(store: Arc<Store>, allow_loopback: bool) -> Self {
        let config = ureq::Agent::config_builder()
            .user_agent(user_agent())
            .http_status_as_error(false)
            // los redirects se siguen a mano, verificando cada salto
            .max_redirects(0)
            // un proxy resolvería su propio host y no el destino: se ignora el del entorno
            .proxy(None)
            .build();
        let resolver = GuardedResolver::new(allow_loopback);
        let agent = ureq::Agent::with_parts(config, DefaultConnector::default(), resolver);
        Self(Arc::new(Shared {
            agent,
            store,
            limiters: Mutex::new(HashMap::new()),
        }))
    }

    /// Cliente de la fuente `name`. Pedir el mismo nombre otra vez comparte su limitador.
    pub fn source(&self, name: &str, policy: Policy) -> SourceClient {
        let limiter = self
            .0
            .limiters
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(name.to_owned())
            .or_insert_with(|| Arc::new(Limiter::new(&policy)))
            .clone();
        SourceClient {
            client: self.clone(),
            name: name.to_owned(),
            policy,
            limiter,
            auth: None,
        }
    }
}

/// Cliente HTTP de una fuente, con su política y su limitador.
pub struct SourceClient {
    client: Client,
    name: String,
    policy: Policy,
    limiter: Arc<Limiter>,
    /// Cabecera de autenticación (nombre y valor): solo vive en memoria, nunca entra en la
    /// URL ni, por lo tanto, en la clave de la caché.
    auth: Option<(&'static str, String)>,
}

/// Respuesta cruda de una petición, antes de decidir qué hacer con su estado.
struct Raw {
    status: u16,
    retry_after: Option<Duration>,
    page: Page,
}

fn request_key(url: &str, body: Option<&str>) -> String {
    match body {
        Some(body) => format!(
            "{url}#{:032x}",
            xxhash_rust::xxh3::xxh3_128(body.as_bytes())
        ),
        None => url.to_owned(),
    }
}

impl SourceClient {
    /// Acceso al almacén compartido de esta fuente (caché, pausas y registro web).
    pub(crate) fn store(&self) -> &Store {
        &self.client.0.store
    }

    /// Un contenido inválido no debe renovar la pausa al volver a intentar la misma consulta.
    pub(super) fn discard_invalid(&self, url: &str, body: Option<&str>, page: &Page) {
        let _ =
            self.client
                .0
                .store
                .discard_response(&self.name, &request_key(url, body), &page.body);
    }

    /// La pausa vigente de esta API: motivo y vencimiento.
    pub(crate) fn paused(&self) -> Result<Option<(String, i64)>> {
        self.client.0.store.api_penalty(&self.name)
    }

    /// Deja esta API en pausa lo que corresponda a `failure`.
    pub(crate) fn pause(&self, failure: Failure, penalties: &Penalties) -> Result<()> {
        let duration = penalties.duration(failure);
        crate::dev_log!(
            net,
            api_paused {
                source: self.name,
                reason: failure.code(),
                secs: duration.as_secs(),
            }
        );
        self.client
            .0
            .store
            .pause_api(&self.name, failure.code(), duration)
    }

    /// Levanta la pausa de esta API.
    pub(crate) fn resume(&self) -> Result<()> {
        self.client.0.store.resume_api(&self.name)
    }

    /// Un pedido a una API con pausas: en pausa no se pide; si falla, queda en pausa.
    pub(super) fn api_attempt<T>(
        &self,
        penalties: &Penalties,
        classifier: Option<Classifier>,
        request: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        if let Some((reason, until)) = self.paused()? {
            anyhow::bail!("{} paused until {until}: {reason}", self.name);
        }
        let result = request();
        if let Err(error) = &result {
            self.pause(Failure::of(error, classifier), penalties)?;
        }
        result
    }

    /// Autentica las peticiones de esta fuente con la cabecera `name: value`. Solo se envía
    /// al origen pedido: ni a los redirects ni a `robots.txt`.
    pub fn with_auth(mut self, name: &'static str, value: &str) -> Self {
        self.auth = Some((name, value.to_owned()));
        self
    }

    /// GET de `url`: caché, `robots.txt`, limitador y backoff. Los fallos de red son
    /// [`NetError`] (recuperables con `downcast_ref`).
    pub fn get(&self, url: &str) -> Result<Page> {
        self.fetch(url, None)
    }

    /// POST de `url` con un cuerpo JSON: caché (por URL y cuerpo), limitador y backoff, sin
    /// seguir redirects. El cuerpo no debe llevar secretos (va a la clave de la caché): la
    /// autenticación viaja en la cabecera de [`with_auth`](Self::with_auth).
    pub fn post_json(&self, url: &str, body: &str) -> Result<Page> {
        self.fetch(url, Some(body))
    }

    /// Una página de esta fuente; el único punto que registra los pedidos (`dev-log`). Los
    /// encabezados no se registran: llevan la clave.
    fn fetch(&self, url: &str, body: Option<&str>) -> Result<Page> {
        let watch = crate::devlog::Stopwatch::start();
        let fetched = self.fetch_page(url, body);
        let page = fetched.as_ref().ok();
        crate::dev_log!(
            net,
            fetch {
                source: self.name,
                method: if body.is_some() { "POST" } else { "GET" },
                url,
                ms: watch.ms(),
                cached: page.map(|p| p.cached),
                bytes: page.map(|p| p.body.len()),
                truncated: page.map(|p| p.truncated),
                error: crate::devlog::error(&fetched),
            }
        );
        fetched
    }

    fn fetch_page(&self, url: &str, body: Option<&str>) -> Result<Page> {
        let shared = &self.client.0;
        let caching = !self.policy.cache_ttl.is_zero();
        let key = request_key(url, body);
        // la caché es una ayuda: si no se puede leer o escribir (solo lectura, sandbox) se sigue sin ella
        if caching && let Some(hit) = shared.store.cache_get(&self.name, &key).ok().flatten() {
            crate::stats::note_cache(1, 0);
            return Ok(Page {
                body: hit.body,
                truncated: hit.truncated,
                cached: true,
                content_type: hit.content_type,
            });
        }
        let uri = parse_url(url)?;
        if self.policy.robots {
            self.ensure_allowed(&uri)?;
        }

        let mut page = self.request(url, body, self.policy.max_bytes)?;
        if caching {
            crate::stats::note_cache(0, 1);
            // el cuerpo (hasta `max_bytes`) pasa a la caché y vuelve, sin copiarlo
            let value = Cached {
                body: std::mem::take(&mut page.body),
                truncated: page.truncated,
                content_type: page.content_type.clone(),
            };
            let _ = shared
                .store
                .cache_put(&self.name, &key, &value, self.policy.cache_ttl);
            page.body = value.body;
        }
        Ok(page)
    }

    /// Falla con [`NetError::Blocked`] si el `robots.txt` del origen de `uri` no la permite.
    fn ensure_allowed(&self, uri: &Uri) -> Result<()> {
        let origin = origin_of(uri)?;
        let path = uri.path_and_query().map_or("/", |p| p.as_str());
        if self.robots(&origin)?.allows(path) {
            return Ok(());
        }
        Err(NetError::Blocked {
            url: uri.to_string(),
            reason: ROBOTS_REASON,
        }
        .into())
    }

    /// Pide a esta fuente que no haga peticiones durante `wait` (campo `backoff` de Stack
    /// Exchange, por ejemplo).
    pub fn defer(&self, wait: Duration) {
        self.limiter.defer(wait);
    }

    /// `robots.txt` del origen: de la caché o recién bajado.
    fn robots(&self, origin: &str) -> Result<Robots> {
        let store = &self.client.0.store;
        let text = match store.cache_get(ROBOTS, origin).ok().flatten() {
            Some(hit) => String::from_utf8_lossy(&hit.body).into_owned(),
            None => {
                let text = self.fetch_robots(origin)?;
                let value = Cached {
                    body: text.clone().into_bytes(),
                    truncated: false,
                    content_type: None,
                };
                let _ = store.cache_put(ROBOTS, origin, &value, ROBOTS_TTL);
                text
            }
        };
        Ok(Robots::parse(&text, "unicorn"))
    }

    /// Texto de `robots.txt`; sin archivo (4xx) no hay restricciones. Si no se puede
    /// comprobar (red o 5xx), la descarga se rechaza.
    fn fetch_robots(&self, origin: &str) -> Result<String> {
        let url = format!("{origin}/robots.txt");
        match self.send(&url, None, ROBOTS_MAX_BYTES, false) {
            Ok(raw) if raw.status < 300 => Ok(raw.page.text()),
            Ok(raw) if raw.status < 500 => Ok(String::new()),
            Ok(raw) => {
                Err(NetError::Other(format!("cannot check {url}: HTTP {}", raw.status)).into())
            }
            // un destino bloqueado se informa tal cual, no como un robots.txt ilegible
            Err(blocked @ NetError::Blocked { .. }) => Err(blocked.into()),
            Err(e) => Err(NetError::Other(format!("cannot check {url}: {e}")).into()),
        }
    }

    /// Una petición bajo el limitador, con reintentos y espera en 429/503.
    fn request(&self, url: &str, body: Option<&str>, max_bytes: usize) -> Result<Page> {
        let mut backoff = self.policy.backoff;
        for attempt in 0..=self.policy.retries {
            let raw = self.send(url, body, max_bytes, true)?;
            match raw.status {
                code if RETRY_STATUS.contains(&code) => {
                    let wait = raw.retry_after.unwrap_or(backoff);
                    if attempt == self.policy.retries || wait > self.policy.max_wait {
                        return Err(NetError::RateLimited {
                            code,
                            wait: raw.retry_after,
                            detail: Detail::new(&raw.page.text()),
                        }
                        .into());
                    }
                    crate::dev_log!(
                        net,
                        retry {
                            source: self.name,
                            url,
                            status: code,
                            attempt,
                            wait_ms: wait.as_millis() as u64,
                        }
                    );
                    self.limiter.defer(wait);
                    backoff *= 2;
                }
                200..400 => return raw.page.ensure_textual(url),
                code => {
                    let detail = Detail::new(&raw.page.text());
                    return Err(NetError::Status { code, detail }.into());
                }
            }
        }
        unreachable!("el último intento devuelve siempre")
    }

    /// Una petición, siguiendo a mano los redirects (cada salto se verifica de nuevo) y sin
    /// interpretar el estado final. `page` es una página pedida: respeta `robots.txt` y lleva
    /// la autenticación solo en la primera petición; el propio `robots.txt` no es una página.
    fn send(
        &self,
        url: &str,
        body: Option<&str>,
        max_bytes: usize,
        page: bool,
    ) -> Result<Raw, NetError> {
        let mut uri = parse_url(url)?;
        for hop in 0..=MAX_REDIRECTS {
            let auth = self.auth.as_ref().filter(|_| page && hop == 0);
            let response = self.call(&uri, auth, body)?;
            let status = response.status().as_u16();
            if !REDIRECT_STATUS.contains(&status) {
                return Ok(read_raw(response, max_bytes)?);
            }
            // un POST no se repite en otro destino
            if body.is_some() {
                return Err(NetError::Status {
                    code: status,
                    detail: Detail::default(),
                });
            }
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| NetError::Other(format!("redirect without a target from {uri}")))?;
            uri = guard::join(&uri, location)?;
            // el destino puede ser de otro origen: se respeta su `robots.txt` (el de la
            // URL inicial ya se comprobó) salvo al bajar el propio `robots.txt`
            if page && self.policy.robots {
                self.ensure_allowed(&uri)
                    .map_err(|e| match e.downcast::<NetError>() {
                        Ok(net) => net,
                        Err(other) => NetError::Other(other.to_string()),
                    })?;
            }
        }
        Err(NetError::Other(format!(
            "too many redirects (more than {MAX_REDIRECTS})"
        )))
    }

    /// Un GET (o un POST con `body`) bajo el limitador. El esquema y las credenciales se
    /// validan en cada salto; la dirección, al resolver el host.
    fn call(
        &self,
        uri: &Uri,
        auth: Option<&(&'static str, String)>,
        body: Option<&str>,
    ) -> Result<ureq::http::Response<ureq::Body>, NetError> {
        guard::check_url(uri)?;
        let _permit = self.limiter.acquire();
        let agent = &self.client.0.agent;
        let (connect, global) = (
            Some(self.policy.connect_timeout),
            Some(self.policy.read_timeout),
        );
        Ok(match body {
            None => {
                let mut request = agent.get(uri);
                if let Some((name, value)) = auth {
                    request = request.header(*name, value.as_str());
                }
                request
                    .config()
                    .timeout_connect(connect)
                    .timeout_global(global)
                    .build()
                    .call()?
            }
            Some(body) => {
                let mut request = agent.post(uri).header("content-type", "application/json");
                if let Some((name, value)) = auth {
                    request = request.header(*name, value.as_str());
                }
                request
                    .config()
                    .timeout_connect(connect)
                    .timeout_recv_response(self.policy.response_timeout)
                    .timeout_global(global)
                    .build()
                    .send(body)?
            }
        })
    }
}

/// El proveedor puede indicar segundos o una fecha HTTP en GMT.
fn retry_delay(value: &str) -> Option<Duration> {
    let value = value.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    let fields: Vec<_> = value.split_ascii_whitespace().collect();
    let [_, day, month, year, clock, "GMT"] = fields.as_slice() else {
        return None;
    };
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let month = months.iter().position(|m| m == month)? + 1;
    let date = crate::calendar::parse_date(&format!("{year}-{month:02}-{day}"))?;
    let mut parts = clock.split(':');
    let hours: u8 = parts.next()?.parse().ok()?;
    let minutes: u8 = parts.next()?.parse().ok()?;
    let seconds: u8 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || hours > 23 || minutes > 59 || seconds > 59 {
        return None;
    }
    let expiry = date * crate::calendar::DAY_SECS
        + i64::from(hours) * 3600
        + i64::from(minutes) * 60
        + i64::from(seconds);
    Some(Duration::from_secs(
        (expiry - crate::walk::unix_now() as i64).max(0) as u64,
    ))
}

/// Estado, `Retry-After` y cuerpo (con tope) de una respuesta.
fn read_raw(response: ureq::http::Response<ureq::Body>, max_bytes: usize) -> std::io::Result<Raw> {
    let status = response.status().as_u16();
    let header = |name| response.headers().get(name).and_then(|v| v.to_str().ok());
    let retry_after = header("retry-after").and_then(retry_delay);
    let declared = header("content-type").map(str::to_owned);
    let content_type = declared.as_deref().map(|v| {
        let mime = v.split(';').next().unwrap_or_default();
        mime.trim().to_ascii_lowercase()
    });

    let mut body = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(max_bytes as u64 + 1)
        .read_to_end(&mut body)?;
    let truncated = body.len() > max_bytes;
    body.truncate(max_bytes);
    let body = to_utf8(body, declared.as_deref(), content_type.as_deref());
    Ok(Raw {
        status,
        retry_after,
        page: Page {
            body,
            truncated,
            cached: false,
            content_type,
        },
    })
}

/// Texto en otra codificación (Latin-1, Windows-1252, Shift_JIS…) pasado a UTF-8 al leerlo:
/// así todo lo demás (caché incluida) trabaja con UTF-8. La codificación sale del
/// `Content-Type` o, en HTML, del `<meta charset>` del comienzo; sin ninguna, se deja tal cual.
/// Lo que no es texto (una descarga) no se toca.
pub(crate) fn to_utf8(body: Vec<u8>, content_type: Option<&str>, mime: Option<&str>) -> Vec<u8> {
    // un documento de Office (`…openxmlformats…`) dice `xml` en el tipo, pero es un zip
    let textual = mime.is_none_or(|m| {
        office::Kind::from_mime(m).is_none()
            && (m.starts_with("text/")
                || m.contains("xml")
                || m.contains("json")
                || m.contains("html"))
    });
    if !textual {
        return body;
    }
    let label = content_type
        .and_then(charset_param)
        .or_else(|| meta_charset(&body[..body.len().min(META_SNIFF)]));
    let encoding = encoding_rs::Encoding::for_bom(&body)
        .map(|(e, _)| e)
        .or_else(|| label.and_then(|l| encoding_rs::Encoding::for_label(l.as_bytes())));
    match encoding {
        Some(e) if e != encoding_rs::UTF_8 => e.decode(&body).0.into_owned().into_bytes(),
        _ => body,
    }
}

/// Bytes del comienzo donde se busca el `<meta charset>` (los navegadores miran 1024).
const META_SNIFF: usize = 2048;

/// `charset=x` de un `Content-Type`.
fn charset_param(content_type: &str) -> Option<String> {
    content_type.split(';').skip(1).find_map(|p| {
        let (k, v) = p.split_once('=')?;
        (k.trim().eq_ignore_ascii_case("charset"))
            .then(|| v.trim().trim_matches(['"', '\'']).to_owned())
    })
}

/// `<meta charset="x">` o `<meta http-equiv="Content-Type" content="…; charset=x">`.
fn meta_charset(head: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    let at = text.find("charset=")? + "charset=".len();
    let value: String = text[at..]
        .trim_start_matches(['"', '\''])
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
        .collect();
    (!value.is_empty()).then_some(value)
}

impl Page {
    /// Rechaza lo que no es texto; sin `Content-Type` se acepta. Un documento de Office u ODF
    /// también pasa: el lector lo convierte a Markdown.
    fn ensure_textual(self, url: &str) -> Result<Self> {
        let document = office::Kind::of_response(self.content_type.as_deref(), url).is_some();
        match self.content_type.as_deref() {
            Some(mime) if !document && !guard::is_textual(mime) => {
                Err(NetError::NotText(mime.to_owned()).into())
            }
            _ => Ok(self),
        }
    }
}

fn parse_url(url: &str) -> Result<Uri, NetError> {
    let uri: Uri = url
        .parse()
        .map_err(|e| NetError::Other(format!("invalid URL `{url}`: {e}")))?;
    guard::check_url(&uri)?;
    Ok(uri)
}

/// `esquema://host[:puerto]` de una URL ya validada.
fn origin_of(uri: &Uri) -> Result<String, NetError> {
    let scheme = guard::check_url(uri)?;
    let authority = uri.authority().map_or("", |a| a.as_str());
    Ok(format!("{scheme}://{authority}"))
}

#[cfg(test)]
mod charset_tests {
    use super::to_utf8;

    #[test]
    fn other_encodings_become_utf8() {
        // "canción" en Windows-1252, declarado en el header
        let latin = b"canci\xf3n".to_vec();
        let out = to_utf8(
            latin.clone(),
            Some("text/html; charset=windows-1252"),
            Some("text/html"),
        );
        assert_eq!(String::from_utf8(out).unwrap(), "canción");
        // declarado en el <meta> de la página
        let mut page = b"<html><head><meta charset=\"iso-8859-1\"></head><body>".to_vec();
        page.extend_from_slice(&latin);
        let out = String::from_utf8(to_utf8(page, Some("text/html"), Some("text/html"))).unwrap();
        assert!(out.ends_with("canción"), "{out}");
        // UTF-8 o sin declarar: tal cual; una descarga no se toca
        let utf8 = "canción".as_bytes().to_vec();
        assert_eq!(
            to_utf8(
                utf8.clone(),
                Some("text/plain; charset=utf-8"),
                Some("text/plain")
            ),
            utf8
        );
        assert_eq!(to_utf8(latin.clone(), None, Some("application/zip")), latin);
    }
}
