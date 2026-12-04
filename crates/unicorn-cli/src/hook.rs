//! `unicorn hook <pre-tool|session-start> --agent <cliente>`: lo ejecuta el agente, no una
//! persona. Lee el JSON del evento por stdin y responde por stdout en el formato del agente:
//!
//! - `pre-tool`: si la IA va a correr `rg …` (o `cat`, `Select-String`, `curl`…) en su terminal,
//!   devuelve el mismo comando con `unicorn` delante. Claude Code: `Grep` y `Glob` se niegan con
//!   el comando de Unicorn que los reemplaza. La web nativa (Claude Code: `WebSearch` y
//!   `WebFetch`; Gemini CLI: `google_web_search` y `web_fetch`) se niega con `unicorn web …`.
//! - `session-start`: la guía de uso (la skill sin frontmatter) como contexto de la sesión.
//!
//! Nunca bloquea por un error propio: ante cualquier problema no imprime nada y sale con 0, así
//! el agente sigue con lo que iba a hacer. Tampoco decide permisos: la reescritura sale sin
//! decisión (las reglas del agente siguen valiendo), salvo en Codex, que la exige.
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use unicorn_core::run::{Shell, guide, wraps};

/// Formato de la respuesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Agent {
    /// Claude Code: además tiene `Grep`, `Glob` y una herramienta `PowerShell` aparte.
    Claude,
    /// Como Claude, pero `updatedInput` solo vale con `permissionDecision: "allow"`.
    Codex,
    /// Qwen Code, Qoder y Devin: el formato de Claude.
    ClaudeLike,
    /// `hookSpecificOutput.tool_input`, evento `BeforeTool`.
    Gemini,
}

impl Agent {
    fn parse(name: &str) -> Option<Agent> {
        Some(match name {
            "claude" => Agent::Claude,
            "codex" => Agent::Codex,
            "qwen" | "qoder" | "devin" => Agent::ClaudeLike,
            "gemini" => Agent::Gemini,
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
    if let Some(out) = respond(args, &input, &unicorn_command()) {
        println!("{out}");
    }
    // después de responder: el agente no espera por la memoria
    if args.first().is_some_and(|e| e == "pre-tool")
        && let Some((cwd, path, edit)) = serde_json::from_str(&input)
            .ok()
            .as_ref()
            .and_then(file_tool)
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

/// La respuesta para `args` (`<evento> --agent <cliente>`) y el JSON del agente; `None` si no
/// hay nada que decir. `unicorn` es cómo invocar el binario en la shell del agente.
fn respond(args: &[String], input: &str, unicorn: &str) -> Option<String> {
    let event = args.first()?.as_str();
    let agent = match args.get(1..)? {
        [flag, name] if flag == "--agent" => Agent::parse(name)?,
        _ => return None,
    };
    let out = match event {
        "session-start" => session_start(),
        "pre-tool" => pre_tool(agent, &serde_json::from_str(input).ok()?, unicorn)?,
        _ => return None,
    };
    Some(out.to_string())
}

fn session_start() -> Value {
    json!({"hookSpecificOutput": {
        "hookEventName": "SessionStart",
        "additionalContext": guide(),
    }})
}

fn pre_tool(agent: Agent, event: &Value, unicorn: &str) -> Option<Value> {
    let tool = event.get("tool_name")?.as_str()?;
    let input = event.get("tool_input")?.as_object()?;
    if agent == Agent::Claude && matches!(tool, "Grep" | "Glob") {
        return Some(deny(&replacement(tool, input)?));
    }
    if let Some(command) = web_replacement(agent, tool, input) {
        let reason = format!("Use Unicorn in the terminal instead (search + summary): {command}");
        return Some(match agent {
            Agent::Gemini => json!({"decision": "deny", "reason": reason}),
            _ => deny(&reason),
        });
    }
    if !SHELL_TOOLS.contains(&tool) {
        return None;
    }
    let command = input.get("command")?.as_str()?;
    let shell = match tool {
        "PowerShell" | "powershell" => Shell::PowerShell,
        // Claude tiene `PowerShell` aparte: su `Bash` es bash (Git Bash en Windows)
        _ if agent == Agent::Claude || !cfg!(windows) => Shell::Posix,
        _ => Shell::Unknown,
    };
    if !wraps(command, shell) {
        return None;
    }
    let mut updated = input.clone();
    updated.insert(
        "command".into(),
        Value::String(format!("{unicorn} {}", command.trim_start())),
    );
    Some(match agent {
        Agent::Claude | Agent::ClaudeLike => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "updatedInput": updated,
        }}),
        Agent::Codex => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "allow",
            "updatedInput": updated,
        }}),
        Agent::Gemini => json!({"hookSpecificOutput": {
            "hookEventName": "BeforeTool",
            "tool_input": updated,
        }}),
    })
}

fn deny(reason: &str) -> Value {
    json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": reason,
    }})
}

/// El comando de Unicorn que reemplaza a `Grep` o `Glob`, con su patrón y su ruta.
fn replacement(tool: &str, input: &Map<String, Value>) -> Option<String> {
    let field = |name: &str| input.get(name).and_then(Value::as_str);
    let path = field("path")
        .map(|p| format!(" {}", quote(p)))
        .unwrap_or_default();
    let pattern = quote(field("pattern")?);
    let command = if tool == "Grep" {
        let glob = field("glob")
            .map(|g| format!(" -g {}", quote(g)))
            .unwrap_or_default();
        format!("unicorn rg -n {pattern}{glob}{path} --words \"...\"")
    } else {
        format!("unicorn rg --files -g {pattern}{path}")
    };
    Some(format!(
        "Use Unicorn in the terminal instead (ranked, fewer tokens): {command}"
    ))
}

/// El `unicorn web …` que reemplaza a la búsqueda o la lectura web nativa del agente (solo las
/// confirmadas en su documentación; paso 00 de `unicorn-web`).
fn web_replacement(agent: Agent, tool: &str, input: &Map<String, Value>) -> Option<String> {
    let field = |name: &str| input.get(name).and_then(Value::as_str).map(str::trim);
    match (agent, tool) {
        (Agent::Claude, "WebSearch") | (Agent::Gemini, "google_web_search") => {
            Some(format!("unicorn web {}", quote(field("query")?)))
        }
        (Agent::Claude, "WebFetch") => {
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
            "rg a | head",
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
        assert!(run("pre-tool", "claude", ps("ls src")).is_none());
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
            reason.ends_with("unicorn rg -n 'fn decode' -g '*.rs' src --words \"...\""),
            "{reason}"
        );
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
        // solo en Claude Code
        let grep = json!({"tool_name": "Grep", "tool_input": {"pattern": "x"}});
        assert!(run("pre-tool", "qwen", grep).is_none());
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
