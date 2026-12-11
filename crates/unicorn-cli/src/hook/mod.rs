//! `unicorn hook <pre-tool|post-tool|session-start> --agent <cliente>`: lo ejecuta el agente,
//! no una persona. Lee el JSON del evento por stdin y responde por stdout en el formato del
//! agente:
//!
//! - `pre-tool`: si la IA va a correr `rg …` (o `cat`, `Select-String`, `curl`…) en su terminal,
//!   devuelve el mismo comando con `unicorn` delante (también tras `cd X &&` y sin un `| head`
//!   final). La búsqueda y el listado nativos (Claude Code `Grep`/`Glob`; Gemini y Qwen
//!   `grep_search`, `glob`, `list_directory`; Pi y OpenClaw `grep`, `find`, `ls`; Hermes
//!   `search_files`) se niegan con el comando de Unicorn que los reemplaza; la lectura nativa no.
//!   La web nativa (Claude Code `WebSearch`/`WebFetch`, Gemini `google_web_search`/`web_fetch`,
//!   Qwen y OpenClaw `web_search`/`web_fetch`, Hermes `web_search`/`web_extract`) se niega con
//!   `unicorn web …`.
//! - `post-tool`: el comando de terminal ya corrió tal cual (un script, un bucle); si su salida
//!   es grande y Unicorn la entiende, la reemplaza por la versión achicada
//!   ([`unicorn_core::run::after`]). Solo los agentes que permiten reemplazar la salida de su
//!   terminal: Claude Code y Pi (`updatedToolOutput`) y Copilot CLI (`modifiedResult`).
//!
//! Pi y OpenClaw no tienen hooks de configuración: su extensión o plugin (lo escribe el
//! Manager) arma el evento con la forma de Claude Code y los nombres de herramienta del agente,
//! y aplica la respuesta. Hermes llama al binario con su propio evento y dialecto.
//! - `session-start`: la guía de uso (la skill sin frontmatter) como contexto de la sesión.
//!
//! Nunca bloquea por un error propio: ante cualquier problema no imprime nada y sale con 0, así
//! el agente sigue con lo que iba a hacer (en Antigravity, `pre-tool` responde `allow`, porque
//! exige una decisión). Tampoco decide permisos: la reescritura sale sin
//! decisión salvo en Codex y Antigravity, que la exigen.
mod agent;
#[cfg(test)]
mod tests;
mod tools;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use agent::{Agent, Answer, ShellRun, shell_run};
use serde_json::Value;
use unicorn_core::dev_log;
use unicorn_core::devlog::{self, Stopwatch};
use unicorn_core::run::{guide, invocation, rewrite};

/// Lo que el hook le dice al agente: el tipo de respuesta (para el registro) y el JSON en su
/// formato, o por qué no responde (`Err`). Sin respuesta no se imprime nada y el agente sigue
/// con lo que iba a hacer.
type Decision = Result<(&'static str, Value), Pass>;

/// Por qué el hook no responde. Solo sirve para el diagnóstico (`dev-log`): para el agente, todos
/// son lo mismo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pass {
    UnknownHook,
    UnknownAgent,
    NoEvent,
    NoToolName,
    NoToolInput,
    /// Búsqueda o listado nativo sin un comando de Unicorn equivalente.
    NoReplacement,
    NotShell,
    NoCommand,
    /// El comando de terminal no es una lectura que Unicorn reescriba.
    NotRewritten,
    /// El agente no admite esa respuesta: Copilot no tiene `pre-tool`, y no todos permiten
    /// reemplazar la salida.
    Unsupported,
    /// `post-tool` de otra herramienta, o de un comando interrumpido o fallido.
    NotShellRun,
    /// La salida no se achica.
    NothingToReduce,
    /// `session-start` de un turno que no es el primero (Hermes).
    NotFirstTurn,
    /// El comando corre en otra máquina, donde no está `unicorn` (OpenClaw `sandbox`/`node`).
    RunsElsewhere,
}

/// Punto de entrada desde `main`: siempre termina bien.
pub fn main(args: &[String]) {
    let watch = Stopwatch::start();
    let mut input = String::new();
    let read = std::io::stdin().read_to_string(&mut input);
    let event: Option<Value> = serde_json::from_str(&input).ok();
    dev_log!(
        hook,
        input {
            bytes: input.len(),
            ms: watch.ms(),
            read_error: devlog::error(&read),
            json: event.is_some(),
            payload: event,
        }
    );
    if read.is_err() {
        return;
    }
    if args.first().is_some_and(|e| e == "post-tool") {
        post_tool_main(args, event.as_ref());
        return;
    }
    answer(respond_to(args, event.as_ref(), &unicorn_command()));
    // después de responder: el agente no espera por la memoria
    if args.first().is_some_and(|e| e == "pre-tool")
        && let Some((cwd, path, edit)) = event.as_ref().and_then(file_tool)
    {
        let watch = Stopwatch::start();
        unicorn_core::memory::record_tool(&cwd, &path, edit);
        dev_log!(
            hook,
            after {
                work: "record_tool",
                ms: watch.ms()
            }
        );
    }
}

/// `answer` en el formato de `agent`; `Pass::Unsupported` si el agente no la admite.
fn render(agent: Agent, answer: Answer) -> Decision {
    let kind = answer.kind();
    agent
        .render(answer)
        .map(|out| (kind, out))
        .ok_or(Pass::Unsupported)
}

/// Registra la decisión e imprime la respuesta, si hay. El único lugar que escribe al agente:
/// un stdout cerrado no hace panic (como haría `println!`), así el hook siempre termina bien.
fn answer(decision: Decision) {
    let (kind, out) = match decision {
        Ok(rendered) => rendered,
        Err(reason) => {
            dev_log!(
                hook,
                decision {
                    kind: "pass",
                    reason: format!("{reason:?}")
                }
            );
            return;
        }
    };
    let text = out.to_string();
    dev_log!(hook, decision { kind, answer: out });
    let mut stdout = std::io::stdout().lock();
    let written = writeln!(stdout, "{text}").and_then(|()| stdout.flush());
    dev_log!(
        hook,
        output {
            bytes: text.len() + 1,
            error: devlog::error(&written),
        }
    );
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

/// La respuesta para `args` (`<evento> --agent <cliente>`) y el evento del agente (`None` si no
/// era JSON). `unicorn` es cómo invocar el binario en la shell del agente.
fn respond_to(args: &[String], event: Option<&Value>, unicorn: &str) -> Decision {
    let hook = args.first().ok_or(Pass::UnknownHook)?.as_str();
    let agent = agent_of(args).ok_or(Pass::UnknownAgent)?;
    let answer = match hook {
        "session-start" if !agent.starts_session(event) => return Err(Pass::NotFirstTurn),
        "session-start" => session_start(event),
        "pre-tool" => match event
            .ok_or(Pass::NoEvent)
            .and_then(|e| pre_tool(agent, e, unicorn))
        {
            Ok(answer) => answer,
            Err(reason) => return pre_tool_pass(agent, reason),
        },
        _ => return Err(Pass::UnknownHook),
    };
    render(agent, answer)
}

/// `pre-tool` sin cambios: casi todos los agentes siguen sin salida, pero Antigravity exige una
/// decisión y una salida vacía puede rechazar la herramienta.
fn pre_tool_pass(agent: Agent, reason: Pass) -> Decision {
    agent
        .pre_tool_pass()
        .map(|out| ("pass-allow", out))
        .ok_or(reason)
}

/// `post-tool`: responde y, si reemplazó la salida (reordenada o achicada), lo suma a las
/// estadísticas del proyecto.
fn post_tool_main(args: &[String], event: Option<&Value>) {
    let (agent, ran) = match post_tool_run(args, event) {
        Ok(found) => found,
        Err(reason) => return answer(Err(reason)),
    };
    let watch = Stopwatch::start();
    let reduced = unicorn_core::run::after::reduce(&ran.as_ran());
    dev_log!(
        hook,
        reduce {
            ms: watch.ms(),
            command: ran.command,
            output_bytes: ran.output.len(),
            tokens: reduced.as_ref().map(|r| (r.tokens_before, r.tokens_after)),
        }
    );
    answer(
        reduced
            .as_ref()
            .ok_or(Pass::NothingToReduce)
            .and_then(|r| render(agent, ran.replaced_by(&r.text))),
    );
    if let Some(r) = reduced {
        let watch = Stopwatch::start();
        let root = unicorn_core::stats::project_root(&ran.cwd);
        unicorn_core::stats::record_reduced(&root, r.tokens_before as u64, r.tokens_after as u64);
        dev_log!(
            hook,
            after {
                work: "record_reduced",
                ms: watch.ms()
            }
        );
    }
}

/// El agente y el comando de terminal que terminó, o por qué `post-tool` no tiene nada que hacer.
fn post_tool_run(args: &[String], event: Option<&Value>) -> Result<(Agent, ShellRun), Pass> {
    let agent = agent_of(args).ok_or(Pass::UnknownAgent)?;
    let ran = event
        .and_then(|e| shell_run(agent, e))
        .ok_or(Pass::NotShellRun)?;
    Ok((agent, ran))
}

/// El `--agent` de los argumentos.
fn agent_of(args: &[String]) -> Option<Agent> {
    match args.get(1..)? {
        [flag, name] if flag == "--agent" => Agent::parse(name),
        _ => None,
    }
}

/// La guía de uso y, con la memoria de sesiones, la línea de temas pendientes.
fn session_start(event: Option<&Value>) -> Answer {
    let mut context = guide().to_owned();
    let watch = Stopwatch::start();
    let memory_line = session_memory_line(event);
    dev_log!(
        hook,
        after {
            work: "session_memory_line",
            ms: watch.ms(),
            found: memory_line.is_some(),
        }
    );
    if let Some(line) = memory_line {
        context.push('\n');
        context.push_str(&line);
    }
    Answer::Context(context)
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

/// Una herramienta nativa que Unicorn reemplaza se niega con su comando; una lectura en la
/// terminal se reescribe con `unicorn` delante.
fn pre_tool(agent: Agent, event: &Value, unicorn: &str) -> Result<Answer, Pass> {
    let (name_key, input_key) = agent.tool_paths();
    let tool = event
        .pointer(name_key)
        .and_then(Value::as_str)
        .ok_or(Pass::NoToolName)?;
    let input = event
        .pointer(input_key)
        .and_then(Value::as_object)
        .ok_or(Pass::NoToolInput)?;
    if let Some(reason) = tools::denial(agent, tool, input)? {
        return Ok(Answer::Deny(reason));
    }
    let shell = agent.shell(tool).ok_or(Pass::NotShell)?;
    if agent.runs_elsewhere(input) {
        return Err(Pass::RunsElsewhere);
    }
    let command_key = agent.command_key();
    let command = input
        .get(command_key)
        .and_then(Value::as_str)
        .ok_or(Pass::NoCommand)?;
    let rewritten =
        rewrite(command, shell, &invocation(unicorn, shell)).ok_or(Pass::NotRewritten)?;
    let mut updated = input.clone();
    updated.insert(command_key.into(), Value::String(rewritten));
    Ok(Answer::Rewrite(updated))
}

/// `unicorn` si está en el PATH (lo agrega el instalador); si no, la ruta de este binario. Una
/// sesión del agente fija su PATH al arrancar: si arrancó antes de la instalación, no lo tiene.
/// Las comillas según la shell las pone [`invocation`].
fn unicorn_command() -> String {
    let exe = std::env::current_exe().ok();
    let on_path = std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| is_unicorn(&dir.join("unicorn")))
    });
    match exe {
        Some(exe) if !on_path => exe.to_string_lossy().replace('\\', "/"),
        _ => "unicorn".into(),
    }
}

fn is_unicorn(base: &Path) -> bool {
    base.is_file() || base.with_extension("exe").is_file()
}
