//! Los clientes cuyos historiales lee la memoria de sesiones, siempre desde el disco y en solo
//! lectura. Cada módulo sabe dónde guarda su cliente (`sources`) y cómo se lee (`read`); acá se
//! elige el lector. Para sumar un cliente: su módulo, su `Agent` y sus casos en `discover` y `read`.
//!
//! Hay dos maneras de leer. Los historiales que solo crecen (`jsonl` y `opencode`) siguen desde
//! donde quedaron. Los que guardan un árbol, se reescriben o reparten un mensaje en eventos se
//! releen enteros con `transcript::Conversation`, y la identidad de los mensajes aparta lo conocido.
//!
//! Un historial ilegible, a medio escribir o de una versión desconocida es un error: no se anota
//! y se reintenta en la próxima corrida.
pub(super) mod agents;
pub(super) mod claude;
mod cline;
mod codex;
mod cursor;
mod daex;
mod hermes;
mod json;
mod jsonl;
mod openclaw;
mod opencode;
mod pi;
mod sqlite;
mod tree;
mod vscode;
mod zed;
pub(super) mod zstd;

use std::io::{Error, Result};
use std::path::{Path, PathBuf};

use super::transcript::Transcript;
use crate::memory::explore::modified;
use crate::memory::history::{self, Agent, Env, Location, Source};

/// Los historiales de todos los clientes. Uno que no está instalado no aporta nada; un archivo que
/// no se reconoce se saltea al leerlo.
pub fn discover(home: &Path, env: Env) -> Vec<Source> {
    let mut out = Vec::new();
    history::claude(home, &mut out);
    history::codex(home, env, &mut out);
    let clients: [fn(&Path, Env) -> Vec<Source>; 10] = [
        agents::sources,
        opencode::sources,
        pi::sources,
        cline::sources,
        hermes::sources,
        openclaw::sources,
        vscode::sources,
        cursor::sources,
        daex::sources,
        zed::sources,
    ];
    out.extend(clients.iter().flat_map(|find| find(home, env)));
    out.sort_by_cached_key(Source::key);
    out
}

/// Lee `source` desde `offset`: sus mensajes con texto, hasta dónde se leyó y la sesión. Nombra
/// todos los agentes para que uno nuevo sin lector no compile.
pub fn read(source: &Source, offset: u64) -> Result<Transcript> {
    let agent = source.agent;
    match &source.location {
        Location::File(path) => match agent {
            Agent::Claude | Agent::Qoder => claude::read(agent, path, offset),
            Agent::Codex => codex::read(path, offset),
            Agent::Qwen
            | Agent::Copilot
            | Agent::MiniMax
            | Agent::Gemini
            | Agent::Cursor
            | Agent::Antigravity => agents::read(agent, path, offset),
            Agent::Pi => pi::read(path),
            Agent::Cline => cline::read(path),
            Agent::VsCode => vscode::read(path),
            Agent::Daex => daex::read(path),
            Agent::OpenCode | Agent::Hermes | Agent::OpenClaw | Agent::Zed => {
                Err(unsupported("history file"))
            }
        },
        Location::Session(session) => match agent {
            Agent::OpenCode => opencode::read(session, offset),
            Agent::Hermes => hermes::read(session),
            Agent::OpenClaw => openclaw::read(session),
            Agent::Cursor => cursor::read(session),
            Agent::Zed => zed::read(session),
            Agent::Claude
            | Agent::Codex
            | Agent::Qoder
            | Agent::Qwen
            | Agent::Copilot
            | Agent::MiniMax
            | Agent::Gemini
            | Agent::Antigravity
            | Agent::Pi
            | Agent::Cline
            | Agent::VsCode
            | Agent::Daex => Err(unsupported("history database")),
        },
    }
}

/// Tamaño y fecha de un historial, para saber si cambió; `None` si ya no está.
pub fn stamp(source: &Source) -> Option<(u64, u64)> {
    match &source.location {
        Location::File(path) => {
            let meta = std::fs::metadata(path).ok()?;
            Some((meta.len(), modified(path)))
        }
        Location::Session(session) => Some((session.size, session.modified)),
    }
}

/// Huella del comienzo del historial: si cambia, se reemplazó y se relee entero. La sesión de una
/// base nunca se reemplaza: su ID no cambia.
pub fn head_hash(source: &Source) -> u64 {
    match &source.location {
        Location::File(path) => history::head_hash(path),
        Location::Session(session) => xxhash_rust::xxh3::xxh3_64(session.id.as_bytes()),
    }
}

fn unsupported(what: &str) -> Error {
    Error::other(format!("unsupported {what}"))
}

/// Lo que contiene `dir`; nada si no existe.
fn children(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect()
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::history::discover_for_files;
    use crate::test_util::TempPath;

    fn touch(root: &Path, rel: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }

    #[test]
    fn discover_finds_every_agent_and_only_their_histories() {
        let tmp = TempPath::new("mem-hist-agents");
        let home = tmp.join("home");
        for rel in [
            ".claude/projects/p/a.jsonl",
            ".codex/sessions/2026/12/04/b.jsonl",
            ".codex-trabajo/sessions/2026/12/04/c.jsonl",
            ".qoder/projects/p/d.jsonl",
            ".qoder/projects/p/d/subagents/agent-1.jsonl",
            ".qwen/projects/p/chats/e.jsonl",
            ".qwen/projects/p/chats/archive/viejo.jsonl",
            ".copilot/session-state/s1/events.jsonl",
            ".copilot/session-state/s1/checkpoints/x.jsonl",
            ".copilot/session-state/s0.jsonl",
            ".minimax/v2/sessions/2026/12/01/s/messages.jsonl",
            ".minimax/v2/sessions/2026/12/01/s/snapshots/g.jsonl",
            ".gemini/tmp/p/chats/session-1.jsonl",
            ".gemini/tmp/p/chats/checkpoint-a.jsonl",
            ".cursor/projects/p/agent-transcripts/t.jsonl",
            ".gemini/antigravity/brain/c1/.system_generated/logs/transcript.jsonl",
            ".gemini/antigravity/brain/c1/.system_generated/logs/transcript_full.jsonl",
            ".pi/agent/sessions/--p--/2026_s.jsonl",
            ".cline/data/sessions/c/c.messages.json",
            ".cline/data/sessions/c/explorador.messages.json",
            ".config/Code/User/workspaceStorage/w/chatSessions/v.jsonl",
            ".config/Code/User/workspaceStorage/w/chatSessions/viejo.json",
            "Library/Application Support/Code/User/workspaceStorage/w/chatSessions/m.jsonl",
        ] {
            touch(&home, rel);
        }
        let found = discover(&home, &|_: &str| None);
        let count = |a: Agent| found.iter().filter(|s| s.agent == a).count();
        assert_eq!(count(Agent::Claude), 1);
        assert_eq!(count(Agent::Codex), 2);
        for agent in [
            Agent::Qoder,
            Agent::Qwen,
            Agent::MiniMax,
            Agent::Gemini,
            Agent::Cursor,
            Agent::Antigravity,
            Agent::Pi,
            Agent::Cline,
        ] {
            assert_eq!(count(agent), 1, "{agent:?}");
        }
        assert_eq!(count(Agent::VsCode), 2, "Linux y macOS");
        assert_eq!(count(Agent::Copilot), 2, "events.jsonl y el formato viejo");
        // la memoria de archivos sigue con Claude Code y Codex
        let files = discover_for_files(&home);
        assert!(
            files
                .iter()
                .all(|s| matches!(s.agent, Agent::Claude | Agent::Codex))
        );
    }

    #[test]
    fn environment_variables_move_an_agent_without_repeating_codex() {
        let tmp = TempPath::new("mem-hist-env");
        let home = tmp.join("home");
        touch(&home, ".codex/sessions/2026/12/04/a.jsonl");
        touch(&tmp, "otro-codex/sessions/2026/12/04/b.jsonl");
        touch(&tmp, "qwen-aparte/projects/p/chats/c.jsonl");
        let elsewhere = tmp.join("otro-codex");
        let qwen = tmp.join("qwen-aparte");
        let codex_home = home.join(".codex");
        let env = |name: &str| match name {
            "CODEX_HOME" => Some(elsewhere.clone()),
            "QWEN_HOME" => Some(qwen.clone()),
            _ => None,
        };
        let found = discover(&home, &env);
        assert_eq!(found.iter().filter(|s| s.agent == Agent::Codex).count(), 2);
        assert_eq!(found.iter().filter(|s| s.agent == Agent::Qwen).count(), 1);
        // CODEX_HOME apuntando a ~/.codex no la cuenta dos veces
        let same = |name: &str| (name == "CODEX_HOME").then(|| codex_home.clone());
        assert_eq!(discover(&home, &same).len(), 1);
    }
}
