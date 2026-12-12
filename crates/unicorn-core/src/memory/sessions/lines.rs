//! Lo que se sabe de una línea guardada además de su texto: las otras veces que se dijo y si tiene
//! respaldo en la conversación. Lo comparten los temas, `recall` y el análisis de repetidas.
use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

/// Una vez que se dijo algo.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Origin {
    /// Fecha ISO, o vacía si se desconoce.
    pub at: String,
    pub agent: String,
    pub session: String,
}

/// Por línea, las apariciones que recibió al combinarse con otras.
pub(super) type Combined = HashMap<i64, Vec<Origin>>;

/// Las apariciones combinadas de las líneas de un tema, o de todos: quien recorre varios temas
/// las lee una sola vez.
pub(super) fn combined_origins(c: &Connection, topic: Option<i64>) -> rusqlite::Result<Combined> {
    let mut out = Combined::new();
    let mut stmt = c.prepare(
        "SELECT o.line, o.at, o.agent, o.session FROM line_origins o JOIN lines l ON o.line = l.id
         WHERE ?1 IS NULL OR l.topic = ?1 ORDER BY o.at, o.id",
    )?;
    let mut rows = stmt.query([topic])?;
    while let Some(r) = rows.next()? {
        out.entry(r.get(0)?).or_default().push(Origin {
            at: r.get(1)?,
            agent: r.get(2)?,
            session: r.get(3)?,
        });
    }
    Ok(out)
}

/// `true` si una línea no tiene respaldo: la marcó una copia combinada, o contiene alguno de los
/// `fragments` de su nota que no se encontraron en la conversación.
pub(super) fn is_unverified(marked: bool, text: &str, fragments: &[String]) -> bool {
    marked || fragments.iter().any(|f| text.contains(f.as_str()))
}
