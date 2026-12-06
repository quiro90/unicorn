//! Lectura del índice durante `search`: estado de cada archivo, preselección FTS
//! y esquemas estructurales guardados.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Result;
use rusqlite::types::Type;
use rusqlite::{Connection, Row, params};

use super::schema::open_read_only;
use super::{FileKind, absolute, key_of};
use crate::content::FileText;
use crate::model::Query;
use crate::prefilter::Prefilter;
use crate::syntax::{Def, Outline, Structure};
use crate::walk::SourceFile;

/// Si lo que hay guardado de un archivo sigue valiendo (misma fecha y tamaño).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    Fresh {
        id: i64,
        kind: FileKind,
    },
    /// Está en el índice con otra fecha o tamaño.
    Modified,
    /// No está en el índice.
    New,
}

impl FileState {
    pub fn is_stale(self) -> bool {
        !matches!(self, FileState::Fresh { .. })
    }
}

/// Fila de `files` que importa para comparar con el disco.
struct IndexedRow {
    id: i64,
    size: i64,
    mtime: i64,
    kind: FileKind,
}

/// Base abierta en solo lectura.
pub struct Index {
    pub(super) conn: Connection,
    root: PathBuf,
}

impl Index {
    pub fn open(db: &Path) -> Result<Index> {
        let (conn, root) = open_read_only(db)?;
        conn.execute_batch("BEGIN")?;
        Ok(Index {
            conn,
            root: PathBuf::from(root),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Todas las rutas buscadas están dentro del proyecto indexado.
    pub fn covers(&self, q: &Query) -> bool {
        q.paths.iter().all(|p| absolute(p).starts_with(&self.root))
    }

    /// Estado de cada archivo del recorrido, en el mismo orden. Solo compara
    /// metadatos (tamaño y fecha): no lee ningún archivo.
    pub fn classify(&self, files: &[SourceFile]) -> Result<Vec<FileState>> {
        let rows = self.rows()?;
        Ok(files
            .iter()
            .map(
                |f| match key_of(&self.root, &f.abs).and_then(|k| rows.get(&k)) {
                    Some(r) if r.size == to_i64(f.size) && r.mtime == f.mtime => FileState::Fresh {
                        id: r.id,
                        kind: r.kind,
                    },
                    Some(_) => FileState::Modified,
                    None => FileState::New,
                },
            )
            .collect())
    }

    fn rows(&self) -> Result<HashMap<String, IndexedRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, id, size, mtime, kind FROM files")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                IndexedRow {
                    id: r.get(1)?,
                    size: r.get(2)?,
                    mtime: r.get(3)?,
                    kind: FileKind::from_i64(r.get(4)?),
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Archivos cuyo texto puede cumplir el prefiltro; `None` si no hay
    /// preselección posible (pasan todos).
    pub fn matching(&self, prefilter: &Prefilter) -> Result<Option<HashSet<i64>>> {
        let Some(query) = prefilter.fts_query() else {
            return Ok(None);
        };
        if let Some(stems) = prefilter.stem_query() {
            let mut stmt = self.conn.prepare_cached(
                "SELECT rowid FROM fts WHERE fts MATCH ?1
                 UNION SELECT rowid FROM fts_stems WHERE fts_stems MATCH ?2",
            )?;
            let ids = stmt
                .query_map(params![query, stems], |r| r.get(0))?
                .collect::<rusqlite::Result<HashSet<i64>>>()?;
            return Ok(Some(ids));
        }
        let mut stmt = self
            .conn
            .prepare_cached("SELECT rowid FROM fts WHERE fts MATCH ?1")?;
        let ids = stmt
            .query_map(params![query], |r| r.get(0))?
            .collect::<rusqlite::Result<HashSet<i64>>>()?;
        Ok(Some(ids))
    }

    pub(crate) fn text(&self, id: i64) -> Result<String> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT content FROM files WHERE id = ?1")?;
        Ok(stmt.query_row(params![id], |row| row.get(0))?)
    }

    /// Texto y esquema guardados para los archivos seleccionados.
    pub fn load(&self, ids: &[i64]) -> Result<HashMap<i64, FileText>> {
        let mut outlines = self.outlines(ids)?;
        let list = serde_json::to_string(ids)?;
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, content, has_outline, line_tokens
             FROM files WHERE id IN (SELECT value FROM json_each(?1))",
        )?;
        let rows = stmt.query_map(params![list], |r| {
            let id = r.get(0)?;
            let has_outline = r.get::<_, bool>(2)?;
            let outline = has_outline.then(|| Arc::new(outlines.remove(&id).unwrap_or_default()));
            Ok((
                id,
                FileText {
                    text: r.get(1)?,
                    structure: Structure::Known(outline),
                    line_tokens: r.get(3)?,
                    converted: None,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Esquemas estructurales guardados de los archivos `ids`, en una sola consulta.
    fn outlines(&self, ids: &[i64]) -> Result<HashMap<i64, Outline>> {
        let list = serde_json::to_string(ids)?;
        let mut outlines: HashMap<i64, Outline> = HashMap::new();
        let mut defs = self.conn.prepare_cached(
            "SELECT file_id, start_row, end_row, decl_row, name, symbol, kind, signature,
                    is_test, has_children
             FROM chunks WHERE file_id IN (SELECT value FROM json_each(?1))
             ORDER BY file_id, ord",
        )?;
        let rows = defs.query_map(params![list], |r| Ok((r.get::<_, i64>(0)?, def_from(r)?)))?;
        for row in rows {
            let (id, def) = row?;
            outlines.entry(id).or_default().defs.push(def);
        }
        let mut headers = self.conn.prepare_cached(
            "SELECT file_id, start_row, end_row
             FROM headers WHERE file_id IN (SELECT value FROM json_each(?1))
             ORDER BY file_id, ord",
        )?;
        let rows = headers.query_map(params![list], |r| {
            Ok((r.get::<_, i64>(0)?, (row_usize(r, 1)?, row_usize(r, 2)?)))
        })?;
        for row in rows {
            let (id, header) = row?;
            outlines.entry(id).or_default().headers.push(header);
        }
        Ok(outlines)
    }
}

/// Definición de una fila de `defs` (columnas 1 a 9).
fn def_from(r: &Row) -> rusqlite::Result<Def> {
    Ok(Def {
        start: row_usize(r, 1)?,
        end: row_usize(r, 2)?,
        decl: row_usize(r, 3)?,
        name: r.get(4)?,
        symbol: r.get(5)?,
        kind: r.get(6)?,
        signature: r.get(7)?,
        is_test: r.get(8)?,
        has_children: r.get(9)?,
    })
}

/// Entero no negativo de la columna `i` (SQLite guarda enteros con signo).
fn row_usize(r: &Row, i: usize) -> rusqlite::Result<usize> {
    let n: i64 = r.get(i)?;
    usize::try_from(n)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(i, Type::Integer, Box::new(e)))
}

fn to_i64(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}
