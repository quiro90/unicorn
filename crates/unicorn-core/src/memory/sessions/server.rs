//! `llama-server` como proceso aparte: se levanta solo cuando hay bloques que procesar y se
//! cierra al terminar. Cerrar el proceso garantiza que la RAM del modelo vuelve al sistema, y
//! si el modelo falla, Unicorn sigue vivo. Escucha solo en 127.0.0.1, en un puerto libre.
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

/// Lo que tarda como mucho en cargar el modelo y responder `/health`.
const START_TIMEOUT: Duration = Duration::from_secs(180);
const POLL: Duration = Duration::from_millis(500);

/// Cómo lanzarlo.
#[derive(Debug, Clone)]
pub struct Launch {
    pub binary: PathBuf,
    pub model: PathBuf,
    /// Tokens de contexto.
    pub context: usize,
    /// Hilos; `None` = la mitad de los núcleos.
    pub threads: Option<usize>,
    /// Argumentos extra tal cual (por ejemplo `-ngl 99` con una build con GPU).
    pub extra: Vec<String>,
    /// Archivo donde va la salida del servidor.
    pub log: PathBuf,
}

/// Un `llama-server` corriendo; se cierra al soltarlo.
pub struct Server {
    child: Child,
    pub base: String,
    log: PathBuf,
    /// Lo cierra el sistema si esta corrida muere sin pasar por `Drop`.
    _tether: Option<tether::Tether>,
}

impl Server {
    pub fn start(launch: &Launch) -> Result<Server> {
        if !launch.binary.is_file() {
            bail!("does not exist: {}", launch.binary.display());
        }
        if !launch.model.is_file() {
            bail!("does not exist: {}", launch.model.display());
        }
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let threads = launch.threads.unwrap_or_else(half_the_cores);
        let log = std::fs::File::create(&launch.log)
            .with_context(|| format!("cannot create {}", launch.log.display()))?;
        let mut command = low_priority(&launch.binary);
        command
            .arg("-m")
            .arg(&launch.model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["-c", &launch.context.to_string()])
            .args(["-t", &threads.to_string()])
            // la plantilla del modelo (`--jinja`) es la que entiende `enable_thinking`
            .arg("--jinja")
            .args(&launch.extra)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        // una conversación a la vez: varias reservan memoria de más y, en una placa integrada,
        // agrandan el trabajo por lote (la calibración lo pone igual; esto cubre flags a mano)
        if !launch.extra.iter().any(|a| a == "-np" || a == "--parallel") {
            command.args(["-np", "1"]);
        }
        tether::prepare(&mut command);
        let child = command
            .spawn()
            .with_context(|| format!("cannot launch {}", launch.binary.display()))?;
        let mut server = Server {
            _tether: tether::attach(&child),
            child,
            base: format!("http://127.0.0.1:{port}"),
            log: launch.log.clone(),
        };
        server.wait_ready()?;
        Ok(server)
    }

    fn wait_ready(&mut self) -> Result<()> {
        let started = Instant::now();
        while started.elapsed() < START_TIMEOUT {
            if let Some(status) = self.child.try_wait()? {
                bail!("llama-server exited ({status}):\n{}", tail(&self.log));
            }
            if healthy(&self.base) {
                return Ok(());
            }
            std::thread::sleep(POLL);
        }
        bail!("llama-server did not answer within {START_TIMEOUT:?}")
    }

    /// `false` si el proceso ya terminó (por ejemplo, la GPU se cayó).
    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// RAM máxima del proceso en MiB (pico del conjunto de trabajo). Con una GPU integrada y
    /// Vulkan, lo que va a la GPU no cuenta acá. `None` donde no se sabe medir (macOS).
    pub fn peak_ram_mib(&self) -> Option<f64> {
        peak_ram_bytes(&self.child).map(|b| b as f64 / (1024.0 * 1024.0))
    }
}

/// `true` si el servidor en `base` contesta `/health` con 200.
pub fn healthy(base: &str) -> bool {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .into();
    agent
        .get(format!("{base}/health"))
        .call()
        .is_ok_and(|r| r.status().as_u16() == 200)
}

#[cfg(windows)]
fn peak_ram_bytes(child: &Child) -> Option<u64> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    // SAFETY: la estructura es de datos planos; ceros es un valor válido antes de llenarla
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: el handle es del hijo vivo y `counters` mide lo que dice `size`
    let ok = unsafe { GetProcessMemoryInfo(child.as_raw_handle() as _, &mut counters, size) };
    (ok != 0).then_some(counters.PeakWorkingSetSize as u64)
}

#[cfg(target_os = "linux")]
fn peak_ram_bytes(child: &Child) -> Option<u64> {
    // `VmHWM` es el pico de memoria residente, en kB
    let status = std::fs::read_to_string(format!("/proc/{}/status", child.id())).ok()?;
    let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn peak_ram_bytes(_child: &Child) -> Option<u64> {
    None
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// El comando con prioridad baja: la persona que usa la PC va primero.
#[cfg(windows)]
fn low_priority(binary: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(binary);
    command.creation_flags(BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW);
    command
}

/// El comando con prioridad baja (`nice -n 10`, igual en GNU y BSD).
#[cfg(not(windows))]
fn low_priority(binary: &Path) -> Command {
    let mut command = Command::new("nice");
    command.args(["-n", "10"]).arg(binary);
    command
}

/// Ata `llama-server` a la corrida que lo lanzó. `Drop for Server` lo cierra al terminar bien,
/// pero si la corrida muere de golpe (la corta el Programador de tareas, el Manager o un error
/// fatal) el modelo quedaría cargado, con varios GB de RAM, hasta reiniciar. Es lo mejor que se
/// puede: si no se logra atarlo, la corrida sigue igual.
#[cfg(windows)]
mod tether {
    use std::os::windows::io::AsRawHandle;
    use std::process::{Child, Command};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    /// Un job object con `KILL_ON_JOB_CLOSE`: el sistema cierra el handle cuando muere la
    /// corrida, y con él termina el hijo.
    pub struct Tether(HANDLE);

    pub fn prepare(_command: &mut Command) {}

    pub fn attach(child: &Child) -> Option<Tether> {
        // SAFETY: un job sin nombre y sin atributos de seguridad
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return None;
        }
        let tether = Tether(job);
        // SAFETY: la estructura es de datos planos; ceros es un valor válido antes de llenarla
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
        // SAFETY: `info` mide lo que dice `size`; el handle del hijo vive mientras dura la llamada
        let tied = unsafe {
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size,
            ) != 0
                && AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE) != 0
        };
        tied.then_some(tether)
    }

    impl Drop for Tether {
        fn drop(&mut self) {
            // SAFETY: el handle es propio y se cierra una sola vez
            unsafe { CloseHandle(self.0) };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::process::Stdio;
        use std::time::{Duration, Instant};

        #[test]
        fn closing_the_tether_ends_the_child() {
            let mut child = Command::new("ping")
                .args(["-n", "60", "127.0.0.1"])
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            let tether = attach(&child).expect("tied");
            drop(tether);
            let started = Instant::now();
            while child.try_wait().unwrap().is_none() {
                assert!(started.elapsed() < Duration::from_secs(5), "still alive");
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

/// En Linux, el kernel manda `SIGKILL` al hijo cuando muere el hilo que lo lanzó (la corrida es
/// de un solo hilo). Se mantiene a través del `exec` de `nice` y de `llama-server`.
#[cfg(target_os = "linux")]
mod tether {
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};

    pub struct Tether;

    pub fn prepare(command: &mut Command) {
        // SAFETY: entre `fork` y `exec` solo se llama a `prctl`, que es seguro en ese punto
        unsafe {
            command.pre_exec(|| {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }

    pub fn attach(_child: &Child) -> Option<Tether> {
        Some(Tether)
    }
}

/// macOS no tiene un equivalente simple: queda solo `Drop` (y el Manager, que al Cancelar o
/// Desinstalar termina la corrida junto con su `llama-server`).
#[cfg(not(any(windows, target_os = "linux")))]
mod tether {
    use std::process::{Child, Command};

    pub type Tether = ();

    pub fn prepare(_command: &mut Command) {}

    pub fn attach(_child: &Child) -> Option<Tether> {
        None
    }
}

fn half_the_cores() -> usize {
    std::thread::available_parallelism()
        .map_or(2, |n| n.get() / 2)
        .max(1)
}

/// Las últimas líneas de la salida (para explicar un error).
fn tail(log: &Path) -> String {
    let mut text = String::new();
    if let Ok(mut f) = std::fs::File::open(log) {
        let _ = f.read_to_string(&mut text);
    }
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(15)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_binary_is_an_error_before_launching() {
        let launch = Launch {
            binary: PathBuf::from("no-such-llama-server"),
            model: PathBuf::from("no-such-model.gguf"),
            context: 1024,
            threads: None,
            extra: vec![],
            log: std::env::temp_dir().join("unicorn-test-llama.log"),
        };
        let err = Server::start(&launch).err().unwrap().to_string();
        assert!(err.contains("does not exist"));
    }
}
