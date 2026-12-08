//! `unicorn hook <pre-tool|post-tool|session-start> --agent <cliente>`: lo ejecuta el agente,
//! no una persona. Lee el JSON del evento por stdin y responde por stdout en el formato del
//! agente:
//!
//! - `pre-tool`: si la IA va a correr `rg …` (o `cat`, `Select-String`, `curl`…) en su terminal,
//!   devuelve el mismo comando con `unicorn` delante (también tras `cd X &&` y sin un `| head`
//!   final). La búsqueda y el listado nativos (Claude Code `Grep`/`Glob`; Gemini y Qwen
//!   `grep_search`, `glob`, `list_directory`) se niegan con el comando de Unicorn que los
//!   reemplaza; la lectura nativa no. La web nativa (Claude Code `WebSearch`/`WebFetch`, Gemini
//!   `google_web_search`/`web_fetch`, Qwen `web_search`/`web_fetch`) se niega con `unicorn web …`.
//! - `post-tool`: el comando de terminal ya corrió tal cual (un script, un bucle); si su salida
//!   es grande y Unicorn la entiende, la reemplaza por la versión achicada
//!   ([`unicorn_core::run::after`]). Solo los agentes que permiten reemplazar la salida de su
//!   terminal: Claude Code y Pi (`updatedToolOutput`) y Copilot CLI (`modifiedResult`).
//!
//! Pi no tiene hooks de configuración: su extensión `unicorn.ts` (la escribe el Manager) arma
//! el evento con la forma de Claude Code y los nombres de herramienta de Pi, y aplica la
//! respuesta.
//! - `session-start`: la guía de uso (la skill sin frontmatter) como contexto de la sesión.
//!
//! Nunca bloquea por un error propio: ante cualquier problema no imprime nada y sale con 0, así
//! el agente sigue con lo que iba a hacer. Tampoco decide permisos: la reescritura sale sin
//! decisión (las reglas del agente siguen valiendo), salvo en Codex, que la exige.
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use unicorn_core::content::{archive, office};
use unicorn_core::run::{Shell, guide, rewrite};

/// Formato de la respuesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Agent {
    /// Claude Code: además tiene `Grep`, `Glob` y una herramienta `PowerShell` aparte.
    Claude,
    /// Como Claude, pero `updatedInput` solo vale con `permissionDecision: "allow"`.
    Codex,
    /// Qwen Code: el formato de Claude, con sus propias herramientas de búsqueda y web.
    Qwen,
    /// Qoder y Devin: el formato de Claude (sus herramientas nativas no están documentadas).
    ClaudeLike,
    /// `hookSpecificOutput.tool_input`, evento `BeforeTool`.
    Gemini,
    /// GitHub Copilot CLI: solo `post-tool` (campos en camelCase, `modifiedResult`).
    Copilot,
    /// Pi: el formato de Claude Code con sus herramientas (`bash`, `powershell`, `grep`, `find`,
    /// `ls`). Su `bash` es bash también en Windows (Git Bash).
    Pi,
}

impl Agent {
    fn parse(name: &str) -> Option<Agent> {
        Some(match name {
            "claude" => Agent::Claude,
            "codex" => Agent::Codex,
            "qwen" => Agent::Qwen,
            "qoder" | "devin" => Agent::ClaudeLike,
            "gemini" => Agent::Gemini,
            "copilot" => Agent::Copilot,
            "pi" => Agent::Pi,
            _ => return None,
        })
    }
}

/// Herramientas de terminal, como las nombra cada agente.
const SHELL_TOOLS: &[&str] = &[
    "Bash",
    "bash",
    "PowerShell",
    "powershell",
    "exec",
    "exec_command",
    "run_shell_command",
    "shell",
];

/// Punto de entrada desde `main`: siempre termina bien.
pub fn main(args: &[String]) {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return;
    }
    let event: Option<Value> = serde_json::from_str(&input).ok();
    if args.first().is_some_and(|e| e == "post-tool") {
        post_tool_main(args, event.as_ref());
        return;
    }
    if let Some(out) = respond_to(args, event.as_ref(), &unicorn_command()) {
        println!("{out}");
    }
    // después de responder: el agente no espera por la memoria
    if args.first().is_some_and(|e| e == "pre-tool")
        && let Some((cwd, path, edit)) = event.as_ref().and_then(file_tool)
    {
        unicorn_core::memory::record_tool(&cwd, &path, edit);
    }
}

/// Edición con las herramientas propias de Claude Code (`Edit`, `Write`…): carpeta de trabajo,
/// archivo y si fue edición. La memoria de archivos lo anota; el hook no cambia nada. `Read`
/// no pasa por el hook: lanzar el proceso cuesta ~85 ms en Windows por cada lectura; las
/// lecturas se aprenden de la exploración y de `unicorn cat`.
fn file_tool(event: &Value) -> Option<(PathBuf, PathBuf, bool)> {
    let tool = event.get("tool_name")?.as_str()?;
    let edit = match tool {
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => true,
        _ => return None,
    };
    let input = event.get("tool_input")?;
    let path = input
        .get("file_path")
        .or_else(|| input.get("notebook_path"))?
        .as_str()?;
    let cwd = event.get("cwd")?.as_str()?;
    Some((PathBuf::from(cwd), PathBuf::from(path), edit))
}

/// Como [`respond_to`], con el JSON del agente como texto.
#[cfg(test)]
fn respond(args: &[String], input: &str, unicorn: &str) -> Option<String> {
    respond_to(args, serde_json::from_str(input).ok().as_ref(), unicorn)
}

/// La respuesta para `args` (`<evento> --agent <cliente>`) y el evento del agente (`None` si no
/// era JSON); `None` si no hay nada que decir. `unicorn` es cómo invocar el binario en la shell
/// del agente.
fn respond_to(args: &[String], event: Option<&Value>, unicorn: &str) -> Option<String> {
    let hook = args.first()?.as_str();
    let agent = agent_of(args)?;
    let out = match hook {
        "session-start" => session_start(event),
        "pre-tool" => pre_tool(agent, event?, unicorn)?,
        _ => return None,
    };
    Some(out.to_string())
}

/// `post-tool`: responde y, si achicó la salida, lo suma a las estadísticas del proyecto.
fn post_tool_main(args: &[String], event: Option<&Value>) {
    let Some(agent) = agent_of(args) else {
        return;
    };
    let Some(ran) = event.and_then(|e| shell_run(agent, e)) else {
        return;
    };
    let reduced = unicorn_core::run::after::reduce(&ran.as_ran());
    if let Some(out) = reduced
        .as_ref()
        .and_then(|r| post_tool_answer(agent, &ran, &r.text))
    {
        println!("{out}");
    }
    if let Some(r) = reduced {
        let root = unicorn_core::stats::project_root(&ran.cwd);
        let saved = r.tokens_before.saturating_sub(r.tokens_after);
        unicorn_core::stats::record_reduced(&root, saved as u64);
    }
}

/// El `--agent` de los argumentos.
fn agent_of(args: &[String]) -> Option<Agent> {
    match args.get(1..)? {
        [flag, name] if flag == "--agent" => Agent::parse(name),
        _ => None,
    }
}

/// Un comando de terminal que ya corrió, sacado del evento post-ejecución del agente.
struct ShellRun {
    command: String,
    cwd: PathBuf,
    /// La salida completa: `stdout` (Claude Code) o `textResultForLlm` (Copilot), o el archivo
    /// donde el agente guardó una salida grande.
    output: String,
    /// El archivo del agente con la salida completa, si la guardó él (Claude Code).
    full: Option<PathBuf>,
    transcript: Option<PathBuf>,
    /// La respuesta original de la herramienta: el reemplazo conserva su forma (Claude Code usa
    /// la original si la forma no coincide).
    response: Value,
}

impl ShellRun {
    fn as_ran(&self) -> unicorn_core::run::after::Ran<'_> {
        unicorn_core::run::after::Ran {
            command: &self.command,
            cwd: &self.cwd,
            stdout: &self.output,
            full: self.full.as_deref(),
            transcript: self.transcript.as_deref(),
        }
    }
}

/// Lee el evento post-ejecución de un comando de terminal; `None` si es otra herramienta, si se
/// interrumpió o falló, o si el agente no permite reemplazar la salida.
fn shell_run(agent: Agent, event: &Value) -> Option<ShellRun> {
    let str_of = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
    match agent {
        Agent::Claude | Agent::Pi => {
            let tool = event.get("tool_name")?.as_str()?;
            let shells = match agent {
                Agent::Pi => ["bash", "powershell"],
                _ => ["Bash", "PowerShell"],
            };
            if !shells.contains(&tool) {
                return None;
            }
            // si falló, `tool_response` es el texto del error, no un objeto
            let response = event.get("tool_response")?.as_object()?;
            if response.get("interrupted").and_then(Value::as_bool) == Some(true) {
                return None;
            }
            let stdout = response.get("stdout")?.as_str()?;
            // una salida grande llega cortada; la completa está en el archivo del agente
            let full = response
                .get("persistedOutputPath")
                .and_then(Value::as_str)
                .map(PathBuf::from);
            let complete = full.as_deref().and_then(read_full);
            Some(ShellRun {
                command: str_of(event.get("tool_input")?, "command")?,
                cwd: PathBuf::from(str_of(event, "cwd")?),
                full: complete.is_some().then_some(full).flatten(),
                output: complete.unwrap_or_else(|| stdout.to_owned()),
                transcript: str_of(event, "transcript_path").map(PathBuf::from),
                response: Value::Object(response.clone()),
            })
        }
        Agent::Copilot => {
            let tool = event.get("toolName")?.as_str()?;
            if !matches!(tool, "bash" | "powershell") {
                return None;
            }
            let result = event.get("toolResult")?;
            if result.get("resultType").and_then(Value::as_str) != Some("success") {
                return None;
            }
            // `toolArgs` llega como JSON dentro de un texto
            let args = match event.get("toolArgs")? {
                Value::String(s) => serde_json::from_str(s).ok()?,
                other => other.clone(),
            };
            Some(ShellRun {
                command: str_of(&args, "command")?,
                cwd: PathBuf::from(str_of(event, "cwd")?),
                output: str_of(result, "textResultForLlm")?,
                full: None,
                transcript: None,
                response: result.clone(),
            })
        }
        _ => None,
    }
}

/// Tope de lo que se lee del archivo de una salida guardada: más que eso no se analiza.
const FULL_MAX_BYTES: u64 = 32 * 1024 * 1024;

/// El archivo donde el agente guardó la salida completa; `None` si no se puede leer.
fn read_full(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut bytes = vec![];
    std::fs::File::open(path)
        .ok()?
        .take(FULL_MAX_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// La respuesta que reemplaza la salida, con la forma que espera cada agente.
fn post_tool_answer(agent: Agent, ran: &ShellRun, text: &str) -> Option<Value> {
    let mut replaced = ran.response.clone();
    Some(match agent {
        Agent::Claude | Agent::Pi => {
            replaced["stdout"] = Value::String(text.to_owned());
            // la salida achicada entra entera: ya no es una salida guardada aparte
            if let Some(fields) = replaced.as_object_mut() {
                fields.remove("persistedOutputPath");
                fields.remove("persistedOutputSize");
            }
            json!({"hookSpecificOutput": {
                "hookEventName": "PostToolUse",
                "updatedToolOutput": replaced,
            }})
        }
        Agent::Copilot => {
            replaced["textResultForLlm"] = Value::String(text.to_owned());
            json!({"modifiedResult": replaced})
        }
        _ => return None,
    })
}

fn session_start(event: Option<&Value>) -> Value {
    let mut context = guide().to_owned();
    if let Some(line) = session_memory_line(event) {
        context.push('\n');
        context.push_str(&line);
    }
    json!({"hookSpecificOutput": {
        "hookEventName": "SessionStart",
        "additionalContext": context,
    }})
}

/// Con la memoria de sesiones activada, una línea con los temas del proyecto que tienen algo
/// pendiente. Apagada, sin base o con la base ocupada: nada (la guía queda igual).
fn session_memory_line(event: Option<&Value>) -> Option<String> {
    if !crate::memory::sessions_config().enabled {
        return None;
    }
    let cwd = event
        .and_then(|e| e.get("cwd"))
        .and_then(Value::as_str)
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_dir().ok())?;
    let root = unicorn_core::stats::project_root(&cwd);
    unicorn_core::memory::sessions::recall::start_line(
        &unicorn_core::memory::dir()?,
        &root.to_string_lossy(),
    )
}

fn pre_tool(agent: Agent, event: &Value, unicorn: &str) -> Option<Value> {
    let tool = event.get("tool_name")?.as_str()?;
    let input = event.get("tool_input")?.as_object()?;
    if let Some(reason) = opaque_read(agent, tool, input) {
        return Some(deny_for(agent, &reason));
    }
    if let Some(search) = native_search(agent, tool) {
        let reason = search.replacement(input)?;
        return Some(deny_for(agent, &reason));
    }
    if let Some(command) = web_replacement(agent, tool, input) {
        let reason = format!("Use Unicorn in the terminal instead (search + summary): {command}");
        return Some(deny_for(agent, &reason));
    }
    if !SHELL_TOOLS.contains(&tool) {
        return None;
    }
    let command = input.get("command")?.as_str()?;
    let shell = match tool {
        "PowerShell" | "powershell" => Shell::PowerShell,
        // Claude y Pi tienen `PowerShell` aparte: su `Bash` es bash (Git Bash en Windows)
        _ if matches!(agent, Agent::Claude | Agent::Pi) || !cfg!(windows) => Shell::Posix,
        _ => Shell::Unknown,
    };
    let rewritten = rewrite(command, shell, unicorn)?;
    let mut updated = input.clone();
    updated.insert("command".into(), Value::String(rewritten));
    Some(match agent {
        Agent::Claude | Agent::Qwen | Agent::ClaudeLike | Agent::Pi => {
            json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "updatedInput": updated,
            }})
        }
        Agent::Codex => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "allow",
            "updatedInput": updated,
        }}),
        Agent::Gemini => json!({"hookSpecificOutput": {
            "hookEventName": "BeforeTool",
            "tool_input": updated,
        }}),
        // Copilot solo registra `post-tool`
        Agent::Copilot => return None,
    })
}

fn deny(reason: &str) -> Value {
    json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": reason,
    }})
}

/// La negación en el formato del agente.
fn deny_for(agent: Agent, reason: &str) -> Value {
    match agent {
        Agent::Gemini => json!({"decision": "deny", "reason": reason}),
        _ => deny(reason),
    }
}

/// Qué hace una herramienta nativa de búsqueda y en qué campos trae el patrón y la carpeta.
struct NativeSearch {
    kind: SearchKind,
    pattern: &'static str,
    path: &'static str,
    /// Filtro de archivos de la búsqueda de contenido (`*.rs`).
    glob: Option<&'static str>,
}

enum SearchKind {
    /// Contenido: `unicorn rg -n`.
    Grep,
    /// Nombres de archivo: `unicorn rg --files -g`.
    Glob,
    /// Una carpeta: `unicorn ls`.
    List,
}

/// El `Read` de Claude Code sobre un documento o un comprimido, que no sabe abrir: se niega con
/// el comando de Unicorn que lo lee. El Manager lo registra solo para esas extensiones (`if`);
/// cualquier otra lectura sigue igual, porque los agentes la exigen antes de editar.
fn opaque_read(agent: Agent, tool: &str, input: &Map<String, Value>) -> Option<String> {
    if (agent, tool) != (Agent::Claude, "Read") {
        return None;
    }
    let path = input.get("file_path")?.as_str()?;
    let command = if office::Kind::of(path).is_some() {
        format!("unicorn cat {} --words \"<key terms>\"", quote(path))
    } else if archive::Format::of(path).is_some() {
        format!("unicorn ls {}", quote(path))
    } else {
        return None;
    };
    Some(format!(
        "Read cannot open this file; Unicorn reads it in the terminal: {command}"
    ))
}

/// Las herramientas de búsqueda y listado propias de cada agente, con los campos confirmados
/// en su código (paso 00 de `unicorn-captar-herramientas`). La lectura (`Read`, `read_file`)
/// no está: los agentes la exigen antes de editar (salvo la de documentos, `opaque_read`).
fn native_search(agent: Agent, tool: &str) -> Option<NativeSearch> {
    use SearchKind::*;
    let search = |kind, pattern, path, glob| {
        Some(NativeSearch {
            kind,
            pattern,
            path,
            glob,
        })
    };
    match (agent, tool) {
        (Agent::Claude, "Grep") => search(Grep, "pattern", "path", Some("glob")),
        (Agent::Claude, "Glob") => search(Glob, "pattern", "path", None),
        // `search_file_content` es el nombre viejo de `grep_search` (sigue como alias)
        (Agent::Gemini, "grep_search" | "search_file_content") => {
            search(Grep, "pattern", "dir_path", Some("include_pattern"))
        }
        (Agent::Gemini, "glob") => search(Glob, "pattern", "dir_path", None),
        (Agent::Gemini, "list_directory") => search(List, "", "dir_path", None),
        (Agent::Qwen, "grep_search") => search(Grep, "pattern", "path", Some("glob")),
        (Agent::Qwen, "glob") => search(Glob, "pattern", "path", None),
        (Agent::Qwen, "list_directory") => search(List, "", "path", None),
        // Pi: apagadas por defecto; los campos, en el paso 00 de `hook-pi`
        (Agent::Pi, "grep") => search(Grep, "pattern", "path", Some("glob")),
        (Agent::Pi, "find") => search(Glob, "pattern", "path", None),
        (Agent::Pi, "ls") => search(List, "", "path", None),
        _ => None,
    }
}

impl NativeSearch {
    /// El motivo de la negación, con el comando de Unicorn que la reemplaza. `None` (no se
    /// niega) si falta el patrón.
    fn replacement(&self, input: &Map<String, Value>) -> Option<String> {
        let field = |name: &str| {
            input
                .get(name)
                .and_then(Value::as_str)
                .filter(|v| !v.trim().is_empty())
        };
        let path = field(self.path)
            .map(|p| format!(" {}", quote(p)))
            .unwrap_or_default();
        let command = match self.kind {
            SearchKind::Grep => {
                let pattern = quote(field(self.pattern)?);
                let glob = self
                    .glob
                    .and_then(field)
                    .map(|g| format!(" -g {}", quote(g)))
                    .unwrap_or_default();
                // sin `--words "..."` escrito: la IA lo copiaba con los puntos
                format!(
                    "unicorn rg -n {pattern}{glob}{path} \
                     (add --words with your key terms to rank by meaning)"
                )
            }
            SearchKind::Glob => format!(
                "unicorn rg --files -g {}{path}",
                quote(field(self.pattern)?)
            ),
            SearchKind::List => format!("unicorn ls{path}"),
        };
        Some(format!(
            "Use Unicorn in the terminal instead (ranked, fewer tokens): {command}"
        ))
    }
}

/// El `unicorn web …` que reemplaza a la búsqueda o la lectura web nativa del agente (solo las
/// confirmadas en su documentación; paso 00 de `unicorn-web`).
fn web_replacement(agent: Agent, tool: &str, input: &Map<String, Value>) -> Option<String> {
    let field = |name: &str| input.get(name).and_then(Value::as_str).map(str::trim);
    match (agent, tool) {
        (Agent::Claude, "WebSearch")
        | (Agent::Gemini, "google_web_search")
        | (Agent::Qwen, "web_search") => Some(format!("unicorn web {}", quote(field("query")?))),
        // Qwen: los mismos campos que Claude (`url`, `prompt`)
        (Agent::Claude, "WebFetch") | (Agent::Qwen, "web_fetch") => {
            let url = field("url")?;
            Some(match field("prompt").filter(|p| !p.is_empty()) {
                Some(prompt) => format!("unicorn web {} {}", quote(url), quote(prompt)),
                None => format!("unicorn web {}", quote(url)),
            })
        }
        // Gemini: las URLs vienen dentro del pedido
        (Agent::Gemini, "web_fetch") => {
            let prompt = field("prompt")?;
            let url = prompt
                .split_whitespace()
                .map(|w| w.trim_matches(|c: char| "()<>\"',".contains(c)))
                .find(|w| w.starts_with("http://") || w.starts_with("https://"))?;
            let rest: Vec<&str> = prompt
                .split_whitespace()
                .filter(|w| !w.contains(url))
                .collect();
            Some(match rest.is_empty() {
                true => format!("unicorn web {}", quote(url)),
                false => format!("unicorn web {} {}", quote(url), quote(&rest.join(" "))),
            })
        }
        _ => None,
    }
}

/// Entre comillas simples, que valen igual en bash y en PowerShell (dobles si lleva una simple).
fn quote(s: &str) -> String {
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || "-_./:\\".contains(c))
    {
        s.to_owned()
    } else if s.contains('\'') {
        format!("\"{s}\"")
    } else {
        format!("'{s}'")
    }
}

/// `unicorn` si está en el PATH (lo agrega el instalador); si no, la ruta de este binario.
fn unicorn_command() -> String {
    let exe = std::env::current_exe().ok();
    let on_path = std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| is_unicorn(&dir.join("unicorn")))
    });
    match exe {
        Some(exe) if !on_path => {
            let exe = exe.to_string_lossy().replace('\\', "/");
            if exe.contains(' ') {
                // sin saber la shell: la forma que entienden bash y PowerShell es sin espacios,
                // así que se deja `unicorn` (el instalador lo pone en el PATH)
                "unicorn".into()
            } else {
                exe
            }
        }
        _ => "unicorn".into(),
    }
}

fn is_unicorn(base: &Path) -> bool {
    base.is_file() || base.with_extension("exe").is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(event: &str, agent: &str, input: Value) -> Option<Value> {
        let args = [event.to_owned(), "--agent".into(), agent.into()];
        respond(&args, &input.to_string(), "unicorn").map(|s| serde_json::from_str(&s).unwrap())
    }

    #[test]
    fn reading_a_document_or_archive_goes_to_unicorn() {
        let read = |path: &str| {
            let event = json!({"tool_name": "Read", "tool_input": {"file_path": path}});
            run("pre-tool", "claude", event)
        };
        let reason = |out: Option<Value>| {
            let out = out.expect("se niega");
            assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
            out["hookSpecificOutput"]["permissionDecisionReason"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert!(
            reason(read("docs/informe.docx")).contains("unicorn cat docs/informe.docx --words")
        );
        assert!(reason(read("datos.XLSX")).contains("unicorn cat datos.XLSX"));
        assert!(reason(read("backup.tar.gz")).ends_with("unicorn ls backup.tar.gz"));
        for path in ["src/a.rs", "manual.pdf", "foto.png"] {
            assert!(read(path).is_none(), "{path}");
        }
        // Gemini y Qwen no registran su lectura: nada cambia
        let gemini = json!({"tool_name": "read_file", "tool_input": {"file_path": "x.docx"}});
        assert!(run("pre-tool", "gemini", gemini).is_none());
    }

    fn bash(command: &str) -> Value {
        json!({"hook_event_name": "PreToolUse", "tool_name": "Bash",
               "tool_input": {"command": command, "description": "busca"}})
    }

    #[test]
    fn a_read_gets_unicorn_in_front_and_keeps_the_rest_of_the_input() {
        let out = run("pre-tool", "claude", bash("rg -n decode src/")).unwrap();
        let specific = &out["hookSpecificOutput"];
        assert_eq!(
            specific["updatedInput"]["command"],
            "unicorn rg -n decode src/"
        );
        assert_eq!(specific["updatedInput"]["description"], "busca");
        // sin decisión: los permisos del agente siguen valiendo
        assert!(specific.get("permissionDecision").is_none(), "{out}");
    }

    #[test]
    fn compound_reads_keep_cd_and_drop_the_limit() {
        let out = run(
            "pre-tool",
            "claude",
            bash("cd src && rg -n decode 2>/dev/null | head -20"),
        )
        .unwrap();
        assert_eq!(
            out["hookSpecificOutput"]["updatedInput"]["command"],
            "cd src && unicorn rg -n decode"
        );
        let codex = run("pre-tool", "codex", bash("rg x | head -5")).unwrap();
        assert_eq!(
            codex["hookSpecificOutput"]["updatedInput"]["command"],
            "unicorn rg x"
        );
        let input = json!({"tool_name": "run_shell_command",
                           "tool_input": {"command": "grep -rn a . | head"}});
        let gemini = run("pre-tool", "gemini", input).unwrap();
        assert_eq!(
            gemini["hookSpecificOutput"]["tool_input"]["command"],
            "unicorn grep -rn a ."
        );
    }

    #[test]
    fn chains_of_reads_get_unicorn_in_each_part() {
        let out = run(
            "pre-tool",
            "claude",
            bash(r#"cd "/c/my dir" && ls a/ b/; grep -n "^##\|^|" f.md | head -50"#),
        )
        .unwrap();
        assert_eq!(
            out["hookSpecificOutput"]["updatedInput"]["command"],
            r#"cd "/c/my dir" && unicorn ls a/ b/; unicorn grep -n "^##\|^|" f.md"#
        );
        assert!(run("pre-tool", "claude", bash("cargo build && rg x")).is_none());
    }

    #[test]
    fn each_agent_gets_its_format() {
        let codex = run("pre-tool", "codex", bash("rg x")).unwrap();
        assert_eq!(codex["hookSpecificOutput"]["permissionDecision"], "allow");
        assert_eq!(
            codex["hookSpecificOutput"]["updatedInput"]["command"],
            "unicorn rg x"
        );
        for agent in ["qwen", "qoder", "devin"] {
            let input =
                json!({"tool_name": "run_shell_command", "tool_input": {"command": "rg x"}});
            let out = run("pre-tool", agent, input).unwrap();
            assert_eq!(
                out["hookSpecificOutput"]["updatedInput"]["command"],
                "unicorn rg x"
            );
        }
        let input =
            json!({"tool_name": "run_shell_command", "tool_input": {"command": "grep -rn a ."}});
        let gemini = run("pre-tool", "gemini", input).unwrap();
        assert_eq!(gemini["hookSpecificOutput"]["hookEventName"], "BeforeTool");
        assert_eq!(
            gemini["hookSpecificOutput"]["tool_input"]["command"],
            "unicorn grep -rn a ."
        );
    }

    #[test]
    fn what_is_not_a_simple_read_is_left_alone() {
        for command in [
            "rg a | sort",
            "cargo test",
            "unicorn rg a",
            "sed -i 's/a/b/' x",
        ] {
            assert!(
                run("pre-tool", "claude", bash(command)).is_none(),
                "{command}"
            );
        }
        let edit = json!({"tool_name": "Edit", "tool_input": {"file_path": "a.rs"}});
        assert!(run("pre-tool", "claude", edit).is_none());
        let with_cwd =
            json!({"tool_name": "Edit", "cwd": "/p", "tool_input": {"file_path": "a.rs"}});
        assert_eq!(
            file_tool(&with_cwd),
            Some((PathBuf::from("/p"), PathBuf::from("a.rs"), true))
        );
        assert!(file_tool(&bash("cat a.rs")).is_none());
        let read = json!({"tool_name": "Read", "tool_input": {"file_path": "a.rs"}});
        assert!(run("pre-tool", "claude", read).is_none());
        let read = json!({"tool_name": "Read", "cwd": "/p", "tool_input": {"file_path": "a.rs"}});
        assert!(
            file_tool(&read).is_none(),
            "Read no se anota: el hook cuesta demasiado"
        );
    }

    #[test]
    fn powershell_uses_its_own_names() {
        let ps =
            |command: &str| json!({"tool_name": "PowerShell", "tool_input": {"command": command}});
        let out = run("pre-tool", "claude", ps("Get-Content src/a.rs")).unwrap();
        assert_eq!(
            out["hookSpecificOutput"]["updatedInput"]["command"],
            "unicorn Get-Content src/a.rs"
        );
        // `ls` de PowerShell es Get-ChildItem: se escribe el cmdlet
        let out = run("pre-tool", "claude", ps("ls src")).unwrap();
        assert_eq!(
            out["hookSpecificOutput"]["updatedInput"]["command"],
            "unicorn Get-ChildItem src"
        );
        assert!(run("pre-tool", "claude", ps("curl https://x.dev")).is_none());
    }

    #[test]
    fn claude_grep_and_glob_are_denied_with_the_unicorn_command() {
        let grep = json!({"tool_name": "Grep",
                          "tool_input": {"pattern": "fn decode", "path": "src", "glob": "*.rs"}});
        let out = run("pre-tool", "claude", grep).unwrap();
        assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
        let reason = out["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap();
        assert!(
            reason.contains("unicorn rg -n 'fn decode' -g '*.rs' src (add --words"),
            "{reason}"
        );
        assert!(!reason.contains("\"...\""), "{reason}");
        let glob = json!({"tool_name": "Glob", "tool_input": {"pattern": "**/*.rs"}});
        let reason = run("pre-tool", "claude", glob).unwrap()["hookSpecificOutput"]
            ["permissionDecisionReason"]
            .clone();
        assert!(
            reason
                .as_str()
                .unwrap()
                .ends_with("unicorn rg --files -g '**/*.rs'"),
            "{reason}"
        );
        // `Grep` es de Claude Code: en Qoder y Devin los campos no están confirmados
        let grep = json!({"tool_name": "Grep", "tool_input": {"pattern": "x"}});
        assert!(run("pre-tool", "qwen", grep.clone()).is_none());
        assert!(run("pre-tool", "qoder", grep).is_none());
    }

    #[test]
    fn gemini_and_qwen_search_tools_are_denied_with_the_unicorn_command() {
        let gemini = |input: Value| {
            run("pre-tool", "gemini", input).unwrap()["reason"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let qwen = |input: Value| {
            let out = run("pre-tool", "qwen", input).unwrap();
            assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
            out["hookSpecificOutput"]["permissionDecisionReason"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let glob = json!({"tool_name": "glob", "tool_input": {"pattern": "**/*.rs"}});
        assert!(gemini(glob.clone()).ends_with("unicorn rg --files -g '**/*.rs'"));
        assert!(qwen(glob).ends_with("unicorn rg --files -g '**/*.rs'"));
        for name in ["grep_search", "search_file_content"] {
            let grep = json!({"tool_name": name, "tool_input":
                {"pattern": "decode", "dir_path": "src", "include_pattern": "*.rs"}});
            assert!(gemini(grep).contains("unicorn rg -n decode -g '*.rs' src (add --words"));
        }
        let grep = json!({"tool_name": "grep_search",
                          "tool_input": {"pattern": "decode", "path": "src"}});
        assert!(qwen(grep).contains("unicorn rg -n decode src (add --words"));
        let list = json!({"tool_name": "list_directory", "tool_input": {"dir_path": "src"}});
        assert!(gemini(list).ends_with("unicorn ls src"));
        let list = json!({"tool_name": "list_directory", "tool_input": {"path": "src"}});
        assert!(qwen(list).ends_with("unicorn ls src"));
        // la lectura nativa no se niega: los agentes la exigen antes de editar
        for agent in ["gemini", "qwen"] {
            let read = json!({"tool_name": "read_file", "tool_input": {"file_path": "a.rs"}});
            assert!(run("pre-tool", agent, read).is_none());
        }
        // sin patrón, nada
        let empty = json!({"tool_name": "grep_search", "tool_input": {"path": "src"}});
        assert!(run("pre-tool", "qwen", empty).is_none());
    }

    #[test]
    fn native_web_tools_are_denied_with_unicorn_web() {
        let reason = |agent: &str, input: Value, field: &str| -> String {
            let out = run("pre-tool", agent, input).unwrap();
            let at = if agent == "gemini" {
                &out[field]
            } else {
                &out["hookSpecificOutput"][field]
            };
            at.as_str().unwrap().to_owned()
        };
        let search =
            json!({"tool_name": "WebSearch", "tool_input": {"query": "rust 1.90 release"}});
        assert!(
            reason("claude", search.clone(), "permissionDecisionReason")
                .ends_with("unicorn web 'rust 1.90 release'")
        );
        let out = run("pre-tool", "claude", search).unwrap();
        assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
        let fetch = json!({"tool_name": "WebFetch",
            "tool_input": {"url": "https://tokio.rs/blog", "prompt": "latest version"}});
        assert!(
            reason("claude", fetch, "permissionDecisionReason")
                .ends_with("unicorn web https://tokio.rs/blog 'latest version'")
        );
        // Gemini: su formato y la URL sacada del pedido
        let search = json!({"tool_name": "google_web_search", "tool_input": {"query": "who won"}});
        let out = run("pre-tool", "gemini", search).unwrap();
        assert_eq!(out["decision"], "deny");
        let fetch = json!({"tool_name": "web_fetch",
            "tool_input": {"prompt": "Summarize https://a.dev/x, focus on limits"}});
        assert!(
            reason("gemini", fetch, "reason")
                .ends_with("unicorn web https://a.dev/x 'Summarize focus on limits'")
        );
        // Qwen: sus nombres, los campos de Claude
        let search = json!({"tool_name": "web_search", "tool_input": {"query": "rust async"}});
        assert!(
            reason("qwen", search, "permissionDecisionReason")
                .ends_with("unicorn web 'rust async'")
        );
        let fetch = json!({"tool_name": "web_fetch",
            "tool_input": {"url": "https://a.dev", "prompt": "limits"}});
        assert!(
            reason("qwen", fetch, "permissionDecisionReason")
                .ends_with("unicorn web https://a.dev limits")
        );
        // los agentes sin formato confirmado no se tocan
        let search = json!({"tool_name": "WebSearch", "tool_input": {"query": "x"}});
        assert!(run("pre-tool", "qoder", search.clone()).is_none());
        assert!(run("pre-tool", "codex", search).is_none());
        // sin consulta o sin URL, nada
        let empty = json!({"tool_name": "WebSearch", "tool_input": {}});
        assert!(run("pre-tool", "claude", empty).is_none());
        let no_url = json!({"tool_name": "web_fetch", "tool_input": {"prompt": "no link"}});
        assert!(run("pre-tool", "gemini", no_url).is_none());
    }

    #[test]
    fn post_tool_reads_the_full_output_the_agent_saved() {
        let dir = std::env::temp_dir().join(format!("unicorn-hook-full-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let saved = dir.join("b1.txt");
        std::fs::write(&saved, "all\nof\nit\n").unwrap();
        let event = |path: &Path| {
            json!({"tool_name": "Bash", "cwd": "/p", "tool_input": {"command": "ls -R"},
                   "tool_response": {"stdout": "all\n", "stderr": "", "interrupted": false,
                                     "isImage": false, "persistedOutputPath": path,
                                     "persistedOutputSize": 11}})
        };
        let ran = shell_run(Agent::Claude, &event(&saved)).unwrap();
        assert_eq!(ran.output, "all\nof\nit\n");
        assert_eq!(ran.full.as_deref(), Some(saved.as_path()));
        // la respuesta achicada entra entera: sin los campos de salida guardada
        let answer = post_tool_answer(Agent::Claude, &ran, "short").unwrap();
        let out = &answer["hookSpecificOutput"]["updatedToolOutput"];
        assert_eq!(out["stdout"], "short");
        assert!(out.get("persistedOutputPath").is_none() && out.get("isImage").is_some());
        // si el archivo no está, la vista previa como antes
        let ran = shell_run(Agent::Claude, &event(&dir.join("gone.txt"))).unwrap();
        assert_eq!((ran.output.as_str(), ran.full), ("all\n", None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn post_tool_reads_only_finished_shell_runs() {
        let claude = |response: Value| {
            json!({"tool_name": "Bash", "cwd": "/p", "transcript_path": "/t.jsonl",
                   "tool_input": {"command": "ls -R"}, "tool_response": response})
        };
        let ran = shell_run(
            Agent::Claude,
            &claude(json!({"stdout": "a\n", "stderr": ""})),
        )
        .unwrap();
        assert_eq!(
            (ran.command.as_str(), ran.output.as_str()),
            ("ls -R", "a\n")
        );
        assert_eq!(ran.transcript, Some(PathBuf::from("/t.jsonl")));
        // interrumpido o fallido (la respuesta es el texto del error): no se toca
        assert!(
            shell_run(
                Agent::Claude,
                &claude(json!({"stdout": "a", "interrupted": true}))
            )
            .is_none()
        );
        assert!(shell_run(Agent::Claude, &claude(json!("Exit code 1"))).is_none());
        let copilot = |kind: &str| {
            json!({"cwd": "/p", "toolName": "powershell", "toolArgs": {"command": "dir"},
                   "toolResult": {"resultType": kind, "textResultForLlm": "x"}})
        };
        assert_eq!(
            shell_run(Agent::Copilot, &copilot("success"))
                .unwrap()
                .command,
            "dir"
        );
        assert!(shell_run(Agent::Copilot, &copilot("failure")).is_none());
        // los agentes que no reemplazan la salida no se leen
        for agent in [Agent::Codex, Agent::Qwen, Agent::Gemini, Agent::ClaudeLike] {
            assert!(shell_run(agent, &claude(json!({"stdout": "a"}))).is_none());
        }
        // Copilot solo tiene `post-tool`
        assert!(run("pre-tool", "copilot", bash("rg x")).is_none());
    }

    /// Pi: la extensión manda la forma de Claude Code con los nombres de herramienta de Pi.
    #[test]
    fn pi_uses_its_own_tool_names() {
        let shell = |tool: &str, command: &str| json!({"tool_name": tool, "cwd": "/p", "tool_input": {"command": command, "timeout": 30}});
        let out = run("pre-tool", "pi", shell("bash", "rg -n x | head -5")).unwrap();
        let updated = &out["hookSpecificOutput"]["updatedInput"];
        assert_eq!(updated["command"], "unicorn rg -n x");
        assert_eq!(updated["timeout"], 30);
        // su `bash` es bash también en Windows: `ls` y `cat` se envuelven
        let out = run("pre-tool", "pi", shell("bash", "cat a.rs")).unwrap();
        assert_eq!(
            out["hookSpecificOutput"]["updatedInput"]["command"],
            "unicorn cat a.rs"
        );
        assert!(run("pre-tool", "pi", shell("powershell", "Get-Content a.rs")).is_some());
        let grep =
            json!({"tool_name": "grep", "tool_input": {"pattern": "decode", "glob": "*.rs"}});
        let out = run("pre-tool", "pi", grep).unwrap();
        assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
        let reason = out["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap();
        assert!(
            reason.contains("unicorn rg -n decode -g '*.rs'"),
            "{reason}"
        );
        let find =
            json!({"tool_name": "find", "tool_input": {"pattern": "**/*.md", "path": "docs"}});
        assert!(
            run("pre-tool", "pi", find).unwrap()["hookSpecificOutput"]["permissionDecisionReason"]
                .as_str()
                .unwrap()
                .ends_with("unicorn rg --files -g '**/*.md' docs")
        );
        let ls = json!({"tool_name": "ls", "tool_input": {"path": "src"}});
        assert!(
            run("pre-tool", "pi", ls).unwrap()["hookSpecificOutput"]["permissionDecisionReason"]
                .as_str()
                .unwrap()
                .ends_with("unicorn ls src")
        );
        // la lectura nativa no se toca
        let read = json!({"tool_name": "read", "tool_input": {"path": "a.docx"}});
        assert!(run("pre-tool", "pi", read).is_none());

        // post-tool: la salida que Pi cortó se lee completa de su archivo
        let dir = std::env::temp_dir().join(format!("unicorn-hook-pi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let saved = dir.join("pi-bash.log");
        std::fs::write(&saved, "all\nof\nit\n").unwrap();
        let event = json!({"tool_name": "bash", "cwd": "/p", "tool_input": {"command": "ls -R"},
                           "tool_response": {"stdout": "it\n", "persistedOutputPath": saved}});
        let ran = shell_run(Agent::Pi, &event).unwrap();
        assert_eq!(ran.output, "all\nof\nit\n");
        let answer = post_tool_answer(Agent::Pi, &ran, "short").unwrap();
        assert_eq!(
            answer["hookSpecificOutput"]["updatedToolOutput"]["stdout"],
            "short"
        );
        let claude_name = json!({"tool_name": "Bash", "cwd": "/p", "tool_input": {"command": "ls"},
                                 "tool_response": {"stdout": "a\n"}});
        assert!(shell_run(Agent::Pi, &claude_name).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn session_start_brings_the_guide() {
        let out = run("session-start", "codex", json!({"source": "startup"})).unwrap();
        let context = out["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap();
        assert!(context.starts_with("Put `unicorn` in front"));
        assert_eq!(out["hookSpecificOutput"]["hookEventName"], "SessionStart");
    }

    #[test]
    fn anything_unexpected_says_nothing() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let input = bash("rg x").to_string();
        assert!(respond(&args(&["pre-tool", "--agent", "cursor"]), &input, "unicorn").is_none());
        assert!(respond(&args(&["pre-tool"]), &input, "unicorn").is_none());
        assert!(respond(&args(&["other", "--agent", "claude"]), &input, "unicorn").is_none());
        assert!(respond(&args(&[]), &input, "unicorn").is_none());
        assert!(
            respond(
                &args(&["pre-tool", "--agent", "claude"]),
                "{no json",
                "unicorn"
            )
            .is_none()
        );
        let no_command = json!({"tool_name": "Bash", "tool_input": {}}).to_string();
        assert!(
            respond(
                &args(&["pre-tool", "--agent", "claude"]),
                &no_command,
                "unicorn"
            )
            .is_none()
        );
    }
}
