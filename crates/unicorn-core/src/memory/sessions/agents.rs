//! Lectores de los agentes que no son Claude Code (ni Qoder, que guarda igual) ni Codex. Salvo
//! MiniMax (visto en Windows el 2026-12-07), los formatos son los de su documentación a 2026-12:
//! una línea que no encaja no aporta nada, y un historial sin carpeta de proyecto se saltea.
//!
//! - Qwen Code: `~/.qwen/projects/<carpeta>/chats/<id>.jsonl`; `type` `user`/`assistant`, `cwd`
//!   y `message.parts` (sin `thought` ni llamadas).
//! - Copilot CLI: `~/.copilot/session-state/<id>/events.jsonl`; `user.message` y
//!   `assistant.message` con `data.content`; la carpeta, en `workspace.yaml` (`cwd`).
//! - MiniMax Code: `~/.minimax/v2/sessions/AAAA/MM/DD/<sesión>/messages.jsonl`; `message.role` y
//!   partes `text`. Del usuario vale solo `canonicalTextRange` (offsets UTF-16): antes va
//!   contexto que arma el runtime. `hostMetadata` marca mensajes del runtime (tareas de fondo).
//!   La carpeta está en `v2/sqlite/runtime-state.sqlite`, por el `sessionId` de `manifest.json`.
//! - Gemini CLI: `~/.gemini/tmp/<proyecto>/chats/session-*.jsonl`; `type` `user`/`gemini` y
//!   `content`. La carpeta, en `tmp/<proyecto>/.project_root` o en `~/.gemini/projects.json`.
//! - Cursor: `~/.cursor/projects/<carpeta>/agent-transcripts/*.jsonl`; `role` y
//!   `message.content`. La carpeta sale del nombre del proyecto.
//! - Antigravity: `~/.gemini/antigravity/brain/<id>/.system_generated/logs/transcript.jsonl`; la
//!   carpeta, solo si la línea la trae.
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use super::super::history::{Agent, Source};
use super::transcript::{Parsed, Role, texts};

/// Lo que aporta una línea de un agente de este módulo.
pub(super) fn line(agent: Agent, v: &Value) -> Parsed {
    match agent {
        Agent::MiniMax => minimax_line(v),
        _ => generic_line(v),
    }
}

/// Carpeta del proyecto de un historial cuyo formato no la anota en cada línea.
pub(super) fn start_cwd(source: &Source) -> Option<PathBuf> {
    match source.agent {
        Agent::Copilot => copilot_cwd(&source.path),
        Agent::MiniMax => minimax_cwd(&source.path),
        Agent::Gemini => gemini_cwd(&source.path),
        Agent::Qwen | Agent::Cursor => {
            slug_after(&source.path, "projects").and_then(|s| unslug(&s))
        }
        _ => None,
    }
}

/// Fecha ISO de una línea: texto tal cual, o milisegundos (o segundos) Unix convertidos.
pub(super) fn timestamp(v: &Value) -> String {
    [
        "/timestamp",
        "/message/timestamp",
        "/data/timestamp",
        "/createdAt",
    ]
    .iter()
    .filter_map(|p| v.pointer(p))
    .find_map(date)
    .unwrap_or_default()
}

/// Base SQLite de otro agente, en solo lectura: Unicorn nunca escribe en ella.
pub(super) fn read_only(db: &Path) -> Option<Connection> {
    if !db.is_file() {
        return None;
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(db, flags).ok()?;
    conn.busy_timeout(Duration::from_secs(2)).ok()?;
    Some(conn)
}

pub(super) fn iso_from_millis(ms: u64) -> String {
    let (y, m, d) = crate::content::office::xlsx::civil_from_days((ms / 86_400_000) as i64);
    let rest = ms % 86_400_000;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}

// ---- líneas ----

/// Formatos de rol y texto parecidos entre sí (Qwen, Copilot, Gemini, Cursor, Antigravity).
fn generic_line(v: &Value) -> Parsed {
    let cwd = ["/cwd", "/data/cwd", "/workingDirectory", "/message/cwd"]
        .iter()
        .find_map(|p| v.pointer(p).and_then(Value::as_str))
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    Parsed {
        cwd,
        message: generic_role(v).map(|role| (role, generic_text(v))),
        at: None,
    }
}

/// `role` manda; si no, `type`, salvo que sea un sobre genérico (`message`): entonces el rol del
/// mensaje. Un `type` que no es de nadie (herramientas, avisos) deja la línea afuera.
fn generic_role(v: &Value) -> Option<Role> {
    if let Some(role) = v.get("role").and_then(Value::as_str) {
        return role_of(role);
    }
    if let Some(kind) = v
        .get("type")
        .and_then(Value::as_str)
        .filter(|k| *k != "message")
    {
        return role_of(kind);
    }
    ["/message/role", "/data/role"]
        .iter()
        .find_map(|p| v.pointer(p).and_then(Value::as_str))
        .and_then(role_of)
}

fn role_of(name: &str) -> Option<Role> {
    match name {
        "user" | "human" | "user.message" | "user_message" => Some(Role::User),
        "assistant" | "gemini" | "model" | "ai" | "assistant.message" | "assistant_message" => {
            Some(Role::Assistant)
        }
        _ => None,
    }
}

fn generic_text(v: &Value) -> String {
    [
        "/message/content",
        "/content",
        "/data/content",
        "/message/parts",
        "/parts",
        "/message/text",
        "/text",
        "/data/text",
    ]
    .iter()
    .filter_map(|p| v.pointer(p))
    .map(plain_text)
    .find(|t| !t.is_empty())
    .unwrap_or_default()
}

/// Texto de un contenido: la cadena, o sus partes de texto (sin razonamiento ni llamadas).
fn plain_text(content: &Value) -> String {
    if let Some(s) = content.as_str() {
        return s.to_owned();
    }
    let parts: Vec<&str> = content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| is_text_part(p))
        .filter_map(|p| p.as_str().or_else(|| p.get("text").and_then(Value::as_str)))
        .collect();
    parts.join("\n\n")
}

fn is_text_part(part: &Value) -> bool {
    if part.is_string() {
        return true;
    }
    let kind = part.get("type").and_then(Value::as_str);
    matches!(kind, None | Some("text" | "input_text" | "output_text"))
        && part.get("thought").and_then(Value::as_bool) != Some(true)
}

fn minimax_line(v: &Value) -> Parsed {
    let m = v.get("message").unwrap_or(&Value::Null);
    let at = m.get("timestamp").and_then(date);
    if m.get("hostMetadata").is_some() {
        return Parsed {
            at,
            ..Parsed::default()
        };
    }
    let text = texts(m.get("content").unwrap_or(&Value::Null), "text");
    let message = match m.get("role").and_then(Value::as_str) {
        Some("user") => typed_range(&text, m.get("canonicalTextRange")).map(|t| (Role::User, t)),
        Some("assistant") => Some((Role::Assistant, text)),
        _ => None,
    };
    Parsed {
        cwd: None,
        message,
        at,
    }
}

/// Lo que escribió la persona: el rango (offsets UTF-16) del texto armado, o todo si no hay.
fn typed_range(text: &str, range: Option<&Value>) -> Option<String> {
    let Some(range) = range else {
        return Some(text.to_owned());
    };
    let start = range.get("startOffset")?.as_u64()? as usize;
    let end = range.get("endOffset")?.as_u64()? as usize;
    let units: Vec<u16> = text.encode_utf16().collect();
    Some(String::from_utf16_lossy(units.get(start..end)?))
}

fn date(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        return Some(s.to_owned());
    }
    let n = v.as_u64()?;
    // más de 10^11 solo puede ser en milisegundos (en segundos sería el año 5138)
    Some(iso_from_millis(if n > 100_000_000_000 {
        n
    } else {
        n * 1000
    }))
}

// ---- carpeta del proyecto ----

fn copilot_cwd(path: &Path) -> Option<PathBuf> {
    // `<id>/events.jsonl`, o el formato viejo `<id>.jsonl` con su carpeta `<id>/` al lado
    let dir = if path.ends_with("events.jsonl") {
        path.parent()?.to_path_buf()
    } else {
        path.with_extension("")
    };
    let text = std::fs::read_to_string(dir.join("workspace.yaml")).ok()?;
    ["cwd", "git_root"]
        .iter()
        .find_map(|k| yaml_value(&text, k))
        .map(PathBuf::from)
}

/// Valor de una clave de primer nivel de un YAML simple (`clave: valor`).
fn yaml_value(text: &str, key: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))
        .map(|v| v.trim().trim_matches(['"', '\'']).to_owned())
        .filter(|v| !v.is_empty())
}

fn minimax_cwd(path: &Path) -> Option<PathBuf> {
    let manifest = std::fs::read_to_string(path.with_file_name("manifest.json")).ok()?;
    let manifest: Value = serde_json::from_str(&manifest).ok()?;
    let id = manifest.get("sessionId")?.as_str()?;
    // v2/sessions/AAAA/MM/DD/<sesión>/messages.jsonl → v2/sqlite/runtime-state.sqlite
    let db = path
        .ancestors()
        .nth(6)?
        .join("sqlite")
        .join("runtime-state.sqlite");
    let dir: String = read_only(&db)?
        .query_row(
            "SELECT workspace_dir FROM local_runtime_sessions WHERE session_id = ?1",
            [id],
            |r| r.get(0),
        )
        .ok()?;
    (!dir.is_empty()).then(|| PathBuf::from(dir))
}

fn gemini_cwd(path: &Path) -> Option<PathBuf> {
    // tmp/<proyecto>/chats/session-*.jsonl
    let project = path.parent()?.parent()?;
    if let Ok(root) = std::fs::read_to_string(project.join(".project_root")) {
        let root = root.trim();
        if !root.is_empty() {
            return Some(PathBuf::from(root));
        }
    }
    let id = project.file_name()?.to_str()?;
    let map = std::fs::read_to_string(project.parent()?.parent()?.join("projects.json")).ok()?;
    let map: Value = serde_json::from_str(&map).ok()?;
    // carpeta → id; se acepta también id → carpeta
    let entries = map.get("projects").unwrap_or(&map).as_object()?;
    entries.iter().find_map(|(k, v)| match v.as_str() {
        Some(val) if val == id => Some(PathBuf::from(k)),
        Some(val) if k == id => Some(PathBuf::from(val)),
        _ => None,
    })
}

/// La carpeta que sigue a la última `dir` de la ruta.
fn slug_after(path: &Path, dir: &str) -> Option<String> {
    let parts: Vec<String> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let at = parts.iter().rposition(|c| c == dir)?;
    parts.get(at + 1).cloned()
}

/// Carpeta de un nombre de proyecto armado cambiando separadores por `-` (Cursor, Qwen). Se
/// reconstruye recorriendo el disco, porque un `-` puede ser separador o parte de un nombre.
fn unslug(slug: &str) -> Option<PathBuf> {
    let (root, rest) = slug_root(slug.trim_start_matches('-'))?;
    walk(&root, rest)
}

#[cfg(windows)]
fn slug_root(slug: &str) -> Option<(PathBuf, &str)> {
    let drive = slug.chars().next().filter(char::is_ascii_alphabetic)?;
    let rest = slug[1..].trim_start_matches([':', '-']);
    Some((PathBuf::from(format!("{drive}:\\")), rest))
}

#[cfg(not(windows))]
fn slug_root(slug: &str) -> Option<(PathBuf, &str)> {
    Some((PathBuf::from("/"), slug))
}

fn walk(dir: &Path, rest: &str) -> Option<PathBuf> {
    if rest.is_empty() {
        return Some(dir.to_path_buf());
    }
    for entry in std::fs::read_dir(dir).ok()?.filter_map(Result::ok) {
        let name = slugged(&entry.file_name().to_string_lossy());
        let Some(next) = after_name(rest, &name) else {
            continue;
        };
        if entry.path().is_dir()
            && let Some(found) = walk(&entry.path(), next)
        {
            return Some(found);
        }
    }
    None
}

/// Lo que queda de `rest` si empieza con `name` (sin distinguir mayúsculas) y un separador.
fn after_name<'a>(rest: &'a str, name: &str) -> Option<&'a str> {
    if name.is_empty() {
        return None;
    }
    let head = rest.get(..name.len())?;
    if !head.eq_ignore_ascii_case(name) {
        return None;
    }
    match &rest[name.len()..] {
        "" => Some(""),
        tail => tail.strip_prefix('-'),
    }
}

fn slugged(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::sessions::transcript::read;
    use crate::test_util::TempPath;
    use serde_json::json;

    fn write(path: &Path, lines: &[Value]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        // una línea rota no corta la lectura
        text.push_str("{no es json\n");
        std::fs::write(path, text).unwrap();
    }

    fn messages(agent: Agent, path: &Path) -> Vec<(Role, String, PathBuf)> {
        let source = Source {
            agent,
            path: path.to_path_buf(),
        };
        let (messages, _) = read(&source, 0).unwrap();
        messages
            .into_iter()
            .map(|m| (m.role, m.text, m.cwd))
            .collect()
    }

    fn both(user: &str, ai: &str, cwd: &str) -> Vec<(Role, String, PathBuf)> {
        vec![
            (Role::User, user.to_owned(), PathBuf::from(cwd)),
            (Role::Assistant, ai.to_owned(), PathBuf::from(cwd)),
        ]
    }

    #[test]
    fn qwen_keeps_text_parts_only() {
        let tmp = TempPath::new("agents-qwen");
        let path = tmp
            .join("projects")
            .join("-r")
            .join("chats")
            .join("s.jsonl");
        write(
            &path,
            &[
                json!({"type":"user","cwd":"/r","timestamp":"2026-12-01T10:00:00Z",
                    "message":{"role":"user","parts":[{"text":"usemos SQLite"}]}}),
                json!({"type":"assistant","cwd":"/r","message":{"role":"model","parts":[
                    {"text":"pienso","thought":true},{"functionCall":{"name":"read"}},{"text":"Dale."}]}}),
                json!({"type":"tool_result","cwd":"/r","message":{"role":"user",
                    "parts":[{"functionResponse":{"name":"read"}}]}}),
            ],
        );
        assert_eq!(
            messages(Agent::Qwen, &path),
            both("usemos SQLite", "Dale.", "/r")
        );
    }

    #[test]
    fn copilot_reads_events_and_the_folder_from_workspace_yaml() {
        let tmp = TempPath::new("agents-copilot");
        let dir = tmp.join("session-state").join("abc");
        let path = dir.join("events.jsonl");
        write(
            &path,
            &[
                json!({"type":"session.start","data":{"sessionId":"abc"}}),
                json!({"type":"user.message","timestamp":"2026-12-01T10:00:00Z","data":{"content":"agregá login"}}),
                json!({"type":"tool.execution_complete","data":{"result":"ok"}}),
                json!({"type":"assistant.message","data":{"content":"Hecho con OAuth.","toolRequests":[]}}),
            ],
        );
        std::fs::write(dir.join("workspace.yaml"), "id: abc\ncwd: \"/repo\"\n").unwrap();
        assert_eq!(
            messages(Agent::Copilot, &path),
            both("agregá login", "Hecho con OAuth.", "/repo")
        );
    }

    #[test]
    fn copilot_without_workspace_has_no_folder() {
        let tmp = TempPath::new("agents-copilot-nodir");
        let path = tmp.join("session-state").join("abc").join("events.jsonl");
        write(
            &path,
            &[json!({"type":"user.message","data":{"content":"hola"}})],
        );
        assert_eq!(messages(Agent::Copilot, &path)[0].2, PathBuf::new());
    }

    /// Un `messages.jsonl` de MiniMax con su base: `with_row` dice si la sesión está en ella.
    fn minimax(tmp: &Path, with_row: bool) -> PathBuf {
        let v2 = tmp.join("v2");
        let dir = v2.join("sessions/2026/12/01/10-00-00-000-session_x");
        let typed = "agregá login";
        let assembled = format!("<contexto del runtime>\n{typed}");
        let start = assembled.encode_utf16().count() - typed.encode_utf16().count();
        let end = assembled.encode_utf16().count();
        let path = dir.join("messages.jsonl");
        write(
            &path,
            &[
                json!({"message_id":"1","turn_id":"t","message":{"role":"user","timestamp":1_796_000_000_000u64,
                    "content":[{"type":"text","text":assembled}],
                    "canonicalTextRange":{"startOffset":start,"endOffset":end}}}),
                json!({"message_id":"2","turn_id":"t","message":{"role":"user","timestamp":1_796_000_000_000u64,
                    "content":[{"type":"text","text":"tarea de fondo"}],"hostMetadata":{"backgroundTaskOrigin":{}}}}),
                json!({"message_id":"3","turn_id":"t","message":{"role":"assistant",
                    "content":[{"type":"thinking","thinking":"x"},{"type":"text","text":"Hecho."}]}}),
                json!({"message_id":"4","turn_id":"t","message":{"role":"toolResult","content":[{"type":"text","text":"ok"}]}}),
            ],
        );
        std::fs::write(dir.join("manifest.json"), r#"{"sessionId":"mvs_1"}"#).unwrap();
        let db = v2.join("sqlite");
        std::fs::create_dir_all(&db).unwrap();
        let c = Connection::open(db.join("runtime-state.sqlite")).unwrap();
        c.execute_batch("CREATE TABLE local_runtime_sessions(session_id TEXT, workspace_dir TEXT)")
            .unwrap();
        if with_row {
            c.execute(
                "INSERT INTO local_runtime_sessions VALUES('mvs_1', '/repo')",
                [],
            )
            .unwrap();
        }
        path
    }

    #[test]
    fn minimax_keeps_only_what_the_person_typed() {
        let tmp = TempPath::new("agents-minimax");
        let path = minimax(&tmp, true);
        let source = Source {
            agent: Agent::MiniMax,
            path,
        };
        let (got, _) = read(&source, 0).unwrap();
        let pairs: Vec<(Role, &str)> = got.iter().map(|m| (m.role, m.text.as_str())).collect();
        assert_eq!(
            pairs,
            vec![(Role::User, "agregá login"), (Role::Assistant, "Hecho.")]
        );
        assert_eq!(got[0].cwd, PathBuf::from("/repo"));
        assert_eq!(got[0].at, "2026-11-30T00:53:20.000Z");
    }

    #[test]
    fn minimax_without_a_folder_in_its_base_has_no_project() {
        let tmp = TempPath::new("agents-minimax-norow");
        let path = minimax(&tmp, false);
        assert!(
            messages(Agent::MiniMax, &path)
                .iter()
                .all(|m| m.2 == PathBuf::new())
        );
    }

    #[test]
    fn gemini_finds_the_folder_in_projects_json() {
        let tmp = TempPath::new("agents-gemini");
        let base = tmp.join(".gemini");
        let path = base
            .join("tmp")
            .join("my-app")
            .join("chats")
            .join("session-1.jsonl");
        write(
            &path,
            &[
                json!({"sessionId":"1","projectHash":"my-app","startTime":"2026-12-01T10:00:00Z"}),
                json!({"type":"user","timestamp":"2026-12-01T10:00:00Z","content":[{"text":"usemos SQLite"}]}),
                json!({"type":"info","content":"Modelo cambiado"}),
                json!({"type":"gemini","content":"Dale.","thoughts":[{"subject":"x"}],"toolCalls":[]}),
            ],
        );
        std::fs::write(
            base.join("projects.json"),
            r#"{"projects":{"/r":"my-app"}}"#,
        )
        .unwrap();
        assert_eq!(
            messages(Agent::Gemini, &path),
            both("usemos SQLite", "Dale.", "/r")
        );
    }

    #[test]
    fn gemini_prefers_project_root() {
        let tmp = TempPath::new("agents-gemini-root");
        let project = tmp.join(".gemini").join("tmp").join("h4sh");
        let path = project.join("chats").join("session-1.jsonl");
        write(&path, &[json!({"type":"user","content":"hola"})]);
        std::fs::write(project.join(".project_root"), "/otra\n").unwrap();
        assert_eq!(messages(Agent::Gemini, &path)[0].2, PathBuf::from("/otra"));
    }

    #[test]
    fn cursor_and_antigravity_read_roles_and_text_parts() {
        let tmp = TempPath::new("agents-cursor");
        let lines = [
            json!({"role":"user","cwd":"/r","message":{"content":[{"type":"text","text":"usemos SQLite"}]}}),
            json!({"role":"assistant","message":{"content":[{"type":"reasoning","text":"x"},
                {"type":"tool-call","toolName":"read"},{"type":"text","text":"Dale."}]}}),
            json!({"role":"tool","message":{"content":[{"type":"tool-result","result":"ok"}]}}),
        ];
        let cursor = tmp.join("cursor.jsonl");
        write(&cursor, &lines);
        assert_eq!(
            messages(Agent::Cursor, &cursor),
            both("usemos SQLite", "Dale.", "/r")
        );
        let antigravity = tmp.join("transcript.jsonl");
        write(&antigravity, &lines);
        assert_eq!(
            messages(Agent::Antigravity, &antigravity),
            both("usemos SQLite", "Dale.", "/r")
        );
    }

    #[test]
    fn a_project_folder_name_is_rebuilt_from_the_disk() {
        let tmp = TempPath::new("agents-unslug");
        let target = tmp.join("mi repo").join("app-web");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::create_dir_all(tmp.join("mi")).unwrap();
        let real = std::fs::canonicalize(&target).unwrap();
        let shown = real
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned();
        let found = unslug(&slugged(&shown)).unwrap();
        assert_eq!(std::fs::canonicalize(found).unwrap(), real);
        assert_eq!(unslug(&slugged(&format!("{shown}-falta"))), None);
    }

    #[test]
    fn dates_in_milliseconds_become_iso() {
        assert_eq!(iso_from_millis(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            timestamp(&json!({"message":{"timestamp":1_796_079_736_480u64}})),
            "2026-11-30T23:02:16.480Z"
        );
        assert_eq!(
            timestamp(&json!({"createdAt":86_400})),
            "1970-01-02T00:00:00.000Z"
        );
    }
}
