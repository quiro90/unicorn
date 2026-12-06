//! Cómo se lee un archivo del proyecto. Es el único lugar que convierte bytes del proyecto en
//! texto: la recuperación, el índice, el respaldo interno de las herramientas y el anexo de
//! llamadas pasan por acá, así todos ven el mismo texto con los mismos topes. Los documentos
//! de Office y ODF llegan convertidos a Markdown (`office`), y una ruta puede apuntar dentro de
//! un comprimido (`backup.zip/src/a.rs`, `archive`).
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

use crate::syntax::Structure;
use crate::walk::SourceFile;

pub mod archive;
pub mod office;

/// Tope de la búsqueda, el ranking y el índice (1 MB): más grande suele ser generado o datos.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// Tope de una lectura pedida a mano (`cat`, `head`…) y del respaldo de `rg`: la IA nombró el
/// archivo, así que se lee aunque pase el de la búsqueda.
pub const MAX_READ_BYTES: u64 = 20 * 1024 * 1024;

/// Bytes iniciales que se inspeccionan para detectar archivos binarios.
const BINARY_PROBE: usize = 8 * 1024;

/// Texto de un archivo y su esquema estructural (por calcular o ya guardado).
pub struct FileText {
    pub text: String,
    pub structure: Structure,
    pub(crate) line_tokens: Option<String>,
    /// Resumen de la conversión si el texto viene de un documento (`docx, 3 headings, 1 tables`).
    pub converted: Option<String>,
}

/// Lo que se sabe de un archivo al procesarlo.
pub enum Loaded {
    Large,
    Binary,
    Text(FileText),
}

/// Lee y clasifica un archivo del recorrido; `None` si no se puede leer. Usa el tamaño del
/// recorrido para no pedirle al sistema otra vez los metadatos.
pub fn load(f: &SourceFile) -> Option<Loaded> {
    let unreadable = f.inside.as_ref().is_some_and(|i| !i.readable);
    if unreadable || too_large(&f.rel, f.size, MAX_FILE_BYTES) {
        return Some(Loaded::Large);
    }
    let bytes = bytes(f).ok()?;
    Some(classify(&f.rel, bytes, MAX_FILE_BYTES))
}

/// El archivo no se lee con el tope `max`. Un documento está comprimido y trae imágenes: su
/// tamaño en disco no dice cuánto texto tiene, así que se lee hasta `MAX_READ_BYTES` y el tope se
/// aplica al Markdown que sale.
pub fn too_large(path: &str, size: u64, max: u64) -> bool {
    let max = if office::Kind::of(path).is_some() {
        MAX_READ_BYTES
    } else {
        max
    };
    size > max
}

/// Bytes de un archivo del recorrido, para quien además necesita el hash (el índice).
pub fn bytes(f: &SourceFile) -> Result<Vec<u8>> {
    match &f.inside {
        Some(i) => archive::read(&i.archive, &i.name),
        None => Ok(fs::read(&f.abs)?),
    }
}

/// Clasifica bytes ya leídos de `path`. Un documento se convierte a Markdown de hasta `max`
/// bytes; si no se puede abrir (dañado, cifrado), se trata como binario.
pub fn classify(path: &str, bytes: Vec<u8>, max: u64) -> Loaded {
    if let Some(kind) = office::Kind::of(path) {
        let max = usize::try_from(max).unwrap_or(usize::MAX);
        return match office::to_markdown(kind, &bytes, max) {
            Ok(c) => Loaded::Text(FileText {
                converted: Some(c.summary),
                ..text(c.markdown)
            }),
            Err(_) => Loaded::Binary,
        };
    }
    if is_binary(&bytes) {
        return Loaded::Binary;
    }
    Loaded::Text(text(decode(bytes)))
}

fn text(text: String) -> FileText {
    FileText {
        text,
        structure: Structure::Parse,
        line_tokens: None,
        converted: None,
    }
}

/// Es algo que las herramientas del sistema no leen y Unicorn sí: un documento, un comprimido
/// o una ruta dentro de uno.
pub fn is_opaque(path: &str) -> bool {
    is_opaque_file(path) || archive::split(path).is_some()
}

/// El archivo de `path` es un documento o un comprimido (solo por su nombre).
pub fn is_opaque_file(path: &str) -> bool {
    office::Kind::of(path).is_some() || archive::Format::of(path).is_some()
}

/// A qué apunta una ruta.
#[derive(Debug, PartialEq, Eq)]
pub enum Target {
    /// Un archivo o carpeta real.
    Disk(PathBuf),
    /// Algo dentro de un comprimido real (un archivo o una carpeta interna; no se comprueba).
    Entry {
        archive: PathBuf,
        name: String,
    },
    Missing,
}

/// Resuelve `path`: si no existe en el disco, busca el primer componente que sea un comprimido
/// real y el resto es la ruta interna. Una carpeta real que se llama `x.zip` gana.
pub fn resolve(path: &Path) -> Target {
    if path.exists() {
        return Target::Disk(path.to_path_buf());
    }
    let mut prefix = PathBuf::new();
    let mut parts = path.components();
    while let Some(c) = parts.next() {
        prefix.push(c);
        if archive::Format::of(&prefix.to_string_lossy()).is_some() && prefix.is_file() {
            let name: Vec<String> = parts
                .map(|p| p.as_os_str().to_string_lossy().into_owned())
                .collect();
            return Target::Entry {
                archive: prefix,
                name: name.join("/"),
            };
        }
    }
    Target::Missing
}

/// `path` existe: en el disco, o como archivo o carpeta dentro de un comprimido.
pub fn exists(path: &Path) -> bool {
    match resolve(path) {
        Target::Disk(_) => true,
        Target::Entry { archive, name } => archive::list(&archive).is_ok_and(|l| l.has(&name)),
        Target::Missing => false,
    }
}

/// `path` es un archivo: en el disco o dentro de un comprimido.
pub fn is_file(path: &Path) -> bool {
    match resolve(path) {
        Target::Disk(p) => p.is_file(),
        Target::Entry { archive, name } => archive::list(&archive).is_ok_and(|l| l.has_file(&name)),
        Target::Missing => false,
    }
}

/// Texto entero de un archivo nombrado (lecturas y respaldo de las herramientas). Los binarios y
/// los que pasan `MAX_READ_BYTES` son un error con el motivo en inglés, porque llega a la IA.
pub fn read_text(path: &Path) -> Result<FileText> {
    let (name, bytes) = match resolve(path) {
        Target::Entry { archive, name } => {
            let bytes = archive::read(&archive, &name)?;
            (name, bytes)
        }
        Target::Disk(_) | Target::Missing => {
            let name = path.to_string_lossy().into_owned();
            if archive::Format::of(&name).is_some() {
                bail!(
                    "{}: archive; list it with ls and read an entry as ARCHIVE/PATH",
                    path.display()
                );
            }
            if too_large(&name, fs::metadata(path)?.len(), MAX_READ_BYTES) {
                bail!("{}: file too large", path.display());
            }
            (name, fs::read(path)?)
        }
    };
    match classify(&name, bytes, MAX_READ_BYTES) {
        Loaded::Text(t) => Ok(t),
        Loaded::Binary | Loaded::Large => bail!("{}: binary file", path.display()),
    }
}

/// Hay bytes nulos al principio: no es texto.
fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_PROBE).any(|&b| b == 0)
}

/// Texto UTF-8 con pérdida, sin copiar si ya era válido.
fn decode(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(loaded: Loaded) -> Option<String> {
        match loaded {
            Loaded::Text(t) => Some(t.text),
            _ => None,
        }
    }

    #[test]
    fn text_binary_and_invalid_utf8() {
        assert_eq!(
            text_of(classify("t.txt", b"hola\n".to_vec(), MAX_FILE_BYTES)).as_deref(),
            Some("hola\n")
        );
        assert!(matches!(
            classify("t.txt", b"a\0b".to_vec(), MAX_FILE_BYTES),
            Loaded::Binary
        ));
        // UTF-8 inválido: se decodifica con pérdida, no se descarta
        assert_eq!(
            text_of(classify("t.txt", vec![b'a', 0xff, b'b'], MAX_FILE_BYTES)).as_deref(),
            Some("a\u{fffd}b")
        );
    }

    #[test]
    fn a_large_walked_file_is_not_read() {
        let f = SourceFile {
            abs: "no-existe".into(),
            rel: "x".into(),
            display: "x".into(),
            size: MAX_FILE_BYTES + 1,
            mtime: 0,
            inside: None,
        };
        assert!(matches!(load(&f), Some(Loaded::Large)));
    }

    #[test]
    fn named_reads_explain_binaries() {
        let dir = crate::test_util::TempPath::new("content-read");
        std::fs::create_dir_all(&*dir).unwrap();
        std::fs::write(dir.join("b.bin"), b"\0\0").unwrap();
        std::fs::write(dir.join("t.txt"), "uno\ndos").unwrap();
        let Err(err) = read_text(&dir.join("b.bin")) else {
            panic!("un binario no es texto");
        };
        assert!(err.to_string().ends_with("binary file"));
        assert_eq!(read_text(&dir.join("t.txt")).unwrap().text, "uno\ndos");
    }
}
