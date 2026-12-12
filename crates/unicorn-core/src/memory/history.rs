//! Historiales locales de los agentes: de cada turno, solo qué archivos se tocaron y qué se
//! buscó antes (como huella de palabras). Nunca el texto de la conversación.
//!
//! Formatos confirmados en Windows (2026-12-04): Claude Code guarda JSONL por proyecto en
//! `~/.claude*/projects/<proyecto>/*.jsonl` (`cwd` por línea, `tool_use` con `file_path`,
//! `pattern` o `command`); Codex guarda JSONL por fecha en `~/.codex/sessions/` (`cwd` en
//! `session_meta` y `turn_context`, llamadas con argumentos en texto). Un formato que no se
//! reconoce se saltea sin cortar la exploración.
//!
//! La memoria de sesiones reutiliza cómo se nombra un historial (`Source`) y cómo se buscan y leen
//! sus archivos; los demás agentes los ubica y los lee ella, en `sessions/readers/`.
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::Value;

/// De qué agente es un historial. La memoria de archivos lee solo Claude Code y Codex
/// (`discover_for_files`); la de sesiones, todos (`sessions::readers::discover`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
    Qoder,
    Qwen,
    Copilot,
    MiniMax,
    Gemini,
    Cursor,
    Antigravity,
    OpenCode,
    Pi,
    Cline,
    Hermes,
    OpenClaw,
    /// Copilot Chat de VS Code; `Copilot` es Copilot CLI.
    VsCode,
    Daex,
    Zed,
}

impl Agent {
    /// Nombre corto que queda en las notas.
    pub fn name(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::Qoder => "qoder",
            Agent::Qwen => "qwen",
            Agent::Copilot => "copilot",
            Agent::MiniMax => "minimax",
            Agent::Gemini => "gemini",
            Agent::Cursor => "cursor",
            Agent::Antigravity => "antigravity",
            Agent::OpenCode => "opencode",
            Agent::Pi => "pi",
            Agent::Cline => "cline",
            Agent::Hermes => "hermes",
            Agent::OpenClaw => "openclaw",
            Agent::VsCode => "vscode",
            Agent::Daex => "daex",
            Agent::Zed => "zed",
        }
    }
}

/// Variables de entorno que mueven la carpeta de un agente. Se inyectan para que los tests no
/// lean el entorno real.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<PathBuf>;

/// Las variables del proceso (vacías cuentan como ausentes).
pub fn real_env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Un historial encontrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub agent: Agent,
    pub location: Location,
}

/// Dónde está un historial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    File(PathBuf),
    Session(DbSession),
}

/// Una sesión dentro de una base SQLite. Su tamaño y su fecha llegan con el listado de la base:
/// así una pasada sin cambios no la abre otra vez por cada sesión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbSession {
    pub db: PathBuf,
    pub id: String,
    /// Crece con cada mensaje; no son necesariamente bytes.
    pub size: u64,
    /// Segundos Unix del último cambio.
    pub modified: u64,
}

impl Source {
    pub fn file(agent: Agent, path: PathBuf) -> Self {
        Source {
            agent,
            location: Location::File(path),
        }
    }

    pub fn session(agent: Agent, session: DbSession) -> Self {
        Source {
            agent,
            location: Location::Session(session),
        }
    }

    /// El archivo que se lee: el historial o la base que lo contiene.
    pub fn path(&self) -> &Path {
        match &self.location {
            Location::File(path) => path,
            Location::Session(session) => &session.db,
        }
    }

    /// Lo que identifica al historial en las memorias.
    pub fn key(&self) -> String {
        match &self.location {
            Location::File(path) => path.to_string_lossy().into_owned(),
            Location::Session(session) => format!("{}#{}", session.db.display(), session.id),
        }
    }
}

/// Un paso de un turno, en orden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Una búsqueda, como huella de palabras.
    Search(Vec<u32>),
    /// Un archivo leído o editado (ruta absoluta, existe).
    Touch(PathBuf),
}

/// Lo que se hizo entre un mensaje del usuario y el siguiente.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Turn {
    pub cwd: PathBuf,
    pub steps: Vec<Step>,
}

/// Tokens que se miran como mucho por cada texto de una herramienta (un parche largo no debe
/// costar miles de consultas al disco).
const MAX_TOKENS: usize = 2_000;
/// Bytes del comienzo que identifican un historial (si cambian, se reemplazó y se relee).
const HEAD_BYTES: usize = 4096;

/// Historiales de la memoria de archivos: Claude Code (todas las carpetas `~/.claude*`, que son
/// perfiles) y Codex (`~/.codex*`).
pub fn discover_for_files(home: &Path) -> Vec<Source> {
    let mut out = Vec::new();
    claude(home, &mut out);
    codex(home, &|_: &str| None, &mut out);
    out.sort_by_cached_key(Source::key);
    out
}

pub(super) fn claude(home: &Path, out: &mut Vec<Source>) {
    for dir in dirs_starting(home, ".claude") {
        collect(Agent::Claude, &dir.join("projects"), 1, &|_| true, out);
    }
}

/// Codex: cada `~/.codex*` (perfiles) y `CODEX_HOME`, sin repetir la misma carpeta.
pub(super) fn codex(home: &Path, env: Env, out: &mut Vec<Source>) {
    let mut roots = dirs_starting(home, ".codex");
    if let Some(dir) = env("CODEX_HOME") {
        roots.push(dir);
    }
    for dir in distinct_dirs(roots) {
        collect(Agent::Codex, &dir.join("sessions"), 3, &|_| true, out);
    }
}

/// Las carpetas de `candidates` que existen, sin repetir la que llega por dos caminos (una variable
/// que apunta a la ubicación de siempre).
pub(super) fn distinct_dirs(candidates: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut seen = Vec::new();
    candidates
        .into_iter()
        .filter(|dir| dir.is_dir())
        .filter(|dir| {
            let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.clone());
            let new = !seen.contains(&real);
            if new {
                seen.push(real);
            }
            new
        })
        .collect()
}

/// Carpetas de `home` cuyo nombre empieza con `prefix`.
pub(super) fn dirs_starting(home: &Path, prefix: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(home) else {
        return vec![];
    };
    entries
        .filter_map(std::result::Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect()
}

pub(super) fn collect(
    agent: Agent,
    dir: &Path,
    depth: usize,
    keep: &dyn Fn(&Path) -> bool,
    out: &mut Vec<Source>,
) {
    jsonl_under(dir, depth, &mut |path| {
        if keep(&path) {
            out.push(Source::file(agent, path));
        }
    });
}

/// Archivos `.jsonl` hasta `depth` carpetas debajo de `dir`.
fn jsonl_under(dir: &Path, depth: usize, found: &mut impl FnMut(PathBuf)) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(std::result::Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                jsonl_under(&path, depth - 1, found);
            }
        } else if path.extension().is_some_and(|e| e == "jsonl") {
            found(path);
        }
    }
}

/// Hash del comienzo del archivo.
pub fn head_hash(path: &Path) -> u64 {
    let mut buf = vec![0; HEAD_BYTES];
    let n = std::fs::File::open(path)
        .and_then(|mut f| f.read(&mut buf))
        .unwrap_or(0);
    xxhash_rust::xxh3::xxh3_64(&buf[..n])
}

/// Lee `source` desde `offset` (solo líneas completas) y devuelve sus turnos y el offset nuevo.
pub fn read(source: &Source, offset: u64) -> std::io::Result<(Vec<Turn>, u64)> {
    let chunk = read_lines(source.path(), offset)?;
    let lines = chunk.lines.iter().map(|(_, l)| l.as_str());
    let turns = match source.agent {
        Agent::Claude => turns(lines, None, claude_line),
        Agent::Codex => turns(lines, codex_start_cwd(source.path(), offset), codex_line),
        // `discover_for_files` no los entrega: la memoria de archivos no los lee
        _ => vec![],
    };
    Ok((turns, chunk.end))
}

/// Las líneas nuevas de un historial, para las dos memorias.
pub(super) struct Chunk {
    /// Cada línea completa con el byte donde empieza (sin las copias `api-request`).
    pub lines: Vec<(u64, String)>,
    /// Hasta dónde se leyó.
    pub end: u64,
}

/// Lee `path` desde `offset`. Una línea a medio escribir queda para la próxima vez.
pub(super) fn read_lines(path: &Path, offset: u64) -> std::io::Result<Chunk> {
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let complete = bytes.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    let mut lines = Vec::new();
    let mut at = offset;
    for raw in bytes[..complete].split(|&b| b == b'\n') {
        let start = at;
        at += raw.len() as u64 + 1;
        // copias enteras del pedido a la API: pesadas y sin nada propio
        if raw.is_empty() || raw.starts_with(b"{\"type\":\"api-request") {
            continue;
        }
        lines.push((start, String::from_utf8_lossy(raw).into_owned()));
    }
    Ok(Chunk {
        lines,
        end: offset + complete as u64,
    })
}

/// Lo que aporta una línea.
#[derive(Debug, Default)]
struct Line {
    cwd: Option<PathBuf>,
    new_turn: bool,
    /// Textos de herramientas: en cada uno se buscan rutas.
    texts: Vec<String>,
    /// Rutas dadas como tales (`file_path`).
    files: Vec<String>,
    /// Búsquedas (patrón o comando).
    searches: Vec<String>,
}

fn turns<'a>(
    lines: impl Iterator<Item = &'a str>,
    cwd: Option<PathBuf>,
    parse: fn(&Value) -> Line,
) -> Vec<Turn> {
    let mut out: Vec<Turn> = Vec::new();
    let mut current = Turn {
        cwd: cwd.unwrap_or_default(),
        steps: vec![],
    };
    for raw in lines {
        let Ok(value) = serde_json::from_str::<Value>(raw) else {
            continue;
        };
        let line = parse(&value);
        if line.new_turn {
            let cwd = current.cwd.clone();
            out.push(std::mem::replace(&mut current, Turn { cwd, steps: vec![] }));
        }
        if let Some(cwd) = line.cwd {
            current.cwd = cwd;
        }
        if current.cwd.as_os_str().is_empty() {
            continue;
        }
        for search in &line.searches {
            let fp = crate::stats::fingerprint(search_words(search, &current.cwd));
            if !fp.is_empty() {
                current.steps.push(Step::Search(fp));
            }
        }
        for file in &line.files {
            if let Some(path) = existing(&current.cwd, file) {
                current.steps.push(Step::Touch(path));
            }
        }
        for text in &line.texts {
            for path in paths_in(text, &current.cwd) {
                current.steps.push(Step::Touch(path));
            }
        }
    }
    out.push(current);
    out.retain(|t| !t.steps.is_empty());
    out
}

fn claude_line(v: &Value) -> Line {
    let mut line = Line {
        cwd: v.get("cwd").and_then(Value::as_str).map(PathBuf::from),
        ..Line::default()
    };
    let content = v.pointer("/message/content");
    match v.get("type").and_then(Value::as_str) {
        // un mensaje del usuario con texto (no un resultado de herramienta) empieza un turno
        Some("user") => {
            line.new_turn = content.is_some_and(|c| {
                c.is_string()
                    || c.as_array().is_some_and(|parts| {
                        parts
                            .iter()
                            .any(|p| p.get("type").and_then(Value::as_str) == Some("text"))
                    })
            });
        }
        Some("assistant") => {
            for part in content.and_then(Value::as_array).into_iter().flatten() {
                if part.get("type").and_then(Value::as_str) != Some("tool_use") {
                    continue;
                }
                let name = part.get("name").and_then(Value::as_str).unwrap_or("");
                let input = part.get("input").unwrap_or(&Value::Null);
                let field = |k: &str| input.get(k).and_then(Value::as_str).map(str::to_owned);
                match name {
                    "Read" | "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
                        line.files
                            .extend(field("file_path").or_else(|| field("notebook_path")));
                    }
                    "Grep" | "Glob" => line.searches.extend(field("pattern")),
                    "Bash" | "PowerShell" => {
                        if let Some(command) = field("command") {
                            if is_search(&command) {
                                line.searches.push(command.clone());
                            }
                            line.texts.push(command);
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    line
}

fn codex_line(v: &Value) -> Line {
    let payload = v.get("payload").unwrap_or(&Value::Null);
    let kind = payload.get("type").and_then(Value::as_str);
    let mut line = Line {
        cwd: payload
            .get("cwd")
            .and_then(Value::as_str)
            .map(PathBuf::from),
        ..Line::default()
    };
    match (v.get("type").and_then(Value::as_str), kind) {
        (Some("event_msg"), Some("task_started")) => line.new_turn = true,
        (Some("response_item"), Some("function_call")) => {
            line.texts.extend(
                payload
                    .get("arguments")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            );
        }
        (Some("response_item"), Some("custom_tool_call")) => {
            line.texts.extend(
                payload
                    .get("input")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            );
        }
        (Some("response_item"), Some("local_shell_call")) => {
            if let Some(cmd) = payload.pointer("/action/command").and_then(Value::as_array) {
                let text: Vec<&str> = cmd.iter().filter_map(Value::as_str).collect();
                line.texts.push(text.join(" "));
            }
        }
        _ => {}
    }
    line
}

/// `cwd` de partida al leer un historial de Codex desde `offset`: está al principio del archivo, así
/// que si se retoma más adelante se busca ahí.
pub(super) fn codex_start_cwd(path: &Path, offset: u64) -> Option<PathBuf> {
    if offset == 0 {
        return None;
    }
    let mut buf = vec![0; 64 * 1024];
    let n = std::fs::File::open(path).ok()?.read(&mut buf).ok()?;
    String::from_utf8_lossy(&buf[..n]).lines().find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        v.pointer("/payload/cwd")
            .and_then(Value::as_str)
            .map(PathBuf::from)
    })
}

/// Un comando de búsqueda de contenido (`rg`, `grep`, `Select-String`), con o sin `unicorn`.
fn is_search(command: &str) -> bool {
    let mut words = command.split_whitespace();
    let mut first = words.next().unwrap_or("");
    if first == "unicorn" {
        first = words.next().unwrap_or("");
    }
    SEARCH_TOOLS.contains(&first.to_lowercase().as_str())
}

/// Herramientas de búsqueda por contenido, en minúsculas.
const SEARCH_TOOLS: &[&str] = &["rg", "grep", "egrep", "select-string", "sls"];

/// Lo que se buscó en un comando o patrón: lo que no es la herramienta, un flag ni una ruta.
fn search_words<'a>(text: &'a str, cwd: &Path) -> Vec<&'a str> {
    let mut words: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '|' | '*'))
        .filter(|w| !w.is_empty() && !w.starts_with('-'))
        .collect();
    if words.len() > 1 && is_search(text) {
        words.retain(|w| {
            let w = w.to_lowercase();
            w != "unicorn" && !SEARCH_TOOLS.contains(&w.as_str())
        });
    }
    words.retain(|w| !cwd.join(w).exists());
    words
}

/// Rutas de archivos que existen nombradas en `text`.
fn paths_in(text: &str, cwd: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for token in text
        .split(|c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    '"' | '\''
                        | '`'
                        | ','
                        | ';'
                        | '('
                        | ')'
                        | '['
                        | ']'
                        | '{'
                        | '}'
                        | '<'
                        | '>'
                        | '|'
                        | '='
                )
        })
        .filter(|t| {
            t.len() > 2 && t.len() < 300 && (t.contains('/') || t.contains('\\') || t.contains('.'))
        })
        .take(MAX_TOKENS)
    {
        if let Some(path) = existing(cwd, token)
            && !out.contains(&path)
        {
            out.push(path);
        }
    }
    out
}

/// `token` como archivo que existe (absoluto o relativo a `cwd`), sin `:línea` ni `#nombre`.
fn existing(cwd: &Path, token: &str) -> Option<PathBuf> {
    let (clean, _) = crate::run::split_target(token.trim_start_matches("./"));
    if clean.is_empty() {
        return None;
    }
    let path = Path::new(clean);
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    path.is_file().then(|| crate::index::absolute(&path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempPath;

    fn project(tmp: &Path) -> PathBuf {
        let root = tmp.join("repo");
        std::fs::create_dir_all(root.join("src")).unwrap();
        for f in ["src/auth.rs", "src/ws.rs", "README.md"] {
            std::fs::write(root.join(f), "x").unwrap();
        }
        crate::index::absolute(&root)
    }

    fn json(v: Value) -> String {
        format!("{v}\n")
    }

    #[test]
    fn claude_turns_have_searches_and_touched_files_in_order() {
        let tmp = TempPath::new("mem-hist-claude");
        let root = project(&tmp);
        let cwd = root.to_string_lossy().to_string();
        let auth = root.join("src/auth.rs").to_string_lossy().to_string();
        let lines = [
            json(
                serde_json::json!({"type":"user","cwd":cwd,"message":{"content":"arreglá el refresh"}}),
            ),
            json(
                serde_json::json!({"type":"assistant","cwd":cwd,"message":{"content":[
                {"type":"tool_use","name":"Grep","input":{"pattern":"refresh token"}}]}}),
            ),
            json(
                serde_json::json!({"type":"assistant","cwd":cwd,"message":{"content":[
                {"type":"tool_use","name":"Read","input":{"file_path":auth}},
                {"type":"tool_use","name":"Bash","input":{"command":"cat src/ws.rs:10-20"}}]}}),
            ),
            json(
                serde_json::json!({"type":"user","cwd":cwd,"message":{"content":[{"type":"tool_result"}]}}),
            ),
            json(serde_json::json!({"type":"user","cwd":cwd,"message":{"content":"otra cosa"}})),
            json(
                serde_json::json!({"type":"assistant","cwd":cwd,"message":{"content":[
                {"type":"tool_use","name":"Edit","input":{"file_path":"README.md"}}]}}),
            ),
        ];
        let file = tmp.join("s.jsonl");
        std::fs::write(&file, lines.concat()).unwrap();
        let source = Source::file(Agent::Claude, file.clone());
        let (turns, offset) = read(&source, 0).unwrap();
        assert_eq!(offset, std::fs::metadata(&file).unwrap().len());
        assert_eq!(turns.len(), 2);
        assert!(matches!(turns[0].steps[0], Step::Search(_)));
        assert_eq!(
            turns[0].steps[1],
            Step::Touch(root.join("src").join("auth.rs"))
        );
        assert_eq!(
            turns[0].steps[2],
            Step::Touch(root.join("src").join("ws.rs"))
        );
        assert_eq!(turns[1].steps, vec![Step::Touch(root.join("README.md"))]);
    }

    #[test]
    fn codex_paths_come_from_tool_text_and_cwd_survives_a_resume() {
        let tmp = TempPath::new("mem-hist-codex");
        let root = project(&tmp);
        let cwd = root.to_string_lossy().to_string();
        let first = json(serde_json::json!({"type":"session_meta","payload":{"cwd":cwd}}));
        let rest = [
            json(serde_json::json!({"type":"event_msg","payload":{"type":"task_started"}})),
            json(
                serde_json::json!({"type":"response_item","payload":{"type":"custom_tool_call",
                "input":"*** Begin Patch\n*** Update File: src/auth.rs\n@@\n-a\n+b\n*** End Patch"}}),
            ),
            json(
                serde_json::json!({"type":"response_item","payload":{"type":"function_call",
                "arguments":"{\"cmd\":\"sed -n 1,20p src/ws.rs\"}"}}),
            ),
        ];
        let file = tmp.join("r.jsonl");
        std::fs::write(&file, format!("{first}{}", rest.concat())).unwrap();
        let source = Source::file(Agent::Codex, file);
        let (turns, _) = read(&source, first.len() as u64).unwrap();
        assert_eq!(
            turns[0].steps,
            vec![
                Step::Touch(root.join("src").join("auth.rs")),
                Step::Touch(root.join("src").join("ws.rs"))
            ]
        );
    }

    #[test]
    fn a_half_written_line_waits_for_next_time() {
        let tmp = TempPath::new("mem-hist-half");
        std::fs::create_dir_all(&*tmp).unwrap();
        let file = tmp.join("h.jsonl");
        std::fs::write(&file, "{\"type\":\"user\"}\n{\"type\":\"assist").unwrap();
        let source = Source::file(Agent::Claude, file);
        assert_eq!(read(&source, 0).unwrap().1, 16);
    }

    #[test]
    fn discover_finds_claude_profiles_and_codex_sessions() {
        let tmp = TempPath::new("mem-hist-discover");
        for dir in [
            ".claude/projects/p1",
            ".claude-personal/projects/p2",
            ".codex/sessions/2026/12/04",
        ] {
            std::fs::create_dir_all(tmp.join(dir)).unwrap();
        }
        std::fs::write(tmp.join(".claude/projects/p1/a.jsonl"), "").unwrap();
        std::fs::write(tmp.join(".claude-personal/projects/p2/b.jsonl"), "").unwrap();
        std::fs::write(tmp.join(".codex/sessions/2026/12/04/c.jsonl"), "").unwrap();
        let found = discover_for_files(&tmp);
        assert_eq!(found.len(), 3);
        assert_eq!(found.iter().filter(|s| s.agent == Agent::Codex).count(), 1);
    }

    #[test]
    fn existing_strips_locations_but_not_drive_letters() {
        let tmp = TempPath::new("mem-hist-existing");
        let root = project(&tmp);
        assert!(existing(&root, "src/auth.rs:12").is_some());
        assert!(existing(&root, "src/auth.rs:3-9").is_some());
        assert!(existing(&root, "src/auth.rs#refresh").is_some());
        let abs = root.join("README.md").to_string_lossy().to_string();
        assert!(existing(&root, &abs).is_some());
        assert!(existing(&root, "nope.rs").is_none());
    }
}
