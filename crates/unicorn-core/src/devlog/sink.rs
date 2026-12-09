//! El archivo del registro: agregar una línea y rotar al llegar al tope. Nunca borra: los
//! `dev.oldN.jsonl` se acumulan hasta que la persona los borre.
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Tope de `dev.jsonl` antes de rotar.
pub(super) const LIMIT: u64 = 5 * 1024 * 1024;

const FILE: &str = "dev.jsonl";

/// Agrega `line` a `dir/dev.jsonl`; si ya pasó `limit`, antes lo rota. Una sola escritura en modo
/// append por línea: procesos en paralelo no mezclan líneas.
pub(super) fn write(dir: &Path, limit: u64, line: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(FILE);
    if fs::metadata(&path).is_ok_and(|m| m.len() >= limit) {
        rotate(dir, &path);
    }
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    file.write_all(format!("{line}\n").as_bytes())
}

/// Pasa `path` al primer `dev.oldN.jsonl` libre. `rename` pisaría en Unix sin avisar: el enlace
/// falla si el destino existe, así ningún `.oldN` se pisa aunque dos procesos roten a la vez.
/// Si el sistema de archivos no admite enlaces, no rota y se sigue escribiendo.
fn rotate(dir: &Path, path: &Path) {
    for n in 1.. {
        let old = dir.join(format!("dev.old{n}.jsonl"));
        match fs::hard_link(path, &old) {
            Ok(()) => {
                let _ = fs::remove_file(path);
                return;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    fn read(dir: &Path, name: &str) -> String {
        fs::read_to_string(dir.join(name)).unwrap_or_default()
    }

    #[test]
    fn lines_are_appended_one_per_event() {
        let dir = TempPath::new("devlog-append");
        write(&dir, LIMIT, "{\"a\":1}").unwrap();
        write(&dir, LIMIT, "{\"a\":2}").unwrap();
        assert_eq!(read(&dir, FILE), "{\"a\":1}\n{\"a\":2}\n");
    }

    #[test]
    fn a_full_log_moves_to_the_next_free_old_file_without_overwriting() {
        let dir = TempPath::new("devlog-rotate");
        fs::create_dir_all(&*dir).unwrap();
        fs::write(dir.join("dev.old1.jsonl"), "kept\n").unwrap();
        write(&dir, 10, "first-line").unwrap();
        write(&dir, 10, "second-line").unwrap();
        assert_eq!(read(&dir, "dev.old1.jsonl"), "kept\n");
        assert_eq!(read(&dir, "dev.old2.jsonl"), "first-line\n");
        assert_eq!(read(&dir, FILE), "second-line\n");
        write(&dir, 10, "third").unwrap();
        assert_eq!(read(&dir, "dev.old3.jsonl"), "second-line\n");
        assert_eq!(read(&dir, FILE), "third\n");
    }
}
