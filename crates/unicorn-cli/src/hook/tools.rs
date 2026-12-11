//! Las herramientas nativas de cada agente que Unicorn reemplaza (lectura de documentos,
//! búsqueda, listado y web) y el comando de Unicorn que se le propone a la IA en su lugar.
use serde_json::{Map, Value};
use unicorn_core::content::{archive, office};

use super::Pass;
use super::agent::Agent;

/// El motivo para negar `tool`, con el comando de Unicorn que la reemplaza. `Ok(None)` si no es
/// una herramienta que se niegue; `Err` si lo es pero falta el patrón para armar el comando.
pub(super) fn denial(
    agent: Agent,
    tool: &str,
    input: &Map<String, Value>,
) -> Result<Option<String>, Pass> {
    if let Some(reason) = opaque_read(agent, tool, input) {
        return Ok(Some(reason));
    }
    if let Some(search) = native_search(agent, tool, input) {
        return search
            .replacement(input)
            .map(Some)
            .ok_or(Pass::NoReplacement);
    }
    Ok(web_replacement(agent, tool, input).map(|command| {
        format!("Use Unicorn in the terminal instead (search + summary): {command}")
    }))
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
fn native_search(agent: Agent, tool: &str, input: &Map<String, Value>) -> Option<NativeSearch> {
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
        // OpenClaw usa las herramientas de Pi, con los mismos campos
        (Agent::OpenClaw, "grep") => search(Grep, "pattern", "path", Some("glob")),
        (Agent::OpenClaw, "find") => search(Glob, "pattern", "path", None),
        (Agent::OpenClaw, "ls") => search(List, "", "path", None),
        // Hermes: una sola herramienta; `target: "name"` busca nombres de archivo
        (Agent::Hermes, "search_files")
            if input.get("target").and_then(Value::as_str) == Some("name") =>
        {
            search(Glob, "pattern", "path", None)
        }
        (Agent::Hermes, "search_files") => search(Grep, "pattern", "path", Some("file_glob")),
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
        | (Agent::Qwen | Agent::OpenClaw | Agent::Hermes, "web_search") => {
            Some(format!("unicorn web {}", quote(field("query")?)))
        }
        // Qwen y OpenClaw: los mismos campos que Claude (`url`, `prompt` si lo hay)
        (Agent::Claude, "WebFetch") | (Agent::Qwen | Agent::OpenClaw, "web_fetch") => {
            let url = field("url")?;
            Some(match field("prompt").filter(|p| !p.is_empty()) {
                Some(prompt) => format!("unicorn web {} {}", quote(url), quote(prompt)),
                None => format!("unicorn web {}", quote(url)),
            })
        }
        // Hermes: hasta cinco URLs por llamada; un `unicorn web` por cada una
        (Agent::Hermes, "web_extract") => {
            let commands: Vec<String> = input
                .get("urls")?
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .map(|url| format!("unicorn web {}", quote(url.trim())))
                .collect();
            (!commands.is_empty()).then(|| commands.join(" ; "))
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
