//! Creación y actualización incremental del índice (`unicorn admin index`).
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use rayon::prelude::*;
use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use xxhash_rust::xxh3::xxh3_64;

use super::schema::{Opened, meta_set, open_for_update};
use super::{DIR_NAME, FileKind, absolute, db_path};
use crate::content::{self, Loaded};
use crate::expand::stem_keys;
use crate::model::Query;
use crate::syntax::{self, Outline};
use crate::tokenize::tokenize;
use crate::walk::{SourceFile, walk};

/// Resultado de `unicorn admin index`.
#[derive(Debug, Clone)]
pub struct UpdateReport {
    pub db: PathBuf,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    /// Archivos sin cambios (incluidos los que solo cambiaron de fecha).
    pub unchanged: usize,
    /// Se descartó un índice anterior (otra versión de esquema u otra raíz).
    pub rebuilt: bool,
    pub elapsed: Duration,
}

/// Fila de un archivo ya indexado.
struct Known {
    id: i64,
    size: i64,
    mtime: i64,
    kind: FileKind,
    hash: i64,
}

/// Lo que se guarda de un archivo tras procesarlo.
struct Record {
    kind: FileKind,
    hash: i64,
    text: Option<String>,
    outline: Option<Outline>,
    line_tokens: Option<String>,
    stems: Option<String>,
}

/// Cambio detectado por metadatos: archivo nuevo o con tamaño/fecha distintos.
struct Change<'a> {
    file: &'a SourceFile,
    known: Option<&'a Known>,
}

/// Crea o actualiza el índice del proyecto `root`. Compara fecha y tamaño; el
/// hash del contenido solo se calcula si difieren. Los archivos borrados salen.
pub fn update(root: &Path, index_dir: Option<&Path>) -> Result<UpdateReport> {
    let started = Instant::now();
    let root = absolute(root);
    if !root.is_dir() {
        bail!("the index root is not a folder: {}", root.display());
    }
    let dir = index_dir.map_or_else(|| root.join(DIR_NAME), Path::to_path_buf);
    write_gitignore(&dir)?;
    let db = db_path(&dir);
    let Opened { mut conn, rebuilt } = open_for_update(&db, &root.to_string_lossy())?;

    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let files = walk_project(&root)?;
    let known = load_known(&tx)?;
    let (changes, mut unchanged) = detect_changes(&files, &known);
    let records: Vec<Record> = changes.par_iter().map(read_record).collect();
    let removed = removed_ids(&files, &known);

    for id in &removed {
        remove_file(&tx, *id)?;
    }
    let (mut added, mut updated) = (0, 0);
    for (change, record) in changes.iter().zip(&records) {
        match change.known {
            None => {
                insert_file(&tx, change.file, record)?;
                added += 1;
            }
            Some(k) if same_content(k, change.file, record) => {
                touch_file(&tx, k.id, change.file)?;
                unchanged += 1;
            }
            Some(k) => {
                replace_file(&tx, k.id, change.file, record)?;
                updated += 1;
            }
        }
    }
    meta_set(&tx, "last_index", &crate::walk::unix_now().to_string())?;
    tx.commit()?;

    Ok(UpdateReport {
        db,
        added,
        updated,
        removed: removed.len(),
        unchanged,
        rebuilt,
        elapsed: started.elapsed(),
    })
}

/// Texto de `unicorn admin index` (cuatro conteos y el tiempo).
pub fn render_update(r: &UpdateReport) -> String {
    let mut out = format!("INDEX: {}\n", r.db.display().to_string().replace('\\', "/"));
    if r.rebuilt {
        out.push_str("REBUILT: previous index discarded (schema or root changed)\n");
    }
    out.push_str(&format!(
        "added: {}  updated: {}  removed: {}  unchanged: {}  time: {:.2}s\n",
        r.added,
        r.updated,
        r.removed,
        r.unchanged,
        r.elapsed.as_secs_f64()
    ));
    out
}

/// `.unicorn/.gitignore` con `*`: el índice nunca entra en el repositorio.
pub(crate) fn write_gitignore(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let path = dir.join(".gitignore");
    if !path.exists() {
        fs::write(&path, "*\n").with_context(|| format!("cannot write {}", path.display()))?;
    }
    Ok(())
}

/// Todos los archivos que la búsqueda puede devolver bajo `root` (ocultos incluidos).
pub(super) fn walk_project(root: &Path) -> Result<Vec<SourceFile>> {
    let mut q = Query::new("");
    q.paths = vec![root.to_path_buf()];
    q.use_index = false;
    walk(&q)
}

fn load_known(conn: &Connection) -> Result<HashMap<String, Known>> {
    let mut stmt = conn.prepare("SELECT path, id, size, mtime, kind, hash FROM files")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            Known {
                id: r.get(1)?,
                size: r.get(2)?,
                mtime: r.get(3)?,
                kind: FileKind::from_i64(r.get(4)?),
                hash: r.get(5)?,
            },
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Separa los archivos nuevos o con metadatos distintos de los que no cambian. Uno que no se
/// pudo leer vuelve a revisarse siempre: el fallo suele ser pasajero (bloqueado, sin permiso)
/// y sus metadatos no cambian al volver a ser legible.
fn detect_changes<'a>(
    files: &'a [SourceFile],
    known: &'a HashMap<String, Known>,
) -> (Vec<Change<'a>>, usize) {
    let mut changes = Vec::new();
    let mut unchanged = 0;
    for file in files {
        let row = known.get(&file.rel);
        if row.is_some_and(|k| {
            k.kind != FileKind::Unreadable && k.size == to_i64(file.size) && k.mtime == file.mtime
        }) {
            unchanged += 1;
        } else {
            changes.push(Change { file, known: row });
        }
    }
    (changes, unchanged)
}

fn removed_ids(files: &[SourceFile], known: &HashMap<String, Known>) -> Vec<i64> {
    let walked: HashSet<&str> = files.iter().map(|f| f.rel.as_str()).collect();
    known
        .iter()
        .filter(|(path, _)| !walked.contains(path.as_str()))
        .map(|(_, k)| k.id)
        .collect()
}

fn to_i64(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// Lee y compara el hash antes de procesar el texto.
fn read_record(change: &Change<'_>) -> Record {
    let f = change.file;
    let bare = |kind| Record {
        kind,
        hash: 0,
        text: None,
        outline: None,
        line_tokens: None,
        stems: None,
    };
    if content::too_large(&f.rel, f.size, content::MAX_FILE_BYTES) {
        return bare(FileKind::Large);
    }
    let Ok(bytes) = content::bytes(f) else {
        return bare(FileKind::Unreadable);
    };
    let hash = xxh3_64(&bytes) as i64;
    // mismos bytes que lo guardado: no se vuelve a procesar (solo cambió la fecha)
    if let Some(known) = change.known {
        let record = Record {
            hash,
            ..bare(known.kind)
        };
        if same_content(known, f, &record) {
            return record;
        }
    }
    let text = match content::classify(&f.rel, bytes, content::MAX_FILE_BYTES) {
        Loaded::Text(t) => t.text,
        Loaded::Binary => {
            return Record {
                hash,
                ..bare(FileKind::Binary)
            };
        }
        Loaded::Large => {
            return Record {
                hash,
                ..bare(FileKind::Large)
            };
        }
    };
    let record = Record {
        hash,
        ..bare(FileKind::Text)
    };
    let outline = syntax::outline(&f.rel, &text);
    let mut line_tokens = String::new();
    for line in text.lines() {
        line_tokens.push_str(&tokenize(line).join(" "));
        line_tokens.push('\n');
    }
    let vocabulary: HashSet<_> = line_tokens.split_ascii_whitespace().collect();
    let stems: HashSet<_> = vocabulary.into_iter().flat_map(stem_keys).collect();
    let stems = stems.into_iter().collect::<Vec<_>>().join(" ");
    Record {
        text: Some(text),
        outline,
        line_tokens: Some(line_tokens),
        stems: Some(stems),
        ..record
    }
}

/// El contenido no cambió aunque cambiara la fecha: solo se actualiza la fecha.
fn same_content(known: &Known, file: &SourceFile, record: &Record) -> bool {
    let hashed = matches!(record.kind, FileKind::Text | FileKind::Binary);
    hashed
        && known.kind == record.kind
        && known.hash == record.hash
        && known.size == to_i64(file.size)
}

fn ext_of(rel: &str) -> String {
    Path::new(rel)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn insert_file(tx: &Transaction, f: &SourceFile, r: &Record) -> Result<()> {
    tx.prepare_cached(
        "INSERT INTO files(path, size, mtime, hash, kind, ext, has_outline, content, line_tokens)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    )?
    .execute(params![
        f.rel,
        to_i64(f.size),
        f.mtime,
        r.hash,
        r.kind as i64,
        ext_of(&f.rel),
        r.outline.is_some(),
        r.text,
        r.line_tokens
    ])?;
    write_content(tx, tx.last_insert_rowid(), r)
}

fn replace_file(tx: &Transaction, id: i64, f: &SourceFile, r: &Record) -> Result<()> {
    delete_content(tx, id)?;
    tx.prepare_cached(
        "UPDATE files SET size = ?2, mtime = ?3, hash = ?4, kind = ?5, ext = ?6,
                          has_outline = ?7, content = ?8, line_tokens = ?9
         WHERE id = ?1",
    )?
    .execute(params![
        id,
        to_i64(f.size),
        f.mtime,
        r.hash,
        r.kind as i64,
        ext_of(&f.rel),
        r.outline.is_some(),
        r.text,
        r.line_tokens
    ])?;
    write_content(tx, id, r)
}

fn touch_file(tx: &Transaction, id: i64, f: &SourceFile) -> Result<()> {
    tx.prepare_cached("UPDATE files SET size = ?2, mtime = ?3 WHERE id = ?1")?
        .execute(params![id, to_i64(f.size), f.mtime])?;
    Ok(())
}

fn remove_file(tx: &Transaction, id: i64) -> Result<()> {
    delete_content(tx, id)?;
    tx.prepare_cached("DELETE FROM files WHERE id = ?1")?
        .execute(params![id])?;
    Ok(())
}

fn delete_content(tx: &Transaction, id: i64) -> Result<()> {
    tx.prepare_cached("DELETE FROM fts WHERE rowid = ?1")?
        .execute(params![id])?;
    tx.prepare_cached("DELETE FROM fts_stems WHERE rowid = ?1")?
        .execute(params![id])?;
    for table in ["chunks", "headers"] {
        tx.prepare_cached(&format!("DELETE FROM {table} WHERE file_id = ?1"))?
            .execute(params![id])?;
    }
    Ok(())
}

fn write_content(tx: &Transaction, id: i64, r: &Record) -> Result<()> {
    if let Some(text) = &r.text {
        // El regex Unicode equipara estos dos caracteres con ASCII. Un NUL
        // posterior a la inspección binaria separa trigramas tal como en el texto.
        let fts_text = if text.contains(['ſ', 'K', '\0']) {
            std::borrow::Cow::Owned(text.replace('ſ', "s").replace('K', "k").replace('\0', " "))
        } else {
            std::borrow::Cow::Borrowed(text.as_str())
        };
        tx.prepare_cached("INSERT INTO fts(rowid, content) VALUES (?1, ?2)")?
            .execute(params![id, fts_text])?;
        tx.prepare_cached("INSERT INTO fts_stems(rowid, stems) VALUES (?1, ?2)")?
            .execute(params![id, r.stems])?;
    }
    let Some(outline) = &r.outline else {
        return Ok(());
    };
    let mut def = tx.prepare_cached(
        "INSERT INTO chunks(file_id, ord, start_row, end_row, decl_row, name, symbol, kind,
                          signature, is_test, has_children)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )?;
    for (ord, d) in outline.defs.iter().enumerate() {
        def.execute(params![
            id,
            ord as i64,
            d.start as i64,
            d.end as i64,
            d.decl as i64,
            d.name,
            d.symbol,
            d.kind,
            d.signature,
            d.is_test,
            d.has_children
        ])?;
    }
    let mut header = tx.prepare_cached(
        "INSERT INTO headers(file_id, ord, start_row, end_row) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (ord, (start, end)) in outline.headers.iter().enumerate() {
        header.execute(params![id, ord as i64, *start as i64, *end as i64])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::office::tests::{docx, para};

    #[test]
    fn documents_are_indexed_as_their_markdown() {
        let root = crate::test_util::TempPath::new("index-documents");
        fs::create_dir_all(&*root).unwrap();
        let body = [para("Ttulo1", "Pagos"), para("", "La factura vence.")].concat();
        fs::write(root.join("informe.docx"), docx(&body)).unwrap();
        let report = update(&root, None).unwrap();
        assert_eq!(report.added, 1);
        let conn = Connection::open(&report.db).unwrap();
        let (kind, content): (i64, String) = conn
            .query_row(
                "SELECT kind, content FROM files WHERE path = 'informe.docx'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(kind, FileKind::Text as i64);
        assert_eq!(content, "# Pagos\n\nLa factura vence.\n");
        // sin cambios: no se reprocesa
        assert_eq!(update(&root, None).unwrap().unchanged, 1);
    }

    #[test]
    fn an_unreadable_file_is_read_again_on_the_next_update() {
        let root = crate::test_util::TempPath::new("index-unreadable");
        fs::create_dir_all(&*root).unwrap();
        fs::write(root.join("a.txt"), "hola mundo\n").unwrap();
        let db = update(&root, None).unwrap().db;
        // como si la lectura hubiera fallado: mismos metadatos, sin texto
        let conn = Connection::open(&db).unwrap();
        conn.execute(
            "UPDATE files SET kind = ?1, hash = 0, content = NULL WHERE path = 'a.txt'",
            [FileKind::Unreadable as i64],
        )
        .unwrap();
        drop(conn);
        let report = update(&root, None).unwrap();
        assert_eq!(report.updated, 1);
        let conn = Connection::open(&db).unwrap();
        let (kind, content): (i64, String) = conn
            .query_row(
                "SELECT kind, content FROM files WHERE path = 'a.txt'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(kind, FileKind::Text as i64);
        assert_eq!(content, "hola mundo\n");
    }

    #[test]
    fn archive_entries_are_rows_of_their_own() {
        let root = crate::test_util::TempPath::new("index-archives");
        fs::create_dir_all(&*root).unwrap();
        let zip = crate::content::office::tests::package(&[(
            "src/a.rs",
            "fn a() {}
",
        )]);
        fs::write(root.join("b.zip"), zip).unwrap();
        let report = update(&root, None).unwrap();
        assert_eq!(report.added, 2);
        let conn = Connection::open(&report.db).unwrap();
        let content: String = conn
            .query_row(
                "SELECT content FROM files WHERE path = 'b.zip/src/a.rs'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            content,
            "fn a() {}
"
        );
        assert_eq!(update(&root, None).unwrap().unchanged, 2);
    }
}
