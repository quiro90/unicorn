//! Mapeo heurístico de un servidor MCP: qué herramienta busca, cuál lee y cómo se convierte
//! su respuesta en candidatos. `sources.toml` ([`McpMapping`]) corrige cada paso.
use anyhow::{Context, Result, anyhow, bail};
use rmcp::model::{CallToolResult, Tool};
use serde_json::{Map, Value};

use crate::sources::McpMapping;
use crate::{Candidate, Origin};

/// Palabras que delatan una herramienta de búsqueda, de más a menos preferida.
const SEARCH_WORDS: [&str; 3] = ["search", "query", "find"];

/// Y una de lectura.
const READ_WORDS: [&str; 3] = ["get", "read", "fetch"];

/// Verbos de escritura: una herramienta con alguno de ellos como palabra de su nombre nunca
/// se usa (los MCP externos son de solo lectura).
const WRITE_VERBS: [&str; 19] = [
    "create", "update", "delete", "remove", "send", "post", "write", "edit", "set", "add", "move",
    "merge", "close", "assign", "comment", "upload", "publish", "execute", "run",
];

/// Nombres habituales del parámetro de texto de una búsqueda.
const QUERY_PARAMS: [&str; 6] = ["query", "q", "text", "term", "keyword", "search"];

/// Fragmentos del nombre del parámetro que identifica lo que se lee.
const ID_PARAMS: [&str; 5] = ["id", "url", "uri", "key", "path"];

/// Campos de cada resultado, en orden de preferencia (el de `sources.toml` va primero).
const TITLE_FIELDS: [&str; 4] = ["title", "name", "summary", "key"];
const ID_FIELDS: [&str; 3] = ["id", "key", "number"];
const URL_FIELDS: [&str; 3] = ["url", "html_url", "link"];
const DESCRIPTION_FIELDS: [&str; 3] = ["description", "body", "snippet"];

/// Profundidad máxima al buscar arreglos de objetos dentro de la respuesta.
const MAX_DEPTH: usize = 3;

/// Largo máximo del título (de un bloque de texto) y de la descripción, en caracteres.
const MAX_TITLE: usize = 120;
const MAX_DESCRIPTION: usize = 1000;

/// Herramienta elegida y el parámetro de texto al que va la entrada.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Call {
    pub tool: String,
    pub param: String,
}

/// La herramienta de búsqueda: la del mapeo o la primera cuyo nombre contiene `search` (o
/// `query`/`find`) y que tiene un parámetro de texto obligatorio. Nunca una de escritura.
pub(super) fn search_call(tools: &[Tool], mapping: &McpMapping) -> Result<Call> {
    choose(tools, mapping.tool.as_deref(), &SEARCH_WORDS, |tool| {
        (mapping.query_param.clone()).or_else(|| query_param(tool))
    })?
    .context("el servidor no tiene herramienta de búsqueda (fijá `tool` en su mapeo)")
}

/// La herramienta de lectura: la del mapeo o la primera `get`/`read`/`fetch` con un
/// parámetro de id o URL obligatorio. Nunca una de escritura.
pub(super) fn read_call(tools: &[Tool], mapping: &McpMapping) -> Result<Call> {
    choose(tools, mapping.read_tool.as_deref(), &READ_WORDS, |tool| {
        (mapping.read_param.clone()).or_else(|| id_param(tool))
    })?
    .context("el servidor no tiene herramienta de lectura (fijá `read_tool` en su mapeo)")
}

/// La herramienta de nombre `fixed` (error si es de escritura) o, sin ella, la primera de
/// solo lectura por palabra de `words` (en ese orden) para la que `param` encuentra el
/// parámetro de entrada.
fn choose(
    tools: &[Tool],
    fixed: Option<&str>,
    words: &[&str],
    param: impl Fn(&Tool) -> Option<String>,
) -> Result<Option<Call>> {
    let call = |tool: &Tool| {
        Some(Call {
            tool: tool.name.to_string(),
            param: param(tool)?,
        })
    };
    match fixed {
        Some(name) => {
            let Some(tool) = tools.iter().find(|t| t.name == name) else {
                return Ok(None);
            };
            if !is_read_only(tool) {
                bail!("la herramienta `{name}` modifica datos: solo se admiten las de lectura");
            }
            Ok(call(tool))
        }
        None => Ok(words.iter().find_map(|word| {
            let named = tools
                .iter()
                .filter(|t| is_read_only(t) && t.name.to_lowercase().contains(word));
            named.into_iter().find_map(call)
        })),
    }
}

/// La herramienta no modifica nada: ningún verbo de escritura en su nombre y sin las
/// anotaciones `readOnlyHint = false` ni `destructiveHint = true`.
fn is_read_only(tool: &Tool) -> bool {
    let hints = tool.annotations.as_ref();
    let declared_write =
        hints.is_some_and(|a| a.read_only_hint == Some(false) || a.destructive_hint == Some(true));
    !declared_write && !words_of(&tool.name).any(|word| WRITE_VERBS.contains(&word.as_str()))
}

/// Palabras en minúsculas de un nombre, separadas por `_`, `-` (o cualquier símbolo) y por
/// camelCase: `deleteItem` y `delete-item` dan `delete`, `item`.
fn words_of(name: &str) -> impl Iterator<Item = String> {
    let mut words = vec![];
    let mut current = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        let boundary = !c.is_alphanumeric() || (c.is_uppercase() && prev_lower);
        if boundary && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
        if c.is_alphanumeric() {
            current.extend(c.to_lowercase());
        }
        prev_lower = c.is_lowercase();
    }
    words.push(current);
    words.into_iter().filter(|w| !w.is_empty())
}

/// Parámetros de texto obligatorios de la herramienta, en el orden del esquema.
fn required_strings(tool: &Tool) -> Vec<&str> {
    let schema = &tool.input_schema;
    let properties = schema.get("properties").and_then(Value::as_object);
    let is_string = |name: &str| match properties
        .and_then(|p| p.get(name))
        .and_then(|p| p.get("type"))
    {
        Some(Value::String(kind)) => kind == "string",
        Some(Value::Array(kinds)) => kinds.iter().any(|k| k == "string"),
        _ => false,
    };
    schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|name| is_string(name))
        .collect()
}

/// Parámetro de la consulta: uno con nombre habitual o, si no, el primer texto obligatorio.
fn query_param(tool: &Tool) -> Option<String> {
    let required = required_strings(tool);
    let usual = required
        .iter()
        .find(|p| QUERY_PARAMS.contains(&p.to_lowercase().as_str()));
    usual.or(required.first()).map(|p| (*p).to_owned())
}

/// Parámetro que identifica lo que se lee: un texto obligatorio con aspecto de id o URL.
fn id_param(tool: &Tool) -> Option<String> {
    let looks_like_id = |p: &&str| ID_PARAMS.iter().any(|n| p.to_lowercase().contains(n));
    let required = required_strings(tool);
    required.into_iter().find(looks_like_id).map(str::to_owned)
}

/// Texto de los bloques de la respuesta, unidos; sin texto, el contenido estructurado.
pub(super) fn text_of(result: &CallToolResult) -> String {
    let text = texts(result).join("\n\n");
    match (text.is_empty(), &result.structured_content) {
        (true, Some(value)) => serde_json::to_string_pretty(value).unwrap_or_default(),
        _ => text,
    }
}

fn texts(result: &CallToolResult) -> Vec<&str> {
    result
        .content
        .iter()
        .filter_map(|block| Some(block.as_text()?.text.trim()))
        .filter(|text| !text.is_empty())
        .collect()
}

/// Candidatos de la respuesta de una búsqueda. Si trae JSON (en `structuredContent` o como
/// texto), salen de los arreglos de objetos; si es texto plano, cada bloque es uno.
pub(super) fn candidates(
    server: &str,
    result: &CallToolResult,
    mapping: &McpMapping,
) -> Vec<Candidate> {
    let texts = texts(result);
    let documents: Vec<Value> = match &result.structured_content {
        Some(value) => vec![value.clone()],
        None => texts
            .iter()
            .filter_map(|text| serde_json::from_str(text).ok())
            .collect(),
    };
    if documents.is_empty() {
        return texts.into_iter().map(|t| plain(server, t)).collect();
    }
    documents
        .iter()
        .flat_map(items)
        .filter_map(|item| object(server, item, mapping))
        .collect()
}

/// Objetos de los arreglos de la respuesta; si no hay arreglos pero la respuesta es un
/// objeto, él mismo es el resultado.
fn items(document: &Value) -> Vec<&Map<String, Value>> {
    fn collect<'a>(value: &'a Value, depth: usize, out: &mut Vec<&'a Map<String, Value>>) {
        match value {
            Value::Array(items) => out.extend(items.iter().filter_map(Value::as_object)),
            Value::Object(map) if depth > 0 => {
                map.values().for_each(|v| collect(v, depth - 1, out));
            }
            _ => {}
        }
    }
    let mut found = vec![];
    collect(document, MAX_DEPTH, &mut found);
    if found.is_empty()
        && let Some(single) = document.as_object()
    {
        found.push(single);
    }
    found
}

/// Un objeto de la respuesta como candidato; `None` si no tiene nada que mostrar.
fn object(server: &str, item: &Map<String, Value>, mapping: &McpMapping) -> Option<Candidate> {
    let pick = |custom: &Option<String>, defaults: &[&str]| {
        let custom = custom.iter().map(String::as_str);
        custom
            .chain(defaults.iter().copied())
            .find_map(|path| scalar(lookup(item, path)?))
    };
    let (title, description) = (
        pick(&mapping.title, &TITLE_FIELDS),
        pick(&mapping.description, &DESCRIPTION_FIELDS),
    );
    let (id, url) = (
        pick(&mapping.id, &ID_FIELDS),
        pick(&mapping.url, &URL_FIELDS),
    );
    let id = id.or_else(|| url.clone()).or_else(|| title.clone())?;
    let origin = Origin::Mcp {
        server: server.to_owned(),
        id: id.clone(),
        url,
    };
    Some(Candidate::external(
        origin,
        title.unwrap_or(id),
        clip(&description.unwrap_or_default(), MAX_DESCRIPTION),
    ))
}

/// Un bloque de texto plano: la primera línea es el título y el bloque entero, la descripción.
fn plain(server: &str, text: &str) -> Candidate {
    let title = clip(text.lines().next().unwrap_or_default().trim(), MAX_TITLE);
    let origin = Origin::Mcp {
        server: server.to_owned(),
        id: title.clone(),
        url: None,
    };
    Candidate::external(origin, title, clip(text, MAX_DESCRIPTION))
}

/// Campo `path` (con puntos para entrar en objetos) de un objeto.
fn lookup<'a>(item: &'a Map<String, Value>, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let first = item.get(parts.next()?)?;
    parts.try_fold(first, |value, key| value.get(key))
}

/// Texto de un valor escalar no vacío.
fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_owned()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn clip(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

/// Parámetros de una llamada con un solo argumento de texto.
pub(super) fn arguments(call: &Call, input: &str) -> Map<String, Value> {
    Map::from_iter([(call.param.clone(), Value::String(input.to_owned()))])
}

/// El id de una referencia `mcp:<servidor>:<id>`.
pub(super) fn id_of<'a>(reference: &'a str, server: &str) -> Result<&'a str> {
    reference
        .strip_prefix("mcp:")
        .and_then(|rest| rest.strip_prefix(server))
        .and_then(|rest| rest.strip_prefix(':'))
        .filter(|id| !id.is_empty())
        .ok_or_else(|| anyhow!("`{reference}` no es una referencia del servidor `{server}`"))
}

/// Falla si la respuesta de la herramienta es un error, con su texto.
pub(super) fn ensure_success(result: &CallToolResult) -> Result<()> {
    if result.is_error != Some(true) {
        return Ok(());
    }
    match text_of(result).as_str() {
        "" => bail!("la herramienta devolvió un error"),
        text => bail!("{}", clip(text, MAX_DESCRIPTION)),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rmcp::model::{ContentBlock, ToolAnnotations};
    use serde_json::json;

    use super::*;

    fn tool(name: &str, required: &[(&str, &str)]) -> Tool {
        let properties: Map<String, Value> = required
            .iter()
            .map(|(p, kind)| ((*p).to_owned(), json!({ "type": kind })))
            .collect();
        let names: Vec<&str> = required.iter().map(|(p, _)| *p).collect();
        let Value::Object(schema) =
            json!({"type": "object", "properties": properties, "required": names})
        else {
            unreachable!()
        };
        Tool::new(name.to_owned(), "", Arc::new(schema))
    }

    fn none() -> McpMapping {
        McpMapping::default()
    }

    #[test]
    fn search_tool_is_the_first_one_with_a_required_text_param() {
        let tools = [
            tool("list_projects", &[]),
            tool("search_users", &[("limit", "integer")]),
            tool("search_issues", &[("jql", "string")]),
            tool("find_docs", &[("q", "string")]),
        ];
        let call = search_call(&tools, &none()).unwrap();
        assert_eq!(
            (call.tool.as_str(), call.param.as_str()),
            ("search_issues", "jql")
        );

        let only_find = [tool("find_docs", &[("limit", "integer"), ("q", "string")])];
        assert_eq!(search_call(&only_find, &none()).unwrap().param, "q");
        assert!(search_call(&[tool("get_issue", &[("id", "string")])], &none()).is_err());
    }

    #[test]
    fn mapping_overrides_tool_and_param() {
        let tools = [
            tool("search_issues", &[("jql", "string")]),
            tool("lookup", &[("expr", "string")]),
        ];
        let mapping = McpMapping {
            tool: Some("lookup".into()),
            ..none()
        };
        assert_eq!(search_call(&tools, &mapping).unwrap().param, "expr");
        let mapping = McpMapping {
            tool: Some("lookup".into()),
            query_param: Some("other".into()),
            ..none()
        };
        assert_eq!(search_call(&tools, &mapping).unwrap().param, "other");
        let missing = McpMapping {
            tool: Some("nope".into()),
            ..none()
        };
        assert!(search_call(&tools, &missing).is_err());
    }

    #[test]
    fn read_tool_needs_an_id_or_url_param() {
        let tools = [
            tool("get_current_user", &[]),
            tool("fetch_page", &[("page_url", "string")]),
            tool("get_issue", &[("issue_key", "string")]),
        ];
        // `get` se prefiere a `fetch`; `get_current_user` no tiene a qué aplicar el id.
        let call = read_call(&tools, &none()).unwrap();
        assert_eq!(
            (call.tool.as_str(), call.param.as_str()),
            ("get_issue", "issue_key")
        );
        assert!(read_call(&[tool("get_all", &[("limit", "integer")])], &none()).is_err());
    }

    #[test]
    fn write_tools_are_never_chosen() {
        let tools = [
            tool("delete_item", &[("id", "string")]),
            tool("searchAndUpdate", &[("q", "string")]),
            tool("search_items", &[("q", "string")]),
        ];
        assert_eq!(search_call(&tools, &none()).unwrap().tool, "search_items");
        let only_write = [tool("delete_search", &[("q", "string")])];
        assert!(search_call(&only_write, &none()).is_err());
        // `set` es una palabra, pero `settings` no
        assert!(is_read_only(&tool("search_settings", &[])));
        assert!(!is_read_only(&tool("set-value", &[])));
        assert!(!is_read_only(&tool("RunQuery", &[])));
        // las anotaciones del servidor también cuentan
        let mut annotated = tool("search_docs", &[("q", "string")]);
        annotated.annotations = Some(ToolAnnotations::new().read_only(false));
        assert!(search_call(&[annotated], &none()).is_err());
        let mut destructive = tool("find_docs", &[("q", "string")]);
        destructive.annotations = Some(ToolAnnotations::new().destructive(true));
        assert!(!is_read_only(&destructive));
        let mut safe = tool("find_docs", &[("q", "string")]);
        safe.annotations = Some(ToolAnnotations::new().read_only(true));
        assert!(is_read_only(&safe));
    }

    #[test]
    fn a_pinned_write_tool_is_a_config_error() {
        let tools = [tool("delete_item", &[("id", "string")])];
        let mapping = McpMapping {
            tool: Some("delete_item".into()),
            ..none()
        };
        let err = search_call(&tools, &mapping).unwrap_err();
        assert!(err.to_string().contains("modifica datos"), "{err}");
        let mapping = McpMapping {
            read_tool: Some("delete_item".into()),
            ..none()
        };
        assert!(read_call(&tools, &mapping).is_err());
    }

    fn structured(value: Value) -> CallToolResult {
        CallToolResult::structured(value)
    }

    #[test]
    fn json_arrays_of_objects_become_candidates() {
        let result = structured(json!({
            "total": 2,
            "issues": [
                {"key": "A-1", "summary": "Login falla", "html_url": "https://x/A-1", "body": "detalle"},
                {"id": 7, "title": "Otro", "description": "d", "tags": ["x"]},
                {"nada": true}
            ]
        }));
        let found = candidates("jira", &result, &none());
        let refs: Vec<String> = found
            .iter()
            .map(|c| c.origin.reference().to_string())
            .collect();
        // el tercero no tiene título, id ni url: se descarta
        assert_eq!(refs, ["mcp:jira:A-1", "mcp:jira:7"]);
        assert_eq!(found[0].symbol.as_deref(), Some("Login falla"));
        assert_eq!(found[0].content, "detalle");
        assert!(
            matches!(&found[0].origin, Origin::Mcp { url: Some(u), .. } if u == "https://x/A-1")
        );
    }

    #[test]
    fn json_text_blocks_and_nested_arrays_are_understood() {
        let text = r#"{"data": {"items": [{"name": "uno", "id": "1"}]}}"#;
        let result = CallToolResult::success(vec![ContentBlock::text(text)]);
        let found = candidates("s", &result, &none());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].symbol.as_deref(), Some("uno"));

        let single = structured(json!({"id": "9", "title": "Solo"}));
        assert_eq!(candidates("s", &single, &none()).len(), 1);
    }

    #[test]
    fn mapping_fields_accept_dotted_paths() {
        let result = structured(json!([{"key": "K-1", "fields": {"summary": "Anidado"}}]));
        let mapping = McpMapping {
            title: Some("fields.summary".into()),
            ..none()
        };
        let found = candidates("s", &result, &mapping);
        assert_eq!(found[0].symbol.as_deref(), Some("Anidado"));
    }

    #[test]
    fn plain_text_blocks_are_one_candidate_each() {
        let result = CallToolResult::success(vec![
            ContentBlock::text("Guía\ncómo configurar"),
            ContentBlock::text("[1, 2]"),
            ContentBlock::text("Otra\nmás"),
        ]);
        // un bloque con JSON hace que la respuesta se lea como JSON (aquí, sin objetos)
        assert!(candidates("s", &result, &none()).is_empty());

        let result = CallToolResult::success(vec![
            ContentBlock::text("Guía\ncómo configurar"),
            ContentBlock::text("Otra\nmás"),
        ]);
        let found = candidates("s", &result, &none());
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].symbol.as_deref(), Some("Guía"));
        assert_eq!(found[0].content, "Guía\ncómo configurar");
    }

    #[test]
    fn id_of_checks_the_server() {
        assert_eq!(id_of("mcp:jira:A-1", "jira").unwrap(), "A-1");
        assert_eq!(id_of("mcp:jira:a:b", "jira").unwrap(), "a:b");
        assert!(id_of("mcp:otro:A-1", "jira").is_err());
        assert!(id_of("web:x", "jira").is_err());
    }

    #[test]
    fn error_results_fail_with_their_text() {
        let error = CallToolResult::error(vec![ContentBlock::text("boom")]);
        assert_eq!(ensure_success(&error).unwrap_err().to_string(), "boom");
        assert!(ensure_success(&structured(json!([]))).is_ok());
    }

    #[test]
    fn clip_respects_char_boundaries() {
        assert_eq!(clip("ñandú", 3), "ñan…");
        assert_eq!(clip("ab", 3), "ab");
    }
}
