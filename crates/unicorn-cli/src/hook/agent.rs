//! El protocolo de cada agente: cómo nombra sus herramientas de terminal, cómo llega el evento
//! de un comando ya corrido y en qué JSON espera cada respuesta. Es el único lugar que conoce
//! esos formatos; el resto del hook decide con [`Answer`], sin saber a qué agente le habla.
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use unicorn_core::run::Shell;

/// Formato de la respuesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Agent {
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
    /// MiniMax Code usa el formato de Claude con la herramienta `bash`.
    MiniMax,
    /// Antigravity fusiona `overwrite` con los argumentos de `run_command`.
    Antigravity,
    /// GitHub Copilot CLI: solo `post-tool` (campos en camelCase, `modifiedResult`).
    Copilot,
    /// Pi: el formato de Claude Code con sus herramientas (`bash`, `powershell`, `grep`, `find`,
    /// `ls`). Su `bash` es bash también en Windows (Git Bash).
    Pi,
    /// Hermes Agent: hooks de shell con el dialecto `decision`/`tool_input`/`reason`; su
    /// `terminal` es bash también en Windows (Git Bash). La guía va por `pre_llm_call`, que
    /// corre en cada turno: solo se da en el primero.
    Hermes,
    /// OpenClaw: el formato de Claude Code (lo arma y lo aplica el plugin que escribe el
    /// Manager) con sus herramientas (`exec`, `grep`, `find`, `ls`, `web_search`, `web_fetch`).
    OpenClaw,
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
    "terminal",
];

/// Hosts de `exec` de OpenClaw que no son esta máquina: allá no está `unicorn`.
const OPENCLAW_REMOTE_HOSTS: &[&str] = &["sandbox", "node"];

/// Lo que el hook le responde al agente, sin su formato ([`Agent::render`] lo escribe).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Answer {
    /// Niega la herramienta con este motivo (el comando de Unicorn que la reemplaza).
    Deny(String),
    /// Corre la herramienta con esta entrada (el comando con `unicorn` delante).
    Rewrite(Map<String, Value>),
    /// Contexto para la sesión.
    Context(String),
    /// Reemplaza la salida de un comando: la respuesta original de la herramienta, con `text`
    /// en lugar de la salida.
    Replace { response: Value, text: String },
}

impl Answer {
    /// El tipo de respuesta, para el registro de diagnóstico.
    pub(super) fn kind(&self) -> &'static str {
        match self {
            Answer::Deny(_) => "deny",
            Answer::Rewrite(_) => "rewrite",
            Answer::Context(_) => "context",
            Answer::Replace { .. } => "replace",
        }
    }
}

impl Agent {
    pub(super) fn parse(name: &str) -> Option<Agent> {
        Some(match name {
            "claude" => Agent::Claude,
            "codex" => Agent::Codex,
            "qwen" => Agent::Qwen,
            "qoder" | "devin" => Agent::ClaudeLike,
            "gemini" => Agent::Gemini,
            "minimax" => Agent::MiniMax,
            "antigravity" => Agent::Antigravity,
            "copilot" => Agent::Copilot,
            "pi" => Agent::Pi,
            "hermes" => Agent::Hermes,
            "openclaw" => Agent::OpenClaw,
            _ => return None,
        })
    }

    /// Rutas del nombre y los argumentos de la herramienta en el evento.
    pub(super) fn tool_paths(self) -> (&'static str, &'static str) {
        match self {
            Agent::Antigravity => ("/toolCall/name", "/toolCall/args"),
            _ => ("/tool_name", "/tool_input"),
        }
    }

    pub(super) fn command_key(self) -> &'static str {
        match self {
            Agent::Antigravity => "CommandLine",
            _ => "command",
        }
    }

    /// La shell de `tool` si es una herramienta de terminal; `None` si no lo es.
    pub(super) fn shell(self, tool: &str) -> Option<Shell> {
        let supported = match self {
            Agent::Antigravity => tool == "run_command",
            Agent::MiniMax => tool == "bash",
            _ => SHELL_TOOLS.contains(&tool),
        };
        if !supported {
            return None;
        }
        Some(match tool {
            "PowerShell" | "powershell" => Shell::PowerShell,
            // Claude y Pi tienen `PowerShell` aparte y Hermes no tiene otra: su bash es bash
            // también en Windows (Git Bash)
            _ if matches!(self, Agent::Claude | Agent::Pi | Agent::Hermes) || !cfg!(windows) => {
                Shell::Posix
            }
            _ => Shell::Unknown,
        })
    }

    /// Si el comando de `input` corre en otra máquina, donde no está `unicorn`: no se reescribe.
    /// Hermes no lo dice en el evento; el Manager no le registra el hook si su terminal es remota.
    pub(super) fn runs_elsewhere(self, input: &Map<String, Value>) -> bool {
        let host = input.get("host").and_then(Value::as_str);
        self == Agent::OpenClaw
            && (input.contains_key("node")
                || host.is_some_and(|h| OPENCLAW_REMOTE_HOSTS.contains(&h)))
    }

    /// Si este evento de `session-start` lleva la guía. Hermes lo lanza en cada turno
    /// (`pre_llm_call`) y su contexto se suma al mensaje: solo en el primero.
    pub(super) fn starts_session(self, event: Option<&Value>) -> bool {
        self != Agent::Hermes
            || event
                .and_then(|e| e.pointer("/extra/is_first_turn"))
                .and_then(Value::as_bool)
                == Some(true)
    }

    /// Respuesta de `pre-tool` cuando Unicorn no cambia nada; `None` si alcanza con no imprimir.
    /// `allow` no aprueba: deja decidir a los demás hooks y a la política del agente.
    pub(super) fn pre_tool_pass(self) -> Option<Value> {
        (self == Agent::Antigravity).then(|| json!({"decision": "allow"}))
    }

    /// `answer` en el JSON que espera este agente; `None` si no la admite.
    pub(super) fn render(self, answer: Answer) -> Option<Value> {
        use Agent::*;
        Some(match (self, answer) {
            (Antigravity, Answer::Context(context)) => json!({
                "injectSteps": [{"systemMessage": {"systemMessage": context}}]
            }),
            // Antigravity fusiona el cambio y anuncia cada clave devuelta.
            (Antigravity, Answer::Rewrite(mut input)) => {
                let key = self.command_key();
                json!({"decision": "allow", "overwrite": {(key): input.remove(key)?}})
            }
            (Hermes, Answer::Context(context)) => json!({"context": context}),
            (Hermes, Answer::Deny(reason)) => json!({"decision": "block", "reason": reason}),
            (Hermes, Answer::Rewrite(input)) => json!({"decision": "modify", "tool_input": input}),
            (_, Answer::Context(context)) => json!({"hookSpecificOutput": {
                "hookEventName": "SessionStart",
                "additionalContext": context,
            }}),
            (Gemini | Antigravity, Answer::Deny(reason)) => {
                json!({"decision": "deny", "reason": reason})
            }
            (_, Answer::Deny(reason)) => json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            }}),
            (Claude | Qwen | ClaudeLike | Pi | OpenClaw | MiniMax, Answer::Rewrite(input)) => {
                json!({"hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "updatedInput": input,
                }})
            }
            (Codex, Answer::Rewrite(input)) => json!({"hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "allow",
                "updatedInput": input,
            }}),
            (Gemini, Answer::Rewrite(input)) => json!({"hookSpecificOutput": {
                "hookEventName": "BeforeTool",
                "tool_input": input,
            }}),
            // Copilot solo registra `post-tool`
            (Copilot, Answer::Rewrite(_)) => return None,
            (Claude | Pi, Answer::Replace { mut response, text }) => {
                response["stdout"] = Value::String(text);
                // la salida achicada entra entera: ya no es una salida guardada aparte
                if let Some(fields) = response.as_object_mut() {
                    fields.remove("persistedOutputPath");
                    fields.remove("persistedOutputSize");
                }
                json!({"hookSpecificOutput": {
                    "hookEventName": "PostToolUse",
                    "updatedToolOutput": response,
                }})
            }
            (Copilot, Answer::Replace { mut response, text }) => {
                response["textResultForLlm"] = Value::String(text);
                json!({"modifiedResult": response})
            }
            // Hermes y OpenClaw no dejan reemplazar la salida desde un hook (paso 00 de
            // agentes-hermes-openclaw)
            (
                Codex | Qwen | ClaudeLike | Gemini | Hermes | OpenClaw | MiniMax | Antigravity,
                Answer::Replace { .. },
            ) => {
                return None;
            }
        })
    }
}

/// Un comando de terminal que ya corrió, sacado del evento post-ejecución del agente.
pub(super) struct ShellRun {
    pub(super) command: String,
    pub(super) cwd: PathBuf,
    /// La salida completa: `stdout` (Claude Code) o `textResultForLlm` (Copilot), o el archivo
    /// donde el agente guardó una salida grande.
    pub(super) output: String,
    /// El archivo del agente con la salida completa, si la guardó él (Claude Code).
    pub(super) full: Option<PathBuf>,
    pub(super) transcript: Option<PathBuf>,
    /// La respuesta original de la herramienta: el reemplazo conserva su forma (Claude Code usa
    /// la original si la forma no coincide).
    pub(super) response: Value,
}

impl ShellRun {
    pub(super) fn as_ran(&self) -> unicorn_core::run::after::Ran<'_> {
        unicorn_core::run::after::Ran {
            command: &self.command,
            cwd: &self.cwd,
            stdout: &self.output,
            full: self.full.as_deref(),
            transcript: self.transcript.as_deref(),
        }
    }

    /// La respuesta que reemplaza la salida de este comando por `text`.
    pub(super) fn replaced_by(&self, text: &str) -> Answer {
        Answer::Replace {
            response: self.response.clone(),
            text: text.to_owned(),
        }
    }
}

/// Lee el evento post-ejecución de un comando de terminal; `None` si es otra herramienta, si se
/// interrumpió o falló, o si el agente no permite reemplazar la salida.
pub(super) fn shell_run(agent: Agent, event: &Value) -> Option<ShellRun> {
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
