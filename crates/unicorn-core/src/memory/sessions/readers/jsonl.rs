//! La lectura común de los historiales JSONL a los que el cliente solo les agrega líneas, una por
//! mensaje: se leen desde donde quedó la vez anterior. Qué dice cada línea lo sabe cada formato.
use std::io::Result;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::transcript::{self, Message, Part, Role, SessionInfo, SessionLink, Transcript};
use super::json::timestamp;
use crate::memory::history::read_lines;

/// Lo que aporta una línea del historial.
#[derive(Default)]
pub struct Parsed {
    pub cwd: Option<PathBuf>,
    pub message: Option<(Role, String)>,
    /// Fecha ISO si el formato no la guarda en `timestamp` como texto.
    pub at: Option<String>,
    pub msg_id: Option<String>,
    /// Sesión donde se escribió, si la línea la dice.
    pub origin_session: Option<String>,
    pub link: Option<SessionLink>,
}

/// Lee `path` desde `offset` (solo líneas completas). `cwd` es la carpeta de partida, si el
/// formato no la anota en cada línea. Las respuestas seguidas de la IA se unen en un mensaje.
pub fn read(
    path: &Path,
    offset: u64,
    mut session: SessionInfo,
    cwd: Option<PathBuf>,
    parse: impl Fn(&Value) -> Parsed,
) -> Result<Transcript> {
    let chunk = read_lines(path, offset)?;
    let mut cwd = cwd.unwrap_or_default();
    let mut messages: Vec<Message> = Vec::new();
    for (line_offset, raw) in &chunk.lines {
        let Ok(v) = serde_json::from_str::<Value>(raw) else {
            continue;
        };
        let parsed = parse(&v);
        if let Some(dir) = parsed.cwd {
            cwd = dir;
        }
        if let Some(link) = parsed.link.filter(|link| !session.links.contains(link)) {
            session.links.push(link);
        }
        let Some((role, text)) = parsed.message else {
            continue;
        };
        let part = Part {
            text,
            at: parsed.at.unwrap_or_else(|| timestamp(&v)),
            offset: *line_offset,
            origin_session: parsed
                .origin_session
                .unwrap_or_else(|| session.origin.clone()),
            msg_id: parsed.msg_id,
        };
        transcript::push(&mut messages, role, &cwd, part);
    }
    Ok(Transcript {
        session,
        messages,
        start: offset,
        end: chunk.end,
    })
}
