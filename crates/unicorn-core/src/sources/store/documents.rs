//! Índice persistente de lo que ya se trajo de fuentes externas: ref, fuente, título,
//! descripción y, si se leyó, el contenido extraído. Un FTS5 trigram (como `index/`) busca
//! sobre los tres textos.
//!
//! Nunca se guarda contenido local del proyecto. El tamaño total tiene un tope; al
//! superarlo se expulsan los documentos menos usados (LRU por `used_at`).
use anyhow::Result;
use rusqlite::params;

use super::{Store, now_millis};
use crate::sources::Opened;
use crate::tokenize::unique_tokens;
use crate::{Candidate, Origin};

/// Tope por defecto del índice de documentos.
pub const DEFAULT_LIMIT: u64 = 100 * 1024 * 1024;

/// Documentos que devuelve una consulta como máximo.
const MAX_HITS: usize = 50;

/// Largo (en caracteres) de la descripción que se arma con el comienzo de un documento leído
/// sin búsqueda previa.
const SNIPPET_CHARS: usize = 300;

/// Un trigram necesita 3 caracteres: los términos más cortos no se pueden buscar.
const MIN_TERM_CHARS: usize = 3;

/// El FTS referencia a `documents` (sin duplicar el texto) y los triggers lo mantienen al día.
/// `size` cuenta los bytes de los tres textos y alimenta el tope.
pub(super) const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS documents (
    id          INTEGER PRIMARY KEY,
    ref         TEXT NOT NULL UNIQUE,
    source      TEXT NOT NULL,
    url         TEXT,
    title       TEXT NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    content     TEXT NOT NULL DEFAULT '',
    used_at     INTEGER NOT NULL,
    size        INTEGER GENERATED ALWAYS AS (
        length(CAST(title AS BLOB)) + length(CAST(description AS BLOB)) + length(CAST(content AS BLOB))
    ) STORED
);
CREATE INDEX IF NOT EXISTS documents_source ON documents (source);
CREATE INDEX IF NOT EXISTS documents_used ON documents (used_at);

CREATE VIRTUAL TABLE IF NOT EXISTS documents_fts USING fts5(
    title, description, content,
    content = 'documents',
    content_rowid = 'id',
    tokenize = 'trigram'
);

CREATE TRIGGER IF NOT EXISTS documents_insert AFTER INSERT ON documents BEGIN
    INSERT INTO documents_fts (rowid, title, description, content)
    VALUES (new.id, new.title, new.description, new.content);
END;
CREATE TRIGGER IF NOT EXISTS documents_delete AFTER DELETE ON documents BEGIN
    INSERT INTO documents_fts (documents_fts, rowid, title, description, content)
    VALUES ('delete', old.id, old.title, old.description, old.content);
END;
-- tocar `used_at` no reindexa: solo cuenta cambiar alguno de los textos
CREATE TRIGGER IF NOT EXISTS documents_update AFTER UPDATE OF title, description, content ON documents
WHEN old.title IS NOT new.title OR old.description IS NOT new.description OR old.content IS NOT new.content
BEGIN
    INSERT INTO documents_fts (documents_fts, rowid, title, description, content)
    VALUES ('delete', old.id, old.title, old.description, old.content);
    INSERT INTO documents_fts (rowid, title, description, content)
    VALUES (new.id, new.title, new.description, new.content);
END;";

/// Fuente (nombre de la fuente web o del servidor MCP) y URL de un origen externo; el
/// proyecto local no se indexa.
fn external(origin: &Origin) -> Option<(&str, Option<&str>)> {
    match origin {
        Origin::Local { .. } => None,
        Origin::Web { source, .. } => Some((source, None)),
        Origin::Mcp { server, url, .. } => Some((server, url.as_deref())),
    }
}

/// Reconstruye el origen de una fila: la referencia lleva la URL (web) o el id (MCP).
fn origin_of(reference: &str, source: &str, url: Option<String>) -> Option<Origin> {
    if let Some(url) = reference.strip_prefix("web:") {
        return Some(Origin::Web {
            source: source.to_owned(),
            url: url.to_owned(),
        });
    }
    let id = reference.strip_prefix(&format!("mcp:{source}:"))?;
    Some(Origin::Mcp {
        server: source.to_owned(),
        id: id.to_owned(),
        url,
    })
}

/// Consulta FTS: los términos de más de 2 caracteres, entre comillas y unidos con OR.
fn match_expression(text: &str) -> Option<String> {
    let terms: Vec<String> = unique_tokens(text)
        .into_iter()
        .filter(|t| t.chars().count() >= MIN_TERM_CHARS)
        .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" OR "))
}

impl Store {
    /// Guarda los candidatos que devolvió una fuente (título y descripción). Lo local se
    /// ignora y un documento ya indexado conserva su contenido leído.
    pub fn index_candidates<'a>(
        &self,
        candidates: impl IntoIterator<Item = &'a Candidate>,
    ) -> Result<()> {
        let conn = self.conn();
        let tx = conn.unchecked_transaction()?;
        {
            let mut upsert = tx.prepare_cached(
                "INSERT INTO documents (ref, source, url, title, description, used_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (ref) DO UPDATE SET
                    source = excluded.source, url = excluded.url, title = excluded.title,
                    description = excluded.description, used_at = excluded.used_at",
            )?;
            for c in candidates {
                let Some((source, url)) = external(&c.origin) else {
                    continue;
                };
                upsert.execute(params![
                    c.origin.reference().to_string(),
                    source,
                    url,
                    c.symbol.as_deref().unwrap_or_default(),
                    c.content,
                    now_millis(),
                ])?;
            }
        }
        self.evict(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Guarda el contenido extraído de un documento que se leyó (web o MCP). Sin búsqueda
    /// previa, la descripción es el comienzo del texto.
    pub fn index_opened(&self, opened: &Opened) -> Result<()> {
        let Some((source, url)) = external(&opened.origin) else {
            return Ok(());
        };
        let content = &opened.document.content;
        let snippet: String = content.chars().take(SNIPPET_CHARS).collect();
        let conn = self.conn();
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO documents (ref, source, url, title, description, content, used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (ref) DO UPDATE SET
                content = excluded.content, used_at = excluded.used_at,
                title = CASE WHEN excluded.title <> '' THEN excluded.title ELSE title END",
            params![
                opened.origin.reference().to_string(),
                source,
                url,
                opened.document.title.as_deref().unwrap_or_default(),
                snippet,
                content,
                now_millis(),
            ],
        )?;
        self.evict(&tx)?;
        tx.commit()?;
        Ok(())
    }

    /// Documentos indexados de `source` que coinciden con `text`, del mejor al peor. Los
    /// devueltos cuentan como usados.
    pub fn search_documents(&self, source: &str, text: &str) -> Result<Vec<Candidate>> {
        let Some(expression) = match_expression(text) else {
            return Ok(vec![]);
        };
        let conn = self.conn();
        let mut select = conn.prepare_cached(
            "SELECT d.id, d.ref, d.url, d.title, d.description
             FROM documents_fts JOIN documents d ON d.id = documents_fts.rowid
             WHERE documents_fts MATCH ?1 AND d.source = ?2
             ORDER BY bm25(documents_fts, 2.0, 1.0, 0.5) LIMIT ?3",
        )?;
        let rows = select.query_map(params![expression, source, MAX_HITS], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        let (mut ids, mut found) = (vec![], vec![]);
        for row in rows {
            let (id, reference, url, title, description) = row?;
            if let Some(origin) = origin_of(&reference, source, url) {
                ids.push(id);
                found.push(Candidate::external(origin, title, description));
            }
        }
        let mut touch = conn.prepare_cached("UPDATE documents SET used_at = ?1 WHERE id = ?2")?;
        for id in ids {
            touch.execute(params![now_millis(), id])?;
        }
        Ok(found)
    }

    /// Vacía el índice de documentos (la caché y la salud no se tocan).
    pub fn clear_documents(&self) -> Result<()> {
        self.conn().execute("DELETE FROM documents", [])?;
        Ok(())
    }

    /// Cantidad de documentos indexados.
    pub fn document_count(&self) -> Result<usize> {
        Ok(self
            .conn()
            .query_row("SELECT count(*) FROM documents", [], |row| row.get(0))?)
    }

    /// Si el índice supera el tope, expulsa los menos usados hasta volver a entrar.
    fn evict(&self, tx: &rusqlite::Transaction<'_>) -> Result<()> {
        let total: i64 =
            tx.query_row("SELECT coalesce(sum(size), 0) FROM documents", [], |row| {
                row.get(0)
            })?;
        let mut excess = total - i64::try_from(self.document_limit).unwrap_or(i64::MAX);
        if excess <= 0 {
            return Ok(());
        }
        let mut oldest = tx.prepare("SELECT id, size FROM documents ORDER BY used_at, id")?;
        let mut evicted = vec![];
        for row in oldest.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))? {
            let (id, size) = row?;
            evicted.push(id);
            excess -= size;
            if excess <= 0 {
                break;
            }
        }
        for id in evicted {
            tx.execute("DELETE FROM documents WHERE id = ?1", [id])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::sources::Document;

    fn store() -> Store {
        Store::open(Path::new(":memory:")).unwrap()
    }

    fn web(source: &str, url: &str, title: &str, description: &str) -> Candidate {
        let origin = Origin::Web {
            source: source.into(),
            url: url.into(),
        };
        Candidate::external(origin, title.into(), description.into())
    }

    fn urls(found: &[Candidate]) -> Vec<&str> {
        found.iter().map(|c| c.origin.path()).collect()
    }

    #[test]
    fn candidates_are_searchable_by_source() {
        let store = store();
        store
            .index_candidates(&[
                web("wiki", "https://a.dev/rust", "Rust language", "systems"),
                web(
                    "wiki",
                    "https://a.dev/go",
                    "Go language",
                    "garbage collected",
                ),
                web("otra", "https://b.dev/rust", "Rust book", "guide"),
            ])
            .unwrap();
        let found = store.search_documents("wiki", "rust").unwrap();
        assert_eq!(urls(&found), ["https://a.dev/rust"]);
        assert_eq!(found[0].symbol.as_deref(), Some("Rust language"));
        assert_eq!(found[0].content, "systems");
        // el trigram busca por subcadena y sin distinguir mayúsculas
        assert_eq!(store.search_documents("wiki", "GUAGE").unwrap().len(), 2);
        // con términos de menos de 3 caracteres no hay consulta posible
        assert!(store.search_documents("wiki", "go").unwrap().is_empty());
    }

    #[test]
    fn local_candidates_are_never_indexed() {
        let store = store();
        let local = Candidate::external(
            Origin::local("src/a.rs", 1, 3),
            "secreto".into(),
            "x".into(),
        );
        store.index_candidates(&[local]).unwrap();
        assert_eq!(store.document_count().unwrap(), 0);
    }

    #[test]
    fn mcp_documents_keep_their_id_and_url() {
        let store = store();
        let origin = Origin::Mcp {
            server: "jira".into(),
            id: "T:1".into(),
            url: Some("https://jira/T-1".into()),
        };
        let candidate = Candidate::external(origin.clone(), "Ticket".into(), "bug".into());
        store.index_candidates(&[candidate]).unwrap();
        let found = store.search_documents("jira", "ticket").unwrap();
        assert_eq!(found[0].origin, origin);
    }

    #[test]
    fn a_read_adds_content_and_a_new_search_keeps_it() {
        let store = store();
        let page = web("wiki", "https://a.dev/x", "Pagina", "resumen");
        store.index_candidates([&page]).unwrap();
        let origin = page.origin.clone();
        let opened = Opened {
            document: Document {
                reference: origin.reference(),
                title: Some("Pagina".into()),
                content: "contiene la palabra zarigueya".into(),
            },
            origin,
            warnings: vec![],
        };
        store.index_opened(&opened).unwrap();
        let found = store.search_documents("wiki", "zarigueya").unwrap();
        assert_eq!(urls(&found), ["https://a.dev/x"]);
        // volver a ver el candidato no borra el contenido leído
        store.index_candidates([&page]).unwrap();
        assert_eq!(
            store.search_documents("wiki", "zarigueya").unwrap().len(),
            1
        );
        assert_eq!(store.document_count().unwrap(), 1);
    }

    #[test]
    fn exceeding_the_limit_evicts_the_least_recently_used() {
        let store = store().with_document_limit(300);
        let doc = |n: usize| {
            web(
                "wiki",
                &format!("https://a.dev/{n}"),
                "rust",
                &"d".repeat(100),
            )
        };
        store.index_candidates([&doc(0), &doc(1)]).unwrap();
        // volver a ver el 0 lo salva: el menos usado pasa a ser el 1
        let tick = || std::thread::sleep(std::time::Duration::from_millis(5));
        tick();
        store.index_candidates([&doc(0)]).unwrap();
        tick();
        store.index_candidates([&doc(2)]).unwrap();

        let found = store.search_documents("wiki", "rust").unwrap();
        let mut kept = urls(&found);
        kept.sort_unstable();
        assert_eq!(kept, ["https://a.dev/0", "https://a.dev/2"]);
    }

    #[test]
    fn clear_empties_the_documents_and_the_search() {
        let store = store();
        store
            .index_candidates([&web("wiki", "https://a.dev/x", "rust", "x")])
            .unwrap();
        store.clear_documents().unwrap();
        assert_eq!(store.document_count().unwrap(), 0);
        assert!(store.search_documents("wiki", "rust").unwrap().is_empty());
    }
}
