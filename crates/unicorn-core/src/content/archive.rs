//! Comprimidos como carpetas: listar sus entradas y leer una, en memoria y sin extraer nada a
//! disco. zip se lee entrada por entrada (tiene índice central). tar, tar.gz y 7z no permiten
//! saltar a una entrada barato (tar no tiene índice; un 7z sólido obliga a descomprimir lo
//! anterior), así que si son chicos se descomprimen una vez enteros y se guardan en una caché de
//! un solo comprimido; los grandes solo muestran nombres.
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use anyhow::{Result, anyhow, bail};
use zip::ZipArchive;

use super::MAX_READ_BYTES;

/// Tamaño máximo de un comprimido que se abre.
const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;

/// Entradas que se listan de un comprimido.
const MAX_ENTRIES: usize = 20_000;

/// Contenido total (descomprimido) de un comprimido que se lee; más es solo nombres.
const MAX_TOTAL: u64 = 512 * 1024 * 1024;

/// tar o 7z que se descomprime entero en memoria para leer sus entradas.
const MAX_LOADED: u64 = 64 * 1024 * 1024;

/// Proporción máxima entre lo descomprimido y lo comprimido: más es un zip bomb.
const MAX_RATIO: u64 = 200;

/// tar o 7z que se expande al recorrer carpetas: listarlo obliga a descomprimirlo, y cada
/// comando es un proceso nuevo. Uno más grande se expande solo si se lo nombra.
const WALK_STREAMED_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZ,
    Tar,
    TarGz,
}

impl Format {
    /// El formato por el nombre de `path` (`.zip`, `.7z`, `.tar`, `.tar.gz`, `.tgz`).
    pub fn of(path: &str) -> Option<Format> {
        let name = path.rsplit(['/', '\\']).next()?.to_ascii_lowercase();
        if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
            Some(Format::TarGz)
        } else if name.ends_with(".tar") {
            Some(Format::Tar)
        } else if name.ends_with(".zip") {
            Some(Format::Zip)
        } else if name.ends_with(".7z") {
            Some(Format::SevenZ)
        } else {
            None
        }
    }
}

/// Se abre `path` (de `size` bytes) al recorrer: un zip siempre (su índice es barato), un tar o
/// 7z si es chico o si la IA lo nombró (`named`).
pub fn expands(path: &str, size: u64, named: bool) -> bool {
    match Format::of(path) {
        Some(Format::Zip) => true,
        Some(_) => named || size <= WALK_STREAMED_BYTES,
        None => false,
    }
}

/// Un archivo dentro de un comprimido (las carpetas no se listan).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Ruta interna con `/`.
    pub name: String,
    pub size: u64,
}

/// Lo que se sabe de un comprimido.
#[derive(Debug, Clone, Default)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// Pasa algún tope: se ven los nombres, pero el contenido no se lee al buscar.
    pub names_only: bool,
}

impl Listing {
    /// Las entradas bajo la ruta interna `prefix` (vacía = todas), o la entrada que es `prefix`.
    pub fn under<'a>(&'a self, prefix: &str) -> impl Iterator<Item = &'a Entry> + use<'a> {
        let prefix = prefix.trim_matches('/').to_owned();
        let dir = format!("{prefix}/");
        self.entries
            .iter()
            .filter(move |e| prefix.is_empty() || e.name == prefix || e.name.starts_with(&dir))
    }

    /// `name` es un archivo o una carpeta del comprimido.
    pub fn has(&self, name: &str) -> bool {
        self.under(name).next().is_some()
    }

    /// `name` es un archivo del comprimido.
    pub fn has_file(&self, name: &str) -> bool {
        self.entries.iter().any(|e| e.name == name)
    }
}

/// Separa `a/b.zip/c/d` en el comprimido y la ruta interna, solo por el nombre (no mira el
/// disco). `None` si ningún componente antes del último es un comprimido.
pub fn split(path: &str) -> Option<(&str, &str)> {
    let mut start = 0;
    for (i, c) in path.char_indices() {
        if c == '/' || c == '\\' {
            if Format::of(&path[start..i]).is_some() && i + 1 < path.len() {
                return Some((&path[..i], &path[i + 1..]));
            }
            start = i + 1;
        }
    }
    None
}

/// Entradas de `archive`, en orden de nombre.
pub fn list(archive: &Path) -> Result<Listing> {
    let format = format_of(archive)?;
    let size = std::fs::metadata(archive)?.len();
    if size > MAX_ARCHIVE_BYTES {
        bail!("{}: archive too large", archive.display());
    }
    let mut listing = match format {
        Format::Zip => list_zip(archive)?,
        Format::Tar | Format::TarGz | Format::SevenZ => match loaded(archive, format)? {
            Some(contents) => contents.listing.clone(),
            None => Listing {
                entries: scan_entries(archive, format)?,
                names_only: true,
            },
        },
    };
    listing.entries.sort_by(|a, b| a.name.cmp(&b.name));
    if listing.entries.len() > MAX_ENTRIES {
        listing.entries.truncate(MAX_ENTRIES);
        listing.names_only = true;
    }
    Ok(listing)
}

/// Bytes de la entrada `name` de `archive`.
pub fn read(archive: &Path, name: &str) -> Result<Vec<u8>> {
    let format = format_of(archive)?;
    match format {
        Format::Zip => read_zip(archive, name),
        Format::Tar | Format::TarGz | Format::SevenZ => match loaded(archive, format)? {
            Some(contents) => contents
                .files
                .get(name)
                .cloned()
                .ok_or_else(|| not_found(archive, name)),
            None => read_streamed(archive, format, name),
        },
    }
}

fn format_of(archive: &Path) -> Result<Format> {
    Format::of(&archive.to_string_lossy())
        .ok_or_else(|| anyhow!("{}: not an archive", archive.display()))
}

fn not_found(archive: &Path, name: &str) -> anyhow::Error {
    anyhow!("{}/{name}: no such entry", archive.display())
}

fn list_zip(archive: &Path) -> Result<Listing> {
    let mut zip = ZipArchive::new(BufReader::new(File::open(archive)?))?;
    let mut listing = Listing::default();
    let mut total = 0u64;
    for i in 0..zip.len() {
        let file = zip.by_index_raw(i)?;
        if file.is_dir() {
            continue;
        }
        total = total.saturating_add(file.size());
        if file.encrypted() || too_compressed(file.size(), file.compressed_size()) {
            listing.names_only = true;
        }
        listing.entries.push(Entry {
            name: file.name()?.replace('\\', "/"),
            size: file.size(),
        });
    }
    listing.names_only |= total > MAX_TOTAL;
    Ok(listing)
}

fn read_zip(archive: &Path, name: &str) -> Result<Vec<u8>> {
    let mut zip = ZipArchive::new(BufReader::new(File::open(archive)?))?;
    zip_entry(&mut zip, name, MAX_READ_BYTES)
        .map_err(|e| anyhow!("{}/{name}: {e}", archive.display()))?
        .ok_or_else(|| not_found(archive, name))
}

/// Bytes de la entrada `name` de un zip (un comprimido o un documento de Office); `None` si no
/// está. Rechaza las cifradas, las de proporción de compresión sospechosa y las de más de `max`
/// bytes, con el motivo sin la ruta: cada llamador la agrega a su modo.
pub(crate) fn zip_entry<R: Read + std::io::Seek>(
    zip: &mut ZipArchive<R>,
    name: &str,
    max: u64,
) -> Result<Option<Vec<u8>>> {
    let file = match zip.by_name(name) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if file.encrypted() {
        bail!("encrypted");
    }
    if too_compressed(file.size(), file.compressed_size()) {
        bail!("suspicious compression ratio");
    }
    // el tamaño declarado puede mentir: también se corta al leer
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        bail!("file too large");
    }
    Ok(Some(bytes))
}

fn too_compressed(size: u64, compressed: u64) -> bool {
    size > 1024 * 1024 && size / compressed.max(1) > MAX_RATIO
}

/// Un tar o 7z chico ya descomprimido.
struct Contents {
    listing: Listing,
    files: HashMap<String, Vec<u8>>,
}

/// Caché de un solo comprimido: las entradas de un mismo tar llegan seguidas (el recorrido las
/// ordena por ruta), así que basta con recordar el último.
type Cached = Option<((PathBuf, u64, SystemTime), Option<Arc<Contents>>)>;
static LOADED: Mutex<Cached> = Mutex::new(None);

/// El contenido entero de un tar o 7z chico, o `None` si es grande y se lee por partes.
fn loaded(archive: &Path, format: Format) -> Result<Option<Arc<Contents>>> {
    let meta = std::fs::metadata(archive)?;
    let key = (archive.to_path_buf(), meta.len(), meta.modified()?);
    let mut cache = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, contents)) = cache.as_ref()
        && *k == key
    {
        return Ok(contents.clone());
    }
    let contents = load_all(archive, format)?.map(Arc::new);
    *cache = Some((key, contents.clone()));
    Ok(contents)
}

/// Descomprime todo si entra en `MAX_LOADED`; si no, `None`.
fn load_all(archive: &Path, format: Format) -> Result<Option<Contents>> {
    let mut files = HashMap::new();
    let mut entries = vec![];
    let mut total = 0u64;
    let fits = each_entry(archive, format, &mut |name, size, reader| {
        total = total.saturating_add(size);
        if total > MAX_LOADED {
            return Ok(false);
        }
        let mut bytes = Vec::new();
        reader.take(size).read_to_end(&mut bytes)?;
        entries.push(Entry {
            name: name.to_owned(),
            size,
        });
        files.insert(name.to_owned(), bytes);
        Ok(true)
    })?;
    Ok(fits.then_some(Contents {
        listing: Listing {
            entries,
            names_only: false,
        },
        files,
    }))
}

/// Solo los nombres (un tar o 7z grande).
fn scan_entries(archive: &Path, format: Format) -> Result<Vec<Entry>> {
    let mut entries = vec![];
    each_entry(archive, format, &mut |name, size, _| {
        entries.push(Entry {
            name: name.to_owned(),
            size,
        });
        Ok(entries.len() <= MAX_ENTRIES)
    })?;
    Ok(entries)
}

/// Una entrada puntual de un tar o 7z grande: se recorre hasta encontrarla.
fn read_streamed(archive: &Path, format: Format, name: &str) -> Result<Vec<u8>> {
    let mut found = None;
    each_entry(archive, format, &mut |entry, size, reader| {
        if entry != name {
            return Ok(true);
        }
        if size > MAX_READ_BYTES {
            bail!("{}/{name}: file too large", archive.display());
        }
        let mut bytes = Vec::new();
        reader.take(size).read_to_end(&mut bytes)?;
        found = Some(bytes);
        Ok(false)
    })?;
    found.ok_or_else(|| not_found(archive, name))
}

/// Recorre los archivos de un tar o 7z en orden. `each` devuelve si seguir; la función devuelve
/// si llegó al final. Un tar.gz que crece más de `MAX_RATIO` veces se corta (zip bomb).
fn each_entry(
    archive: &Path,
    format: Format,
    each: &mut dyn FnMut(&str, u64, &mut dyn Read) -> Result<bool>,
) -> Result<bool> {
    match format {
        Format::Tar | Format::TarGz => {
            let file = BufReader::new(File::open(archive)?);
            let limit = std::fs::metadata(archive)?.len().max(1) * MAX_RATIO;
            let reader: Box<dyn Read> = if format == Format::TarGz {
                Box::new(flate2::read::GzDecoder::new(file).take(limit))
            } else {
                Box::new(file)
            };
            let mut tar = tar::Archive::new(reader);
            for entry in tar.entries()? {
                let mut entry = entry?;
                if !entry.header().entry_type().is_file() {
                    continue;
                }
                let name = entry.path()?.to_string_lossy().replace('\\', "/");
                let name = name.trim_start_matches("./").to_owned();
                let size = entry.size();
                if !each(&name, size, &mut entry)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Format::SevenZ => {
            let mut reader =
                sevenz_rust2::ArchiveReader::open(archive, sevenz_rust2::Password::empty())?;
            let mut complete = true;
            let mut failed = None;
            reader.for_each_entries(|entry, data| {
                if entry.is_directory() || !entry.has_stream() {
                    return Ok(true);
                }
                match each(&entry.name().replace('\\', "/"), entry.size(), data) {
                    Ok(true) => Ok(true),
                    Ok(false) => {
                        complete = false;
                        Ok(false)
                    }
                    Err(e) => {
                        failed = Some(e);
                        Ok(false)
                    }
                }
            })?;
            match failed {
                Some(e) => Err(e),
                None => Ok(complete),
            }
        }
        Format::Zip => unreachable!("zip se lee por índice"),
    }
}

/// Carpetas y archivos bajo `prefix` (vacío = todo), como los ve un listado: las carpetas
/// salen de las rutas de las entradas. Rutas relativas a `prefix`.
pub fn tree(listing: &Listing, prefix: &str) -> Vec<(String, bool)> {
    let prefix = prefix.trim_matches('/');
    let mut out: Vec<(String, bool)> = vec![];
    let mut dirs = std::collections::BTreeSet::new();
    for e in listing.under(prefix) {
        let rel = if prefix.is_empty() {
            e.name.as_str()
        } else {
            // la entrada que es `prefix` no cuelga de él
            match e
                .name
                .strip_prefix(prefix)
                .and_then(|r| r.strip_prefix('/'))
            {
                Some(r) => r,
                None => continue,
            }
        };
        let mut at = 0;
        while let Some(i) = rel[at..].find('/') {
            dirs.insert(rel[..at + i].to_owned());
            at += i + 1;
        }
        out.push((rel.to_owned(), false));
    }
    out.extend(dirs.into_iter().map(|d| (d, true)));
    out.sort();
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{Cursor, Write};

    use super::*;
    use crate::content::office::tests::package as zip_of;

    /// Un tar.gz con estos archivos.
    pub(crate) fn tar_gz(files: &[(&str, &str)]) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for (name, body) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, name, body.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    /// Un 7z (sólido, LZMA2) con estos archivos.
    pub(crate) fn seven_z(files: &[(&str, &str)]) -> Vec<u8> {
        let mut w = sevenz_rust2::ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        for (name, body) in files {
            w.push_archive_entry(
                sevenz_rust2::ArchiveEntry::new_file(name),
                Some(body.as_bytes()),
            )
            .unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.join(name);
        std::fs::File::create(&path)
            .unwrap()
            .write_all(bytes)
            .unwrap();
        path
    }

    #[test]
    fn zip_tar_gz_and_7z_list_and_read() {
        let dir = crate::test_util::TempPath::new("archive-formats");
        std::fs::create_dir_all(&*dir).unwrap();
        let files = [("src/a.rs", "fn a() {}\n"), ("notas.txt", "hola\n")];
        for (name, bytes) in [
            ("x.zip", zip_of(&files)),
            ("x.tar.gz", tar_gz(&files)),
            ("x.7z", seven_z(&files)),
        ] {
            let path = write(&dir, name, &bytes);
            let listing = list(&path).unwrap();
            let names: Vec<&str> = listing.entries.iter().map(|e| e.name.as_str()).collect();
            assert_eq!(names, ["notas.txt", "src/a.rs"], "{name}");
            assert!(!listing.names_only, "{name}");
            assert_eq!(read(&path, "src/a.rs").unwrap(), b"fn a() {}\n", "{name}");
            assert!(read(&path, "falta.txt").is_err(), "{name}");
        }
    }

    #[test]
    fn a_zip_bomb_only_shows_names() {
        let dir = crate::test_util::TempPath::new("archive-bomb");
        std::fs::create_dir_all(&*dir).unwrap();
        let zeros = "\0".repeat(8 * 1024 * 1024);
        let path = write(&dir, "bomba.zip", &zip_of(&[("ceros.bin", &zeros)]));
        let listing = list(&path).unwrap();
        assert_eq!(listing.entries.len(), 1);
        assert!(listing.names_only);
        let err = read(&path, "ceros.bin").unwrap_err();
        assert!(
            err.to_string().contains("suspicious compression ratio"),
            "{err}"
        );
    }

    #[test]
    fn paths_split_and_trees_have_folders() {
        assert_eq!(split("a/b.zip/c/d.rs"), Some(("a/b.zip", "c/d.rs")));
        assert_eq!(split(r"b.TGZ\c"), Some(("b.TGZ", "c")));
        assert_eq!(split("a/b.zip"), None);
        assert_eq!(split("a/b.rs"), None);
        let listing = Listing {
            entries: ["docs/m.docx", "src/a.rs", "src/sub/b.rs"]
                .map(|n| Entry {
                    name: n.into(),
                    size: 1,
                })
                .to_vec(),
            names_only: false,
        };
        let all: Vec<(String, bool)> = tree(&listing, "");
        assert_eq!(
            all,
            [
                ("docs".into(), true),
                ("docs/m.docx".into(), false),
                ("src".into(), true),
                ("src/a.rs".into(), false),
                ("src/sub".into(), true),
                ("src/sub/b.rs".into(), false),
            ]
        );
        assert_eq!(
            tree(&listing, "src/"),
            [
                ("a.rs".to_owned(), false),
                ("sub".to_owned(), true),
                ("sub/b.rs".to_owned(), false)
            ]
        );
        let under = |p: &str| {
            listing
                .under(p)
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(under("src"), ["src/a.rs", "src/sub/b.rs"]);
        assert_eq!(under("src/a.rs"), ["src/a.rs"]);
        assert!(under("sr").is_empty());
        assert!(listing.has("src/sub") && listing.has("src/a.rs") && !listing.has("sr"));
        assert!(listing.has_file("src/a.rs") && !listing.has_file("src"));
    }

    #[test]
    fn virtual_paths_resolve_through_the_archive() {
        use crate::content::{Target, exists, is_file, read_text, resolve};
        let dir = crate::test_util::TempPath::new("archive-resolve");
        std::fs::create_dir_all(&*dir).unwrap();
        let path = write(&dir, "b.zip", &zip_of(&[("src/a.rs", "fn a() {}\n")]));
        assert_eq!(resolve(&path), Target::Disk(path.clone()));
        assert_eq!(
            resolve(&dir.join("b.zip/src/a.rs")),
            Target::Entry {
                archive: path.clone(),
                name: "src/a.rs".into()
            }
        );
        assert_eq!(resolve(&dir.join("otro.zip/a")), Target::Missing);
        assert!(exists(&dir.join("b.zip/src")));
        assert!(!is_file(&dir.join("b.zip/src")));
        assert!(is_file(&dir.join("b.zip/src/a.rs")));
        assert!(!exists(&dir.join("b.zip/src/z.rs")));
        assert_eq!(
            read_text(&dir.join("b.zip/src/a.rs")).unwrap().text,
            "fn a() {}\n"
        );
        let Err(err) = read_text(&path) else {
            panic!("un comprimido no se lee como texto");
        };
        assert!(err.to_string().contains("list it with ls"), "{err}");
        // una carpeta real con nombre de comprimido gana
        std::fs::create_dir_all(dir.join("real.zip")).unwrap();
        assert_eq!(
            resolve(&dir.join("real.zip")),
            Target::Disk(dir.join("real.zip"))
        );
    }
}
