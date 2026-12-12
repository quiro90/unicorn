//! Daemon de embeddings (`unicorn engine`): el mismo binario queda vivo unos minutos con los
//! modelos Blink cargados, para no recargarlos en cada comando.
//!
//! Solo calcula vectores: recibe textos y devuelve vectores. La búsqueda sigue en el proceso de
//! la IA, porque depende de su contexto (carpeta, entorno, herramienta real, permisos y hooks);
//! así el daemon no puede cambiar ningún resultado. Una sola instancia por usuario: el canal
//! local (named pipe en Windows, socket Unix en el resto) hace de candado. Si algo falla, quien
//! llama carga el modelo en su proceso, como sin daemon.
//!
//! Protocolo: cada pedido es una conexión. Pedido = `u32` LE con el largo + JSON ([`Request`]);
//! respuesta = `u32` LE + JSON ([`Reply`]) y, si trae vectores, `n · dim` `f32` LE.
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{ConnectOptions, ListenerNonblockingMode, ListenerOptions, Name};
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use xxhash_rust::xxh3::xxh3_64;

use crate::neural::Model;
use crate::semantic::EmbedEngine;

/// Espera entre intentos de `accept` sin conexiones pendientes.
const POLL: Duration = Duration::from_millis(20);
/// Tope de un pedido (cargar el modelo de texto en frío tarda ~2,5 s; un lote, milisegundos).
const REPLY_TIMEOUT: Duration = Duration::from_secs(20);
/// Tope de un pedido o una respuesta: 90 textos o 90 vectores de 256 dimensiones sobran.
const MAX_MESSAGE: usize = 64 << 20;

/// Un motor que el daemon puede compartir entre conexiones.
pub type SharedEngine = Arc<dyn EmbedEngine + Send + Sync>;

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    /// Carga el modelo (si hace falta) y devuelve su id y dimensión.
    Info {
        build: String,
        model: Model,
    },
    Query {
        build: String,
        model: Model,
        text: String,
    },
    Documents {
        build: String,
        model: Model,
        texts: Vec<String>,
    },
    Status,
    Stop,
}

impl Request {
    /// El nombre del pedido, para el registro de diagnóstico.
    fn kind(&self) -> &'static str {
        match self {
            Request::Info { .. } => "info",
            Request::Query { .. } => "query",
            Request::Documents { .. } => "documents",
            Request::Status => "status",
            Request::Stop => "stop",
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Default)]
struct Reply {
    error: Option<String>,
    id: Vec<u8>,
    dim: usize,
    /// Vectores que siguen a la respuesta.
    vectors: usize,
    status: Option<Status>,
}

/// Lo que muestra `unicorn admin status`.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Status {
    pub pid: u32,
    pub models: Vec<String>,
    /// Segundos hasta que se cierra si nadie lo usa.
    pub closes_in: u64,
}

/// Dónde escucha el daemon de un `home` (cada instalación, y cada test, tiene el suyo).
#[derive(Clone, Debug)]
pub struct Endpoint {
    #[cfg(unix)]
    path: PathBuf,
    #[cfg(windows)]
    pipe: String,
}

impl Endpoint {
    pub fn of(home: &Path) -> Self {
        #[cfg(windows)]
        {
            let hash = xxh3_64(home.to_string_lossy().to_lowercase().as_bytes());
            Self {
                pipe: format!("unicorn-engine-{hash:016x}"),
            }
        }
        #[cfg(unix)]
        {
            Self {
                path: home.join("run").join("engine.sock"),
            }
        }
    }

    fn name(&self) -> io::Result<Name<'_>> {
        #[cfg(windows)]
        {
            use interprocess::local_socket::GenericNamespaced;
            self.pipe.as_str().to_ns_name::<GenericNamespaced>()
        }
        #[cfg(unix)]
        {
            use interprocess::local_socket::GenericFilePath;
            self.path.as_path().to_fs_name::<GenericFilePath>()
        }
    }

    fn connect(&self) -> io::Result<LocalSocketStream> {
        let stream = ConnectOptions::new().name(self.name()?).connect_sync()?;
        // los named pipes no admiten topes de tiempo: ahí el tope lo pone `call` con un hilo
        let _ = stream.set_recv_timeout(Some(REPLY_TIMEOUT));
        let _ = stream.set_send_timeout(Some(REPLY_TIMEOUT));
        Ok(stream)
    }

    /// Escucha solo si nadie más lo hace. `Ok(None)` si ya hay un daemon vivo.
    fn listen(&self) -> Result<Option<LocalSocketListener>> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = self.path.parent().context("socket path has no folder")?;
            std::fs::create_dir_all(dir)?;
            // la carpeta solo del usuario: nadie más puede abrir el socket
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
        let options = || {
            ListenerOptions::new()
                .nonblocking(ListenerNonblockingMode::Accept)
                .name(self.name()?)
                .create_sync()
        };
        match options() {
            Ok(listener) => Ok(Some(listener)),
            Err(e) if e.kind() == io::ErrorKind::AddrInUse || is_pipe_busy(&e) => {
                if self.connect().is_ok() {
                    return Ok(None);
                }
                // socket huérfano de un daemon que terminó mal: nadie responde en él
                #[cfg(unix)]
                {
                    let _ = std::fs::remove_file(&self.path);
                    options().map(Some).map_err(Into::into)
                }
                #[cfg(windows)]
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }
}

/// En Windows, el segundo `CreateNamedPipe` con `FIRST_PIPE_INSTANCE` falla con acceso denegado.
fn is_pipe_busy(e: &io::Error) -> bool {
    cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied
}

/// Identifica el binario: versión, tamaño y fecha del ejecutable. Un daemon de otro binario
/// (una actualización) se cierra en vez de responder.
pub fn build_id() -> String {
    let exe = std::env::current_exe().ok();
    let meta = exe.as_deref().and_then(|e| std::fs::metadata(e).ok());
    let stamp = meta
        .map(|m| format!("{}-{}", m.len(), crate::walk::mtime_nanos(&m)))
        .unwrap_or_default();
    format!("{}+{stamp}", env!("CARGO_PKG_VERSION"))
}

// ---------------------------------------------------------------------------------------------
// Servidor

/// El daemon: atiende pedidos hasta que pasa `idle` sin ninguno, llega `Stop` o un pedido de
/// otro binario. Sale enseguida si ya hay otro escuchando. `load` carga un modelo la primera
/// vez que se pide.
pub fn serve(
    endpoint: &Endpoint,
    idle: Duration,
    build: &str,
    load: impl Fn(Model) -> Result<SharedEngine> + Send + Sync + 'static,
) -> Result<()> {
    let Some(listener) = endpoint.listen()? else {
        crate::dev_log!(
            engine,
            serve {
                outcome: "already_running"
            }
        );
        return Ok(());
    };
    crate::dev_log!(
        engine,
        serve {
            outcome: "listening",
            idle_secs: idle.as_secs()
        }
    );
    let state = Arc::new(Server {
        build: build.to_owned(),
        idle,
        load: Box::new(load),
        models: Mutex::new(HashMap::new()),
        last_use: Mutex::new(Instant::now()),
        busy: AtomicUsize::new(0),
        stop: AtomicBool::new(false),
    });
    loop {
        if state.stop.load(Ordering::SeqCst) {
            crate::dev_log!(engine, exit { reason: "stop" });
            return Ok(());
        }
        match listener.accept() {
            Ok(stream) => {
                state.touch();
                state.busy.fetch_add(1, Ordering::SeqCst);
                let state = state.clone();
                std::thread::spawn(move || {
                    let watch = crate::devlog::Stopwatch::start();
                    let handled = state.handle(stream);
                    crate::dev_log!(
                        engine,
                        handled {
                            ms: watch.ms(),
                            error: crate::devlog::error(&handled),
                            request: handled.ok(),
                        }
                    );
                    state.touch();
                    state.busy.fetch_sub(1, Ordering::SeqCst);
                });
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if state.busy.load(Ordering::SeqCst) == 0 && state.idle_for() >= idle {
                    crate::dev_log!(engine, exit { reason: "idle" });
                    return Ok(());
                }
                std::thread::sleep(POLL);
            }
            Err(e) => {
                crate::dev_log!(
                    engine,
                    exit {
                        reason: "accept_error",
                        error: e.to_string()
                    }
                );
                return Err(e.into());
            }
        }
    }
}

type Loader = Box<dyn Fn(Model) -> Result<SharedEngine> + Send + Sync>;

struct Server {
    build: String,
    idle: Duration,
    load: Loader,
    models: Mutex<HashMap<Model, SharedEngine>>,
    last_use: Mutex<Instant>,
    busy: AtomicUsize,
    stop: AtomicBool,
}

impl Server {
    fn touch(&self) {
        *self.last_use.lock().unwrap() = Instant::now();
    }

    fn idle_for(&self) -> Duration {
        self.last_use.lock().unwrap().elapsed()
    }

    /// Atiende un pedido; devuelve qué pedido era.
    fn handle(&self, mut stream: LocalSocketStream) -> Result<&'static str> {
        let _ = stream.set_recv_timeout(Some(REPLY_TIMEOUT));
        let request: Request = serde_json::from_slice(&read_frame(&mut stream)?)?;
        let kind = request.kind();
        let (reply, vectors) = match self.answer(request) {
            Ok(done) => done,
            Err(e) => (
                Reply {
                    error: Some(format!("{e:#}")),
                    ..Reply::default()
                },
                vec![],
            ),
        };
        write_frame(&mut stream, &serde_json::to_vec(&reply)?)?;
        let mut raw = Vec::with_capacity(vectors.iter().map(Vec::len).sum::<usize>() * 4);
        for v in &vectors {
            for x in v {
                raw.extend_from_slice(&x.to_le_bytes());
            }
        }
        stream.write_all(&raw)?;
        stream.flush()?;
        Ok(kind)
    }

    fn answer(&self, request: Request) -> Result<(Reply, Vec<Vec<f32>>)> {
        let (build, model) = match &request {
            Request::Stop => {
                self.stop.store(true, Ordering::SeqCst);
                return Ok((Reply::default(), vec![]));
            }
            Request::Status => return Ok((self.status_reply(), vec![])),
            Request::Info { build, model }
            | Request::Query { build, model, .. }
            | Request::Documents { build, model, .. } => (build, *model),
        };
        if *build != self.build {
            crate::dev_log!(
                engine,
                other_build {
                    mine: self.build,
                    theirs: build
                }
            );
            self.stop.store(true, Ordering::SeqCst);
            bail!("another binary: the daemon exits");
        }
        let engine = self.engine(model)?;
        let vectors = match request {
            Request::Query { text, .. } => vec![engine.embed_query(&text)?],
            Request::Documents { texts, .. } => {
                engine.embed_documents(&texts, Instant::now() + REPLY_TIMEOUT)?
            }
            _ => vec![],
        };
        let reply = Reply {
            id: engine.model_id(),
            dim: engine.dim(),
            vectors: vectors.len(),
            ..Reply::default()
        };
        Ok((reply, vectors))
    }

    fn engine(&self, model: Model) -> Result<SharedEngine> {
        let mut models = self.models.lock().unwrap();
        if let Some(e) = models.get(&model) {
            return Ok(e.clone());
        }
        let watch = crate::devlog::Stopwatch::start();
        let loaded = (self.load)(model);
        crate::dev_log!(
            engine,
            load {
                model: model.name(),
                ms: watch.ms(),
                error: crate::devlog::error(&loaded),
            }
        );
        let engine = loaded?;
        models.insert(model, engine.clone());
        Ok(engine)
    }

    fn status_reply(&self) -> Reply {
        let mut models: Vec<String> = self
            .models
            .lock()
            .unwrap()
            .keys()
            .map(|m| m.name().to_owned())
            .collect();
        models.sort();
        Reply {
            status: Some(Status {
                pid: std::process::id(),
                models,
                closes_in: self.idle.saturating_sub(self.idle_for()).as_secs(),
            }),
            ..Reply::default()
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Cliente

/// Un modelo servido por el daemon, con la misma interfaz que uno cargado en el proceso (y el
/// mismo id: la caché de vectores es la misma con daemon o sin él).
pub struct Remote {
    endpoint: Endpoint,
    build: String,
    model: Model,
    id: Vec<u8>,
    dim: usize,
}

impl Remote {
    /// Se conecta al daemon (lo lanza con `spawn` si no está, y lo espera hasta `wait`) y le
    /// pide el modelo.
    pub fn connect(
        endpoint: &Endpoint,
        model: Model,
        build: &str,
        spawn: impl FnOnce() -> Result<()>,
        wait: Duration,
    ) -> Result<Self> {
        let info = Request::Info {
            build: build.to_owned(),
            model,
        };
        let watch = crate::devlog::Stopwatch::start();
        let reply = match call(endpoint, &info) {
            Ok((reply, _)) => Ok(reply),
            Err(_) => launch(endpoint, &info, spawn, wait),
        }
        .and_then(|reply| match &reply.error {
            Some(e) => bail!("daemon: {e}"),
            None => Ok(reply),
        });
        crate::dev_log!(
            engine,
            connect {
                model: model.name(),
                ms: watch.ms(),
                error: crate::devlog::error(&reply),
            }
        );
        let reply = reply?;
        Ok(Self {
            endpoint: endpoint.clone(),
            build: build.to_owned(),
            model,
            id: reply.id,
            dim: reply.dim,
        })
    }

    fn vectors(&self, request: &Request) -> Result<Vec<Vec<f32>>> {
        let (reply, vectors) = call(&self.endpoint, request)?;
        if let Some(e) = reply.error {
            bail!("daemon: {e}");
        }
        anyhow::ensure!(reply.dim == self.dim, "the daemon changed its model");
        Ok(vectors)
    }
}

impl EmbedEngine for Remote {
    fn model_id(&self) -> Vec<u8> {
        self.id.clone()
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn embed_query(&self, query: &str) -> Result<Vec<f32>> {
        let request = Request::Query {
            build: self.build.clone(),
            model: self.model,
            text: query.to_owned(),
        };
        self.vectors(&request)?
            .pop()
            .context("the daemon returned no vector")
    }
    fn embed_documents(&self, texts: &[String], _: Instant) -> Result<Vec<Vec<f32>>> {
        let request = Request::Documents {
            build: self.build.clone(),
            model: self.model,
            texts: texts.to_vec(),
        };
        self.vectors(&request)
    }
}

/// Lanza el daemon con `spawn` y le pide `info` hasta que responda o venza `wait`.
fn launch(
    endpoint: &Endpoint,
    info: &Request,
    spawn: impl FnOnce() -> Result<()>,
    wait: Duration,
) -> Result<Reply> {
    let spawned = spawn();
    crate::dev_log!(
        engine,
        spawn {
            error: crate::devlog::error(&spawned)
        }
    );
    spawned?;
    let deadline = Instant::now() + wait;
    loop {
        match call(endpoint, info) {
            Ok((reply, _)) => return Ok(reply),
            Err(e) if Instant::now() >= deadline => return Err(e),
            Err(_) => std::thread::sleep(POLL),
        }
    }
}

/// Un pedido y su respuesta (con los vectores, si los trae), con tope de [`REPLY_TIMEOUT`]:
/// un daemon colgado nunca deja colgada la búsqueda (si vence, el hilo queda y el proceso
/// sigue cargando el modelo por su cuenta).
fn call(endpoint: &Endpoint, request: &Request) -> Result<(Reply, Vec<Vec<f32>>)> {
    let watch = crate::devlog::Stopwatch::start();
    let endpoint = endpoint.clone();
    let body = serde_json::to_vec(request)?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(exchange(&endpoint, &body));
    });
    let answered = rx
        .recv_timeout(REPLY_TIMEOUT)
        .unwrap_or_else(|_| bail!("the daemon did not answer in time"));
    crate::dev_log!(
        engine,
        call {
            request: request.kind(),
            ms: watch.ms(),
            error: crate::devlog::error(&answered),
        }
    );
    answered
}

fn exchange(endpoint: &Endpoint, body: &[u8]) -> Result<(Reply, Vec<Vec<f32>>)> {
    let mut stream = endpoint.connect()?;
    write_frame(&mut stream, body)?;
    let reply: Reply = serde_json::from_slice(&read_frame(&mut stream)?)?;
    let total = reply.vectors * reply.dim;
    anyhow::ensure!(total * 4 <= MAX_MESSAGE, "respuesta demasiado grande");
    let mut raw = vec![0u8; total * 4];
    stream.read_exact(&mut raw)?;
    let floats: Vec<f32> = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect();
    let vectors = if reply.dim == 0 {
        vec![]
    } else {
        floats.chunks(reply.dim).map(<[f32]>::to_vec).collect()
    };
    Ok((reply, vectors))
}

/// Estado del daemon de `endpoint`, si está vivo.
pub fn status(endpoint: &Endpoint) -> Option<Status> {
    call(endpoint, &Request::Status).ok()?.0.status
}

/// Pide al daemon que se cierre. `true` si había uno.
pub fn stop(endpoint: &Endpoint) -> bool {
    call(endpoint, &Request::Stop).is_ok()
}

/// Lanza `unicorn engine` en segundo plano, desacoplado de la consola y de quien llama.
pub fn spawn_daemon() -> Result<()> {
    let exe = std::env::current_exe()?;
    let mut command = std::process::Command::new(exe);
    command
        .arg("engine")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        // Windows hereda al hijo toda manija heredable: si el daemon se quedara con la salida
        // de este proceso, quien la lee (el agente) esperaría hasta que el daemon se cierre
        let _private = PrivateStdHandles::new();
        // fuera del job del agente si se puede (si no, el daemon muere con la terminal y la
        // próxima consulta lo vuelve a lanzar)
        command.creation_flags(
            CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB,
        );
        if command.spawn().is_ok() {
            return Ok(());
        }
        command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
        command.spawn()?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // su propio grupo: un Ctrl+C en la terminal de la IA no lo alcanza
        command.process_group(0);
        command.spawn()?;
    }
    Ok(())
}

/// Mientras vive, la entrada y las salidas estándar de este proceso no se heredan; al
/// terminar vuelven a como estaban (otro hijo puede necesitarlas).
#[cfg(windows)]
struct PrivateStdHandles(Vec<(windows_sys::Win32::Foundation::HANDLE, u32)>);

#[cfg(windows)]
impl PrivateStdHandles {
    fn new() -> Self {
        use windows_sys::Win32::Foundation::{
            GetHandleInformation, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
        };
        use windows_sys::Win32::System::Console::{
            GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
        };
        let mut saved = vec![];
        for id in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            // SAFETY: llamadas de Win32 sobre las manijas estándar de este proceso; una manija
            // nula o inválida se saltea
            unsafe {
                let handle = GetStdHandle(id);
                let mut flags = 0u32;
                if handle.is_null()
                    || handle == INVALID_HANDLE_VALUE
                    || GetHandleInformation(handle, &mut flags) == 0
                {
                    continue;
                }
                if SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) != 0 {
                    saved.push((handle, flags & HANDLE_FLAG_INHERIT));
                }
            }
        }
        Self(saved)
    }
}

#[cfg(windows)]
impl Drop for PrivateStdHandles {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
        for &(handle, inherit) in &self.0 {
            // SAFETY: las mismas manijas que se tomaron en `new`, que siguen abiertas
            unsafe {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, inherit);
            }
        }
    }
}

fn read_frame(stream: &mut impl Read) -> Result<Vec<u8>> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    anyhow::ensure!(len <= MAX_MESSAGE, "mensaje demasiado grande");
    let mut buf = vec![0u8; len];
    stream.read_exact(&mut buf)?;
    Ok(buf)
}

fn write_frame(stream: &mut impl Write, body: &[u8]) -> Result<()> {
    stream.write_all(&(body.len() as u32).to_le_bytes())?;
    stream.write_all(body)?;
    stream.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn models_travel_as_snake_case_names() {
        let request = Request::Info {
            build: "b".into(),
            model: Model::Code,
        };
        let line = serde_json::to_string(&request).unwrap();
        assert!(line.contains(r#""model":"code""#), "{line}");
        let back: Request = serde_json::from_str(&line.replace("code", "text")).unwrap();
        assert!(matches!(
            back,
            Request::Info {
                model: Model::Text,
                ..
            }
        ));
    }

    /// Motor falso: el vector depende del largo del texto; cuenta las cargas.
    struct Fake {
        dim: usize,
    }

    impl EmbedEngine for Fake {
        fn model_id(&self) -> Vec<u8> {
            b"fake".to_vec()
        }
        fn dim(&self) -> usize {
            self.dim
        }
        fn embed_query(&self, q: &str) -> Result<Vec<f32>> {
            Ok(vec![q.len() as f32; self.dim])
        }
        fn embed_documents(&self, texts: &[String], _: Instant) -> Result<Vec<Vec<f32>>> {
            Ok(texts
                .iter()
                .map(|t| vec![t.len() as f32; self.dim])
                .collect())
        }
    }

    /// Un home propio por test: cada uno tiene su canal.
    fn home() -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("unicorn-engine-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Un daemon en un hilo, con un motor falso; devuelve el hilo y cuántas cargas hizo.
    fn start(
        endpoint: &Endpoint,
        idle: Duration,
    ) -> (std::thread::JoinHandle<Result<()>>, Arc<AtomicUsize>) {
        let loads = Arc::new(AtomicUsize::new(0));
        let counter = loads.clone();
        let endpoint = endpoint.clone();
        let handle = std::thread::spawn(move || {
            serve(&endpoint, idle, "b1", move |_| {
                counter.fetch_add(1, Ordering::SeqCst);
                Ok(Arc::new(Fake { dim: 3 }) as SharedEngine)
            })
        });
        (handle, loads)
    }

    fn wait_up(endpoint: &Endpoint) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while status(endpoint).is_none() {
            assert!(Instant::now() < deadline, "el daemon no arrancó");
            std::thread::sleep(POLL);
        }
    }

    fn no_spawn() -> Result<()> {
        bail!("no se lanza nada en este test")
    }

    #[test]
    fn vectors_from_the_daemon_match_the_engine_and_load_once() {
        let home = home();
        let endpoint = Endpoint::of(&home);
        let (handle, loads) = start(&endpoint, Duration::from_secs(30));
        wait_up(&endpoint);
        let remote =
            Remote::connect(&endpoint, Model::Text, "b1", no_spawn, Duration::ZERO).unwrap();
        assert_eq!((remote.dim(), remote.model_id()), (3, b"fake".to_vec()));
        let texts = vec!["ab".to_owned(), "abcd".to_owned()];
        let got = remote.embed_documents(&texts, Instant::now()).unwrap();
        let want = Fake { dim: 3 }
            .embed_documents(&texts, Instant::now())
            .unwrap();
        assert_eq!(got, want);
        assert_eq!(remote.embed_query("xyz").unwrap(), vec![3.0; 3]);
        // otro cliente del mismo modelo no lo vuelve a cargar
        Remote::connect(&endpoint, Model::Text, "b1", no_spawn, Duration::ZERO).unwrap();
        assert_eq!(loads.load(Ordering::SeqCst), 1);
        assert_eq!(status(&endpoint).unwrap().models, ["text"]);
        assert!(stop(&endpoint));
        handle.join().unwrap().unwrap();
    }

    #[test]
    fn a_second_daemon_exits_and_the_first_keeps_serving() {
        let home = home();
        let endpoint = Endpoint::of(&home);
        let (first, _) = start(&endpoint, Duration::from_secs(30));
        wait_up(&endpoint);
        let (second, _) = start(&endpoint, Duration::from_secs(30));
        // el segundo no puede tomar el canal: termina enseguida y sin error
        second.join().unwrap().unwrap();
        assert!(status(&endpoint).is_some());
        assert!(stop(&endpoint));
        first.join().unwrap().unwrap();
    }

    #[test]
    fn it_closes_after_the_idle_time_and_each_request_renews_it() {
        let home = home();
        let endpoint = Endpoint::of(&home);
        // plazo de 1 s y pedidos cada 300 ms: con la suite entera en paralelo, 400/200 ms no dejaba
        // margen y el daemon a veces se cerraba entre dos pedidos
        let (handle, _) = start(&endpoint, Duration::from_secs(1));
        wait_up(&endpoint);
        // pedidos cada 300 ms durante ~1,5 s: sigue vivo aunque pasó más que el plazo
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(300));
            assert!(status(&endpoint).is_some());
        }
        let start = Instant::now();
        handle.join().unwrap().unwrap();
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(status(&endpoint).is_none());
    }

    #[test]
    fn another_build_closes_the_daemon_and_the_client_gets_an_error() {
        let home = home();
        let endpoint = Endpoint::of(&home);
        let (handle, _) = start(&endpoint, Duration::from_secs(30));
        wait_up(&endpoint);
        let other = Remote::connect(&endpoint, Model::Code, "b2", no_spawn, Duration::ZERO);
        assert!(other.is_err());
        handle.join().unwrap().unwrap();
    }

    #[test]
    fn without_a_daemon_the_client_fails_fast() {
        let home = home();
        let endpoint = Endpoint::of(&home);
        let start = Instant::now();
        assert!(Remote::connect(&endpoint, Model::Code, "b1", no_spawn, Duration::ZERO).is_err());
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(status(&endpoint).is_none());
        assert!(!stop(&endpoint));
    }

    #[cfg(feature = "dev-log")]
    #[test]
    fn with_dev_log_the_client_leaves_its_calls() {
        let endpoint = Endpoint::of(&home());
        let (failed, lines) = crate::devlog::capture::events(|| {
            Remote::connect(&endpoint, Model::Code, "b1", no_spawn, Duration::ZERO).is_err()
        });
        assert!(failed);
        let events: Vec<&str> = lines.iter().map(|l| l["event"].as_str().unwrap()).collect();
        assert_eq!(events, ["call", "spawn", "connect"]);
        assert_eq!(lines[0]["request"], "info");
        assert!(lines[0]["error"].is_string());
        assert!(lines[1]["error"].as_str().unwrap().contains("no se lanza"));
        assert_eq!(lines[2]["error"], lines[1]["error"]);

        let (daemon, _) = start(&endpoint, Duration::from_secs(5));
        wait_up(&endpoint);
        let (connected, lines) = crate::devlog::capture::events(|| {
            Remote::connect(
                &endpoint,
                Model::Code,
                "b1",
                no_spawn,
                Duration::from_secs(5),
            )
            .is_ok()
        });
        assert!(connected);
        let last = lines.last().unwrap();
        assert_eq!(
            (&last["event"], &last["model"]),
            (&"connect".into(), &"code".into())
        );
        assert!(last["error"].is_null());
        assert!(stop(&endpoint));
        daemon.join().unwrap().unwrap();
    }
}
