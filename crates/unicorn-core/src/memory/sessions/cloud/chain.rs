//! La cascada: un bloque se le pide al primer proveedor que pueda atenderlo y, si falla, al
//! siguiente. De a uno y sin reintentos: reintentar es pasar al que sigue.
//!
//! Descansar no es fallar: un proveedor que espera su cupo por minuto se saltea sin castigo. Si
//! ninguno respondió pero uno vuelve enseguida, se lo espera: cuesta menos que cargar el modelo
//! local.
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use super::{Provider, source};
use crate::config::SessionsCloud;
use crate::memory::sessions::llm::chat_body;
use crate::memory::sessions::pipeline::MAX_TOKENS;
use crate::sources::{Client, Failure, KeyStore, Penalties, Policy, SourceClient, read_chat};
use crate::tokens::tokens_for;

/// Lo que se espera a un proveedor que descansa, como mucho, por bloque.
const MAX_REST: Duration = Duration::from_secs(90);
/// Una respuesta que ya empezó tiene esto en total.
const MAX_REPLY: Duration = Duration::from_secs(120);
/// Tope del cuerpo: el streaming repite mucho JSON por pedacito de texto.
const MAX_BYTES: usize = 8 << 20;

/// Texto fijo de «Probar conexión»: nunca una conversación.
const CHECK_PROMPT: &str = "Reply with one word.";
const CHECK_INPUT: &str = "Say ok.";

/// Una respuesta y quién la dio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub provider: &'static str,
    pub text: String,
}

/// Los proveedores activos, en orden, con sus pausas.
pub struct Chain<'a> {
    links: Vec<Link>,
    penalties: Penalties,
    /// Tiempo monótono y espera, inyectados para probar sin esperar.
    clock: &'a dyn Fn() -> Duration,
    sleep: &'a dyn Fn(Duration),
}

impl<'a> Chain<'a> {
    /// Los activos de `cfg` que tienen clave (y cuenta, si la piden).
    pub fn new(
        cfg: &SessionsCloud,
        client: &Client,
        keys: &dyn KeyStore,
        clock: &'a dyn Fn() -> Duration,
        sleep: &'a dyn Fn(Duration),
    ) -> Self {
        let links = cfg
            .providers
            .iter()
            .filter_map(|name| Link::new(super::provider(name)?, cfg, client, keys))
            .collect();
        Self {
            links,
            penalties: Penalties::new(cfg.penalty_minutes, cfg.quota_hours),
            clock,
            sleep,
        }
    }

    /// La respuesta del primero que pueda; `None` si ninguno pudo.
    pub fn ask(&mut self, system: &str, user: &str) -> Option<Reply> {
        self.links.iter_mut().for_each(|l| l.failed = false);
        let mut waited = Duration::ZERO;
        loop {
            let reply = self
                .links
                .iter_mut()
                .find_map(|l| l.ask(system, user, &self.penalties, self.clock));
            if reply.is_some() {
                return reply;
            }
            // los que no fallaron en esta vuelta solo descansan
            let now = (self.clock)();
            let back = self
                .links
                .iter()
                .filter(|l| !l.failed)
                .map(|l| l.rest_until.saturating_sub(now))
                .filter(|rest| !rest.is_zero())
                .min()?;
            waited += back;
            if waited > MAX_REST {
                return None;
            }
            (self.sleep)(back);
        }
    }

    /// Cambia la dirección de un proveedor (servidor local de las pruebas).
    #[cfg(test)]
    fn with_base(mut self, name: &str, base: &str) -> Self {
        for link in self.links.iter_mut().filter(|l| l.provider.name == name) {
            link.url = format!("{base}/chat/completions");
        }
        self
    }
}

/// «Probar conexión»: un pedido fijo al proveedor `name`. Si anda, levanta su pausa; si falla no
/// lo castiga: el motivo se le muestra a la persona.
pub fn check(
    name: &str,
    cfg: &SessionsCloud,
    client: &Client,
    keys: &dyn KeyStore,
) -> Result<Result<(), Failure>> {
    let provider = super::provider(name).with_context(|| format!("unknown provider `{name}`"))?;
    let link = Link::new(provider, cfg, client, keys)
        .with_context(|| format!("{name} has no key or account"))?;
    link.check()
}

/// Un proveedor listo para usar.
struct Link {
    provider: &'static Provider,
    url: String,
    model: &'static str,
    /// Lo propio del modelo en el cuerpo del pedido.
    extra: Value,
    client: SourceClient,
    /// No se le pide nada antes de este momento del reloj.
    rest_until: Duration,
    /// No pudo con el bloque actual.
    failed: bool,
}

impl Link {
    fn new(
        provider: &'static Provider,
        cfg: &SessionsCloud,
        client: &Client,
        keys: &dyn KeyStore,
    ) -> Option<Self> {
        let key = provider.auth.key(keys)?;
        let account = if provider.needs_account() {
            cfg.cloudflare_account.as_deref()?
        } else {
            ""
        };
        let base = provider.base.replace("{account}", account);
        let model = provider.model(cfg);
        Some(Link {
            provider,
            url: format!("{base}/chat/completions"),
            model: model.id,
            extra: (model.extra)(),
            client: provider
                .auth
                .apply(client.source(&source(provider.name), policy(cfg)), &key),
            rest_until: Duration::ZERO,
            failed: false,
        })
    }

    /// La respuesta, o `None` si hay que seguir con el próximo.
    fn ask(
        &mut self,
        system: &str,
        user: &str,
        penalties: &Penalties,
        clock: &dyn Fn() -> Duration,
    ) -> Option<Reply> {
        if self.failed || clock() < self.rest_until {
            return None;
        }
        let tokens = tokens_for(system.chars().count() + user.chars().count()) + MAX_TOKENS;
        let too_large = self.provider.max_request_tokens.is_some_and(|m| tokens > m);
        // una pausa que no se puede leer no frena: el pedido dirá si sigue sin cupo
        if too_large || self.client.paused().ok().flatten().is_some() {
            self.failed = true;
            return None;
        }
        let started = clock();
        let reply = self
            .request(system, user)
            .map_err(|e| Failure::of(&e, self.provider.classifier));
        self.rest_until = started + self.provider.min_interval;
        // nunca el texto ni el cuerpo del error
        crate::dev_log!(
            sessions,
            cloud {
                provider: self.provider.name,
                result: reply.as_ref().map_or_else(|f| f.code(), |_| "ok"),
                ms: clock().saturating_sub(started).as_millis() as u64,
                tokens,
            }
        );
        match reply {
            Ok(text) => Some(Reply {
                provider: self.provider.name,
                text,
            }),
            Err(failure) => {
                self.punish(failure, penalties, clock());
                None
            }
        }
    }

    /// Descanso si el servidor pide poco, nada si el pedido no entraba y, si no, una pausa.
    fn punish(&mut self, failure: Failure, penalties: &Penalties, now: Duration) {
        match failure {
            Failure::Busy { wait: Some(wait) } if wait <= MAX_REST => {
                self.rest_until = self.rest_until.max(now + wait);
            }
            Failure::TooLarge => self.failed = true,
            _ => {
                self.failed = true;
                // sin poder guardarla, el próximo bloque lo vuelve a probar
                let _ = self.client.pause(failure, penalties);
            }
        }
    }

    fn check(&self) -> Result<Result<(), Failure>> {
        Ok(match self.request(CHECK_PROMPT, CHECK_INPUT) {
            Ok(_) => {
                self.client.resume()?;
                Ok(())
            }
            Err(e) => Err(Failure::of(&e, self.provider.classifier)),
        })
    }

    /// Un pedido, sin reintentos. Una respuesta cortada o vacía es un error: guardarla avanzaría
    /// el historial y perdería el bloque.
    fn request(&self, system: &str, user: &str) -> Result<String> {
        let mut body = chat_body(self.model, system, user, MAX_TOKENS);
        body["stream"] = true.into();
        if let (Some(body), Some(extra)) = (body.as_object_mut(), self.extra.as_object()) {
            body.extend(extra.clone());
        }
        let page = self.client.post_json(&self.url, &body.to_string())?;
        let reply = read_chat(&page.text());
        ensure!(reply.finished && !page.truncated, "incomplete reply");
        ensure!(!reply.text.trim().is_empty(), "empty reply");
        Ok(reply.text)
    }
}

/// Sin caché: las conversaciones no quedan en `sources.db`. Sin reintentos: sigue el próximo.
fn policy(cfg: &SessionsCloud) -> Policy {
    let mut policy = Policy::new(&Default::default());
    policy.robots = false;
    policy.retries = 0;
    policy.cache_ttl = Duration::ZERO;
    policy.max_bytes = MAX_BYTES;
    policy.response_timeout = Some(Duration::from_secs(cfg.response_secs));
    policy.read_timeout = MAX_REPLY;
    policy
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use super::*;
    use crate::memory::sessions::cloud;
    use crate::memory::sessions::llm::tests::fake_server_status;
    use crate::sources::{MemoryKeyStore, Store};

    fn keys() -> MemoryKeyStore {
        cloud::PROVIDERS
            .iter()
            .fold(MemoryKeyStore::empty(), |store, p| {
                store.with(p.auth.key_id, "k-secreta")
            })
    }

    fn cfg(providers: &[&str]) -> SessionsCloud {
        SessionsCloud {
            enabled: true,
            providers: providers.iter().map(|p| p.to_string()).collect(),
            cloudflare_account: Some("0123456789abcdef0123456789abcdef".into()),
            ..SessionsCloud::default()
        }
    }

    fn store() -> Arc<Store> {
        Arc::new(Store::open(std::path::Path::new(":memory:")).unwrap())
    }

    fn streamed(text: &str) -> String {
        let piece = json!({"choices": [{"delta": {"content": text}}]});
        format!("data: {piece}\n\ndata: [DONE]\n\n")
    }

    fn server(replies: &[(u16, &str)]) -> (String, Arc<Mutex<Vec<String>>>) {
        fake_server_status(replies.iter().map(|(s, b)| (*s, b.to_string())).collect())
    }

    /// Un reloj que solo avanza cuando se espera.
    struct Time(Cell<Duration>);

    impl Time {
        fn new() -> Self {
            Time(Cell::new(Duration::from_secs(1)))
        }
    }

    /// `f` con la cadena de `cfg`, cada proveedor en su servidor.
    fn with_chain<T>(
        store: &Arc<Store>,
        cfg: &SessionsCloud,
        servers: &[(&str, &str)],
        time: &Time,
        f: impl FnOnce(&mut Chain) -> T,
    ) -> T {
        let client = Client::with_loopback(Arc::clone(store), true);
        let clock = || time.0.get();
        let sleep = |d: Duration| time.0.set(time.0.get() + d);
        let mut chain = Chain::new(cfg, &client, &keys(), &clock, &sleep);
        for (name, base) in servers {
            chain = chain.with_base(name, base);
        }
        f(&mut chain)
    }

    #[test]
    fn the_first_healthy_one_answers_and_the_order_is_the_persons() {
        for order in [["cloudflare", "nvidia"], ["nvidia", "cloudflare"]] {
            let ok = streamed("# T\n- Listo.");
            let (first, seen_first) = server(&[(200, &ok)]);
            let (second, seen_second) = server(&[(200, &ok)]);
            let servers = [(order[0], first.as_str()), (order[1], second.as_str())];
            let reply = with_chain(&store(), &cfg(&order), &servers, &Time::new(), |c| {
                c.ask("sistema", "usuario")
            })
            .unwrap();
            assert_eq!(reply.provider, order[0]);
            assert_eq!(reply.text, "# T\n- Listo.");
            let sent: Value = serde_json::from_str(&seen_first.lock().unwrap()[0]).unwrap();
            assert_eq!(sent["stream"], true);
            assert_eq!(sent["chat_template_kwargs"]["enable_thinking"], false);
            assert!(seen_second.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn out_of_quota_it_moves_on_and_stays_paused_in_the_next_run() {
        let (cloudflare, seen) = server(&[(429, r#"{"errors":[{"code":3036}]}"#)]);
        let ok = streamed("nothing");
        let (nvidia, _) = server(&[(200, &ok), (200, &ok)]);
        let (store, cfg) = (store(), cfg(&["cloudflare", "nvidia"]));
        let servers = [("cloudflare", cloudflare.as_str()), ("nvidia", &nvidia)];
        for _ in 0..2 {
            let reply = with_chain(&store, &cfg, &servers, &Time::new(), |c| c.ask("s", "u"));
            assert_eq!(reply.unwrap().provider, "nvidia");
        }
        assert_eq!(seen.lock().unwrap().len(), 1);
        let (reason, until) = store.api_penalty("sessions:cloudflare").unwrap().unwrap();
        assert_eq!(reason, "quota");
        assert!(until > crate::walk::unix_now() as i64 + 23 * 3600);
        // la web no se entera
        assert!(store.api_penalty("cloudflare").unwrap().is_none());
    }

    #[test]
    fn a_cut_an_empty_and_a_rejected_reply_are_failures() {
        let cut = "data: {\"choices\":[{\"delta\":{\"content\":\"a medias\"}}]}\n\n";
        for (status, body, code) in [
            (200, cut.to_owned(), "failed"),
            (200, streamed(" "), "failed"),
            (401, String::new(), "invalid_key"),
        ] {
            let (base, _) = server(&[(status, &body)]);
            let store = store();
            let servers = [("nvidia", base.as_str())];
            let reply = with_chain(&store, &cfg(&["nvidia"]), &servers, &Time::new(), |c| {
                c.ask("s", "u")
            });
            assert_eq!(reply, None);
            let (reason, _) = store.api_penalty("sessions:nvidia").unwrap().unwrap();
            assert_eq!(reason, code);
        }
    }

    #[test]
    fn a_resting_provider_is_skipped_or_awaited_but_never_punished() {
        let ok = streamed("nothing");
        let (groq, seen) = server(&[(200, &ok), (200, &ok)]);
        let (store, time) = (store(), Time::new());
        let servers = [("groq", groq.as_str())];
        with_chain(&store, &cfg(&["groq"]), &servers, &time, |c| {
            assert!(c.ask("s", "u").is_some());
            assert!(c.ask("s", "u").is_some());
        });
        assert_eq!(time.0.get(), Duration::from_secs(61), "esperó su minuto");
        assert_eq!(seen.lock().unwrap().len(), 2);

        // con otro detrás, no se espera
        let (groq, _) = server(&[(200, &ok)]);
        let (zai, _) = server(&[(200, &ok)]);
        let time = Time::new();
        let servers = [("groq", groq.as_str()), ("zai", &zai)];
        with_chain(&store, &cfg(&["groq", "zai"]), &servers, &time, |c| {
            assert_eq!(c.ask("s", "u").unwrap().provider, "groq");
            assert_eq!(c.ask("s", "u").unwrap().provider, "zai");
        });
        assert_eq!(time.0.get(), Duration::from_secs(1));
        assert!(store.api_penalty("sessions:groq").unwrap().is_none());
    }

    #[test]
    fn a_request_over_the_limit_is_skipped_without_asking() {
        let (groq, seen) = server(&[]);
        let store = store();
        let huge = "palabra ".repeat(6_000);
        let servers = [("groq", groq.as_str())];
        let reply = with_chain(&store, &cfg(&["groq"]), &servers, &Time::new(), |c| {
            c.ask("s", &huge)
        });
        assert_eq!(reply, None);
        assert!(seen.lock().unwrap().is_empty());
        assert!(store.api_penalty("sessions:groq").unwrap().is_none());
    }

    #[test]
    fn it_gives_up_on_a_server_that_does_not_start_answering() {
        // acepta la conexión y no contesta nunca
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mute = format!("http://{}", listener.local_addr().unwrap());
        let store = store();
        let mut cfg = cfg(&["nvidia"]);
        cfg.response_secs = 1;
        let started = std::time::Instant::now();
        let servers = [("nvidia", mute.as_str())];
        let reply = with_chain(&store, &cfg, &servers, &Time::new(), |c| c.ask("s", "u"));
        assert_eq!(reply, None);
        assert!(started.elapsed() < Duration::from_secs(5));
        let (reason, _) = store.api_penalty("sessions:nvidia").unwrap().unwrap();
        assert_eq!(reason, "timeout");
    }

    #[test]
    fn the_conversation_is_never_cached() {
        let path = std::env::temp_dir().join(format!("unicorn-cloud-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Arc::new(Store::open(&path).unwrap());
        let ok = streamed("respuesta-privada");
        let (base, seen) = server(&[(200, &ok), (500, "eco pregunta-privada")]);
        let servers = [("nvidia", base.as_str())];
        with_chain(&store, &cfg(&["nvidia"]), &servers, &Time::new(), |c| {
            assert!(c.ask("s", "pregunta-privada").is_some());
            assert!(c.ask("s", "pregunta-privada").is_none());
        });
        assert_eq!(seen.lock().unwrap().len(), 2);
        drop(store);
        let bytes = std::fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("privada") && !text.contains("k-secreta"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_check_lifts_the_pause_only_if_it_works_and_never_adds_one() {
        let ok = streamed("ok");
        let (base, _) = server(&[(401, ""), (200, &ok)]);
        let store = store();
        let servers = [("nvidia", base.as_str())];
        let cfg = cfg(&["nvidia"]);
        with_chain(&store, &cfg, &servers, &Time::new(), |c| {
            let link = &c.links[0];
            assert_eq!(link.check().unwrap(), Err(Failure::InvalidKey));
            assert!(link.client.paused().unwrap().is_none());
            link.client
                .pause(Failure::InvalidKey, &c.penalties)
                .unwrap();
            assert_eq!(link.check().unwrap(), Ok(()));
            assert!(link.client.paused().unwrap().is_none());
        });
    }

    #[test]
    fn without_a_key_or_an_account_it_does_not_take_part() {
        let store = store();
        let client = Client::with_loopback(Arc::clone(&store), true);
        let (clock, sleep) = (|| Duration::ZERO, |_: Duration| {});
        let mut cfg = cfg(&["cloudflare", "groq"]);
        cfg.cloudflare_account = None;
        let only = MemoryKeyStore::empty().with("UNICORN_KEY_SESSIONS_CLOUDFLARE", "k");
        let chain = Chain::new(&cfg, &client, &only, &clock, &sleep);
        assert!(chain.links.is_empty());
        let rows = cloud::status(&cfg, &only, &store);
        let missing: Vec<_> = rows[..2].iter().map(|r| (r.name, r.missing)).collect();
        assert_eq!(missing, [("cloudflare", "account"), ("groq", "key")]);
        assert!(rows[0].active && !rows[2].active);
    }
}
