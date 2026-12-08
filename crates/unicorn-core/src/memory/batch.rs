//! Lotes de un registro de eventos de solo agregar (`events.jsonl`, `sessions-events.jsonl`).
//!
//! En caliente se agregan líneas al registro sin abrir la base. Para integrarlo, se lo renombra
//! a un lote con nombre único (lo que llegue mientras tanto va a un registro nuevo), el lote se
//! aplica en una transacción que también anota su nombre, y recién después del `commit` se borra
//! el archivo. Así, un corte en cualquier punto deja el lote para la próxima integración y un
//! lote ya guardado no se cuenta dos veces. Cada memoria interpreta sus propias líneas.
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

/// Tabla de lotes integrados cuyo archivo todavía puede existir; va en el esquema de cada base.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS batches(name TEXT PRIMARY KEY) WITHOUT ROWID;";

/// Un lote tomado: su archivo y el texto, si se pudo leer.
pub struct Pending {
    file: PathBuf,
    name: String,
    text: Option<String>,
}

/// Agrega `text` (líneas terminadas en `\n`) al registro. Nunca falla hacia afuera: si no se
/// puede, no se anota.
pub fn append(path: &Path, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        // una sola escritura: las líneas de dos procesos no se mezclan
        let _ = file.write_all(text.as_bytes());
    }
}

/// Renombra el registro a un lote nuevo y devuelve todos los lotes en disco, también los que
/// dejó una integración cortada.
pub fn take(path: &Path) -> Vec<Pending> {
    let Some((dir, stem)) = parts(path) else {
        return vec![];
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    // pid y hora: dos integraciones, aunque reusen el pid, nunca eligen el mismo nombre
    let taken = dir.join(format!("{stem}.{}-{nanos}.jsonl", std::process::id()));
    let _ = std::fs::rename(path, taken);
    files(dir, stem)
        .into_iter()
        .map(|file| Pending {
            name: file_name(&file),
            text: std::fs::read_to_string(&file).ok(),
            file,
        })
        .collect()
}

/// Dentro de la transacción del llamador: anota como integrados los lotes legibles que todavía
/// no lo estaban y devuelve su texto, para aplicarlo en la misma transacción. Un lote ilegible
/// no se anota y queda para la próxima.
pub fn claim<'a>(c: &Connection, pending: &'a [Pending]) -> Result<Vec<&'a str>> {
    forget_finished(c, pending)?;
    let mut texts = Vec::new();
    for p in pending {
        let Some(text) = &p.text else {
            continue;
        };
        let known: Option<String> = c
            .query_row("SELECT name FROM batches WHERE name = ?1", [&p.name], |r| {
                r.get(0)
            })
            .optional()?;
        if known.is_none() {
            c.execute("INSERT INTO batches(name) VALUES (?1)", [&p.name])?;
            texts.push(text.as_str());
        }
    }
    Ok(texts)
}

/// Después del `commit`: borra los lotes leídos. Si el proceso se corta antes, el lote sigue en
/// disco, `claim` lo reconoce y no lo vuelve a aplicar.
pub fn finish(pending: &[Pending]) {
    for p in pending.iter().filter(|p| p.text.is_some()) {
        let _ = std::fs::remove_file(&p.file);
    }
}

/// Hay algo para integrar: el registro o un lote que quedó de antes.
pub fn any(path: &Path) -> bool {
    path.is_file() || parts(path).is_some_and(|(dir, stem)| !files(dir, stem).is_empty())
}

/// Borra el registro y todos sus lotes (vaciar la memoria).
pub fn forget(path: &Path) {
    let _ = std::fs::remove_file(path);
    if let Some((dir, stem)) = parts(path) {
        for file in files(dir, stem) {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// Las filas de lotes cuyo archivo ya no está: se integraron y se borraron.
fn forget_finished(c: &Connection, pending: &[Pending]) -> Result<()> {
    let names: Vec<String> = c
        .prepare("SELECT name FROM batches")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for name in names {
        if !pending.iter().any(|p| p.name == name) {
            c.execute("DELETE FROM batches WHERE name = ?1", params![name])?;
        }
    }
    Ok(())
}

/// Carpeta y nombre sin extensión del registro (`events` de `events.jsonl`).
fn parts(path: &Path) -> Option<(&Path, &str)> {
    Some((path.parent()?, path.file_stem()?.to_str()?))
}

/// Los lotes de `stem` en `dir` (`<stem>.<pid>-<hora>.jsonl`), en orden.
fn files(dir: &Path, stem: &str) -> Vec<PathBuf> {
    let prefix = format!("{stem}.");
    // el registro vivo también empieza así; otro proceso puede estar agregándole líneas
    let log = format!("{stem}.jsonl");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(std::result::Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            let name = file_name(p);
            name != log && name.starts_with(&prefix) && name.ends_with(".jsonl")
        })
        .collect();
    files.sort();
    files
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(SCHEMA).unwrap();
        c
    }

    #[test]
    fn a_batch_left_by_an_interrupted_run_is_taken_again() {
        let tmp = TempPath::new("batch-left");
        std::fs::create_dir_all(&*tmp).unwrap();
        let log = tmp.join("events.jsonl");
        std::fs::write(tmp.join("events.1-1.jsonl"), "old\n").unwrap();
        append(&log, "new\n");
        let pending = take(&log);
        assert_eq!(pending.len(), 2);
        assert!(!log.exists());
        let c = db();
        let mut texts = claim(&c, &pending).unwrap();
        texts.sort_unstable();
        assert_eq!(texts, ["new\n", "old\n"]);
    }

    #[test]
    fn a_batch_already_integrated_is_not_applied_twice() {
        let tmp = TempPath::new("batch-twice");
        let log = tmp.join("events.jsonl");
        append(&log, "a\n");
        let c = db();
        let pending = take(&log);
        assert_eq!(claim(&c, &pending).unwrap().len(), 1);
        // corte entre el commit y el borrado: el archivo sigue, la fila también
        let again = take(&log);
        assert_eq!(again.len(), 1);
        assert!(claim(&c, &again).unwrap().is_empty());
        finish(&again);
        assert!(!any(&log));
        // la fila de un lote ya borrado se limpia en la integración siguiente
        claim(&c, &take(&log)).unwrap();
        let rows: i64 = c
            .query_row("SELECT count(*) FROM batches", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 0);
    }

    #[test]
    fn an_unreadable_batch_is_kept_for_later() {
        let tmp = TempPath::new("batch-unreadable");
        // un directorio con nombre de lote: existe pero no se puede leer como texto
        std::fs::create_dir_all(tmp.join("events.1-1.jsonl")).unwrap();
        let log = tmp.join("events.jsonl");
        let pending = take(&log);
        assert_eq!(pending.len(), 1);
        assert!(claim(&db(), &pending).unwrap().is_empty());
        finish(&pending);
        assert!(tmp.join("events.1-1.jsonl").exists());
    }

    #[test]
    fn forget_removes_the_log_and_every_batch_but_not_other_logs() {
        let tmp = TempPath::new("batch-forget");
        let log = tmp.join("events.jsonl");
        append(&log, "a\n");
        take(&log);
        append(&log, "b\n");
        append(&tmp.join("sessions-events.jsonl"), "c\n");
        forget(&log);
        assert!(!any(&log));
        assert!(tmp.join("sessions-events.jsonl").exists());
    }
}
