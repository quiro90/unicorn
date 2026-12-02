//! Strikes: respuestas seguidas sin resultado. Es lo único que Unicorn recuerda entre llamadas, y
//! se reinicia solo: con un resultado bueno o tras [`RESET_AFTER`] sin llamadas.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config::Strikes;

/// Sin llamadas durante este tiempo, la cuenta vuelve a cero.
pub const RESET_AFTER: u64 = 10 * 60;

const FILE: &str = "strikes.json";

/// Cómo salió una respuesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Weak,
    Empty,
    Error,
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
struct Count {
    empty: u32,
    weak: u32,
    at: u64,
}

/// Cuenta después de esta respuesta: `(seguidas, tope)` si fue `weak` o `empty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub status: Status,
    pub streak: u32,
    pub limit: u32,
}

impl Tally {
    /// Se llegó al tope: hay que contestar con lo que se tiene.
    pub fn stop(&self) -> bool {
        matches!(self.status, Status::Weak | Status::Empty) && self.streak >= self.limit
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn state_file() -> PathBuf {
    crate::index::temp_state_dir().join(FILE)
}

/// Anota `status` para la carpeta `cwd` y devuelve la cuenta. Un error de la herramienta no
/// cuenta. Si el archivo no se puede leer o escribir, la cuenta es solo de esta llamada.
pub fn record(cwd: &Path, status: Status, limits: &Strikes) -> Tally {
    record_in(&state_file(), cwd, status, limits, now())
}

fn record_in(file: &Path, cwd: &Path, status: Status, limits: &Strikes, now: u64) -> Tally {
    let mut all: BTreeMap<String, Count> = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    all.retain(|_, c| now.saturating_sub(c.at) < RESET_AFTER);
    let key = cwd.to_string_lossy().into_owned();
    let mut c = all.get(&key).copied().unwrap_or_default();
    match status {
        Status::Ok => c = Count::default(),
        Status::Weak => c.weak += 1,
        Status::Empty => c.empty += 1,
        Status::Error => {}
    }
    c.at = now;
    if c.empty == 0 && c.weak == 0 {
        all.remove(&key);
    } else {
        all.insert(key, c);
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, serde_json::to_string(&all).unwrap_or_default());
    let (streak, limit) = match status {
        Status::Weak => (c.weak, limits.weak),
        Status::Empty => (c.empty, limits.empty),
        _ => (0, 0),
    };
    Tally {
        status,
        streak,
        limit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strikes_count_reset_and_expire() {
        let file =
            std::env::temp_dir().join(format!("unicorn-strikes-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let limits = Strikes { empty: 2, weak: 3 };
        let cwd = Path::new("/p");
        let r = |s, t| record_in(&file, cwd, s, &limits, t);
        assert_eq!(r(Status::Weak, 100).streak, 1);
        assert_eq!(r(Status::Error, 101).streak, 0);
        let second = r(Status::Weak, 102);
        assert_eq!((second.streak, second.stop()), (2, false));
        assert!(r(Status::Weak, 103).stop());
        assert_eq!(r(Status::Ok, 104).streak, 0);
        assert_eq!(r(Status::Empty, 105).streak, 1);
        assert!(r(Status::Empty, 106).stop());
        // pasado el tiempo, vuelve a cero
        assert_eq!(r(Status::Empty, 106 + RESET_AFTER).streak, 1);
        let _ = std::fs::remove_file(&file);
    }
}
