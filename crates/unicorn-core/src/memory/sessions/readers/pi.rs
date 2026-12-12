//! Pi: `<PI_CODING_AGENT_DIR o ~/.pi/agent>/sessions/<carpeta>/<fecha>_<id>.jsonl`, versiones 2 y 3
//! del formato. La primera línea trae `id`, `cwd` y `parentSession`; el resto es un árbol por `id`
//! y `parentId`. `/fork` y `/clone` copian las entradas con su ID y su fecha a otro archivo.
use std::io::Result;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::super::transcript::{Conversation, SessionInfo, Transcript};
use super::json::non_empty_str;
use super::{tree, unsupported};
use crate::memory::history::{Agent, Env, Source, collect, read_lines};

pub fn sources(home: &Path, env: Env) -> Vec<Source> {
    let root = env("PI_CODING_AGENT_DIR").unwrap_or_else(|| home.join(".pi").join("agent"));
    let mut out = Vec::new();
    collect(Agent::Pi, &root.join("sessions"), 1, &|_| true, &mut out);
    out
}

pub fn read(path: &Path) -> Result<Transcript> {
    let chunk = read_lines(path, 0)?;
    let mut entries = chunk
        .lines
        .iter()
        .filter_map(|(_, line)| serde_json::from_str::<Value>(line).ok());
    let header = entries.next().ok_or_else(|| unsupported("Pi session"))?;
    if !matches!(header.get("version").and_then(Value::as_u64), Some(2 | 3)) {
        return Err(unsupported("Pi session version"));
    }
    let id = non_empty_str(header.get("id")).ok_or_else(|| unsupported("Pi session"))?;
    let parent = header.get("parentSession").and_then(Value::as_str);
    let session = SessionInfo::registered(id).linked(Agent::Pi, parent.and_then(session_in_name));
    let cwd = non_empty_str(header.get("cwd")).map(PathBuf::from);
    let conversation = Conversation::new(session, cwd.unwrap_or_default());
    Ok(tree::conversation(conversation, entries))
}

/// El ID de una sesión por el nombre de su archivo, que puede ya no existir.
fn session_in_name(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?.strip_suffix(".jsonl")?;
    let (_, id) = name.split_once('_')?;
    Some(id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parent_session_is_in_its_file_name() {
        let windows = r"C:\u\.pi\agent\sessions\--r--\2026-12-01T10-00-00-000Z_abc.jsonl";
        assert_eq!(session_in_name(windows).as_deref(), Some("abc"));
        assert_eq!(session_in_name("/s/2026_a_b.jsonl").as_deref(), Some("a_b"));
        assert_eq!(session_in_name("/s/otro.txt"), None);
    }
}
