//! Un comando del sistema con límite de tiempo (lo usan `loginctl`, `pmset` e `ioreg`).
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Estas consultas son instantáneas: una que se cuelga no puede trabar la corrida.
const LIMIT: Duration = Duration::from_secs(2);

/// La salida de `program`, si termina bien y antes de `LIMIT`.
pub fn output_of(program: &str, args: &[&str]) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait().ok()? {
            Some(status) if status.success() => break,
            Some(_) => return None,
            None if started.elapsed() >= LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    Some(out)
}
