//! `stats.json` en disco. La escritura es bloquear, leer, sumar, escribir a un temporal y
//! renombrar encima. Si otro proceso tiene el bloqueo, o el archivo no se puede leer del disco,
//! se pierde esa actualización (nunca lo acumulado) y la consulta no espera: las estadísticas son
//! aproximadas a propósito. Un contenido que no se entiende se pisa: no hay nada que conservar.
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::Stats;

const FILE: &str = "stats.json";
const VERSION: u32 = 2;

/// `<carpeta de usuario>/stats.json`; `None` sin carpeta de usuario.
pub fn file() -> Option<PathBuf> {
    crate::index::user_dir().map(|d| d.join(FILE))
}

/// Solo la versión, para no interpretar un formato que no es este.
#[derive(Deserialize)]
struct Version {
    v: u32,
}

/// Lee `stats.json`. `Ok(default)` si no existe, es de otra versión o su contenido no se
/// entiende (se empieza de cero, sin migrar ni reparar); `Err` solo si el disco no deja leerlo
/// (en ese caso no hay que escribir encima).
pub fn load_from(path: &Path) -> std::io::Result<Stats> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Stats::default()),
        Err(e) => return Err(e),
    };
    let current = serde_json::from_str::<Version>(&text).is_ok_and(|version| version.v == VERSION);
    Ok(current
        .then(|| serde_json::from_str(&text).ok())
        .flatten()
        .unwrap_or_default())
}

/// Bloquea, lee, aplica `change` y escribe con temporal + renombrado. Si algo falla, no toca el
/// archivo.
pub fn update_in(path: &Path, change: impl FnOnce(&mut Stats)) -> bool {
    let Some(_lock) = lock(path) else {
        return false;
    };
    let Ok(mut stats) = load_from(path) else {
        return false;
    };
    change(&mut stats);
    stats.v = VERSION;
    let Ok(text) = serde_json::to_string(&stats) else {
        return false;
    };
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    if std::fs::write(&tmp, text).is_err() || std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

/// El bloqueo de `stats.lock` (junto a `path`), que se suelta al cerrar el archivo; `None` si
/// otro proceso lo tiene.
fn lock(path: &Path) -> Option<File> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path.with_extension("lock"))
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    fn count(stats: &mut Stats) {
        stats.projects.entry("/p".into()).or_default().queries += 1;
    }

    #[test]
    fn writing_is_safe_and_keeps_what_was_there() {
        let dir = TempPath::new("stats");
        let path = dir.join(FILE);
        assert!(update_in(&path, count));
        assert!(update_in(&path, count));
        assert_eq!(load_from(&path).unwrap().projects["/p"].queries, 2);
    }

    #[test]
    fn unreadable_content_starts_from_zero() {
        let dir = TempPath::new("stats-broken");
        let path = dir.join(FILE);
        std::fs::create_dir_all(&*dir).unwrap();
        for broken in ["{ roto", r#"{"v":2,"projects":7}"#] {
            std::fs::write(&path, broken).unwrap();
            assert_eq!(load_from(&path).unwrap(), Stats::default());
            assert!(update_in(&path, count));
            assert_eq!(load_from(&path).unwrap().projects["/p"].queries, 1);
        }
    }

    #[test]
    fn another_version_starts_from_zero() {
        let dir = TempPath::new("stats-version");
        let path = dir.join(FILE);
        std::fs::create_dir_all(&*dir).unwrap();
        std::fs::write(&path, r#"{"v":1,"projects":{"/p":{"tokens_avoided":9}}}"#).unwrap();
        assert_eq!(load_from(&path).unwrap(), Stats::default());
        assert!(update_in(&path, count));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with(r#"{"v":2,"#) && !text.contains("tokens_avoided"),
            "{text}"
        );
    }

    #[test]
    fn a_busy_file_is_left_alone() {
        let dir = TempPath::new("stats-lock");
        let path = dir.join(FILE);
        let held = lock(&path).expect("primer bloqueo");
        assert!(!update_in(&path, count));
        assert!(!path.exists());
        drop(held);
        assert!(update_in(&path, count));
    }
}
