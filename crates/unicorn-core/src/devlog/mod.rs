//! Registro de diagnóstico de las compilaciones de prueba (`--features dev-log`): una línea JSON
//! por evento en `<carpeta de usuario>/logs/dev.jsonl`. Es el único lugar que escribe logs.
//!
//! Sin la feature no queda nada en el binario: [`dev_log!`](crate::dev_log) expande a una rama
//! `if false` que el compilador elimina, [`init`] no hace nada y [`Stopwatch`] no ocupa lugar.
//! El registro empieza con [`init`], que solo llama `main`: las pruebas, que no lo llaman, nunca
//! escriben en la carpeta real.
#[cfg(feature = "dev-log")]
mod panic;
#[cfg(feature = "dev-log")]
mod sink;

/// Las features de diagnóstico compiladas en este binario; vacío en una release.
pub const FEATURES: &[&str] = &[
    #[cfg(feature = "dev-log")]
    "dev-log",
    #[cfg(feature = "dev-pace")]
    "dev-pace",
];

/// Registra un evento: `dev_log!(area, evento { campo: valor, otro, ... })`; `otro` solo es la
/// variable del mismo nombre. Los valores son cualquier `serde::Serialize` y se toman por
/// referencia.
#[cfg(feature = "dev-log")]
#[macro_export]
macro_rules! dev_log {
    ($area:ident, $event:ident $({ $($key:ident $(: $value:expr)?),* $(,)? })?) => {{
        #[allow(unused_mut)]
        let mut fields = $crate::devlog::Fields::default();
        $($( fields.push(stringify!($key), &$crate::__dev_log_value!($key $(: $value)?)); )*)?
        $crate::devlog::emit(stringify!($area), stringify!($event), fields);
    }};
}

/// Sin `dev-log`: los argumentos se compilan (tipos y variables usadas) pero no se evalúan.
#[cfg(not(feature = "dev-log"))]
#[macro_export]
macro_rules! dev_log {
    ($area:ident, $event:ident $({ $($key:ident $(: $value:expr)?),* $(,)? })?) => {
        if false {
            $($( let _ = &$crate::__dev_log_value!($key $(: $value)?); )*)?
        }
    };
}

/// El valor de un campo de [`dev_log!`]: el explícito o la variable del mismo nombre.
#[doc(hidden)]
#[macro_export]
macro_rules! __dev_log_value {
    ($key:ident) => {
        $key
    };
    ($key:ident : $value:expr) => {
        $value
    };
}

/// Empieza el registro del proceso: etiqueta (`hook pre-tool`, `rg`, `engine`…), instante de
/// inicio y el panic hook. La etiqueta se arma solo con la feature.
#[cfg(feature = "dev-log")]
pub fn init(label: impl FnOnce() -> String) {
    let Some(dir) = crate::index::user_dir().map(|home| home.join("logs")) else {
        return;
    };
    let process = Process {
        label: label(),
        started: std::time::Instant::now(),
        dir,
    };
    if PROCESS.set(process).is_ok() {
        panic::install();
    }
}

#[cfg(not(feature = "dev-log"))]
#[inline(always)]
pub fn init(_label: impl FnOnce() -> String) {}

/// Mide milisegundos solo para el registro; sin la feature no ocupa lugar y da 0.
#[derive(Debug, Clone, Copy)]
pub struct Stopwatch(#[cfg(feature = "dev-log")] std::time::Instant);

impl Stopwatch {
    #[inline(always)]
    pub fn start() -> Self {
        Stopwatch(
            #[cfg(feature = "dev-log")]
            std::time::Instant::now(),
        )
    }

    #[inline(always)]
    pub fn ms(&self) -> u64 {
        #[cfg(feature = "dev-log")]
        return self.0.elapsed().as_millis() as u64;
        #[cfg(not(feature = "dev-log"))]
        0
    }
}

/// El error de un resultado como texto, con sus causas (`{:#}`): el campo `error` de un evento.
pub fn error<T, E: std::fmt::Display>(result: &Result<T, E>) -> Option<String> {
    result.as_ref().err().map(|e| format!("{e:#}"))
}

/// Los campos propios de un evento, en el orden en que se escriben. Lo usa [`dev_log!`].
#[cfg(feature = "dev-log")]
#[doc(hidden)]
#[derive(Default)]
pub struct Fields(Vec<(&'static str, serde_json::Value)>);

#[cfg(feature = "dev-log")]
impl Fields {
    pub fn push(&mut self, key: &'static str, value: &impl serde::Serialize) {
        let value = serde_json::to_value(value).unwrap_or(serde_json::Value::Null);
        self.0.push((key, value));
    }
}

#[cfg(feature = "dev-log")]
struct Process {
    label: String,
    started: std::time::Instant,
    dir: std::path::PathBuf,
}

#[cfg(feature = "dev-log")]
static PROCESS: std::sync::OnceLock<Process> = std::sync::OnceLock::new();

/// Escribe el evento si el proceso empezó el registro. Un fallo al escribir se ignora: el
/// diagnóstico nunca cambia lo que hace el programa. Lo usa [`dev_log!`].
#[cfg(feature = "dev-log")]
#[doc(hidden)]
pub fn emit(area: &str, event: &str, fields: Fields) {
    #[cfg(test)]
    if capture::on() {
        return capture::push(area, event, fields);
    }
    let Some(process) = PROCESS.get() else {
        return;
    };
    let at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let head = Head {
        at_ms,
        pid: std::process::id(),
        ms: process.started.elapsed().as_millis() as u64,
        proc: &process.label,
        area,
        event,
    };
    let _ = sink::write(&process.dir, sink::LIMIT, &line(&head, fields));
}

/// Los campos comunes a todas las líneas.
#[cfg(feature = "dev-log")]
struct Head<'a> {
    at_ms: u64,
    pid: u32,
    ms: u64,
    proc: &'a str,
    area: &'a str,
    event: &'a str,
}

/// La línea JSON: primero los campos comunes, en orden fijo, y después los del evento en el orden
/// en que se pasaron (`serde_json::Map` ordenaría por nombre). Un campo con el nombre de uno común
/// se descarta.
#[cfg(feature = "dev-log")]
fn line(head: &Head, fields: Fields) -> String {
    use serde_json::Value;
    let common: [(&str, Value); 6] = [
        ("at_ms", head.at_ms.into()),
        ("pid", head.pid.into()),
        ("ms", head.ms.into()),
        ("proc", head.proc.into()),
        ("area", head.area.into()),
        ("event", head.event.into()),
    ];
    let names: Vec<&str> = common.iter().map(|(name, _)| *name).collect();
    let own = fields.0.into_iter().filter(|(key, _)| !names.contains(key));
    let parts: Vec<String> = common
        .into_iter()
        .chain(own)
        .map(|(key, value)| format!("{}:{value}", Value::from(key)))
        .collect();
    format!("{{{}}}", parts.join(","))
}

/// Pruebas del núcleo: los eventos emitidos en el hilo mientras corre una función, sin `init` ni
/// disco (las pruebas nunca escriben en la carpeta real).
#[cfg(all(test, feature = "dev-log"))]
pub(crate) mod capture {
    use std::cell::RefCell;

    use serde_json::Value;

    use super::{Fields, Head, line};

    thread_local! {
        static LINES: RefCell<Option<Vec<Value>>> = const { RefCell::new(None) };
    }

    /// Lo que devuelve `f` y los eventos que emitió, en orden.
    pub(crate) fn events<T>(f: impl FnOnce() -> T) -> (T, Vec<Value>) {
        LINES.with(|l| *l.borrow_mut() = Some(vec![]));
        let out = f();
        let lines = LINES.with(|l| l.borrow_mut().take()).unwrap_or_default();
        (out, lines)
    }

    pub(super) fn on() -> bool {
        LINES.with(|l| l.borrow().is_some())
    }

    pub(super) fn push(area: &str, event: &str, fields: Fields) {
        let head = Head {
            at_ms: 0,
            pid: 0,
            ms: 0,
            proc: "test",
            area,
            event,
        };
        let value = serde_json::from_str(&line(&head, fields)).unwrap();
        LINES.with(|l| l.borrow_mut().as_mut().map(|lines| lines.push(value)));
    }
}

#[cfg(all(test, feature = "dev-log"))]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_the_common_fields_first_and_then_the_event() {
        let mut fields = Fields::default();
        fields.push("tool", &"Bash");
        fields.push("pid", &0);
        let head = Head {
            at_ms: 1,
            pid: 7,
            ms: 3,
            proc: "hook pre-tool",
            area: "hook",
            event: "decision",
        };
        let line = line(&head, fields);
        assert_eq!(
            line,
            r#"{"at_ms":1,"pid":7,"ms":3,"proc":"hook pre-tool","area":"hook","event":"decision","tool":"Bash"}"#
        );
    }

    #[test]
    fn without_init_nothing_is_written() {
        // las pruebas no llaman `init`: emitir no puede tocar la carpeta real
        crate::dev_log!(process, start { argv: vec!["x"] });
        assert!(PROCESS.get().is_none());
    }
}
