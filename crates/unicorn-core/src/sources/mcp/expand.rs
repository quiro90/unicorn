//! Expansión de `${…}` en la definición de un servidor MCP (`command`, `args` y valores de
//! `env`): los clientes de IA guardan los secretos como referencias y el servidor tiene que
//! arrancar con el valor real.
//!
//! Formas: `${VAR}`, `${VAR:-default}` y `${env:VAR}`. Una variable sin valor ni default queda
//! vacía y suma un aviso; cualquier otra forma `${x:…}` (`${input:…}` pide un dato a la
//! persona) deja el servidor desactivado. Lo expandido solo sirve para lanzar el proceso: el
//! hash de salud se calcula sobre la definición original.
//!
//! Un valor de `env` con la forma `key:ID` se toma de las keys de Unicorn (entorno o almacén
//! seguro): si no existe, el servidor queda desactivado.
use std::collections::BTreeMap;

use crate::sources::{KeyStore, McpServer, resolve_key};

/// Prefijo de un valor de `env` que referencia una key de Unicorn.
const KEY_PREFIX: &str = "key:";

/// Motivo con el que queda desactivado un servidor que pide un dato interactivo.
pub(super) const INTERACTIVE_REASON: &str = "requiere input interactivo";

/// Servidor con las variables ya resueltas.
pub(super) struct Expanded {
    pub server: McpServer,
    /// Variables que no tenían valor (una vez cada una).
    pub warnings: Vec<String>,
}

/// Expande `server` con `variables` y `keys`; `Err(motivo)` si no se puede arrancar sin ayuda.
pub(super) fn expand(
    server: &McpServer,
    variables: &BTreeMap<String, String>,
    keys: &dyn KeyStore,
) -> Result<Expanded, String> {
    let mut missing = vec![];
    let mut text = |input: &str| substitute(input, variables, &mut missing);
    let expanded = McpServer {
        command: text(&server.command)?,
        args: server
            .args
            .iter()
            .map(|a| text(a))
            .collect::<Result<_, _>>()?,
        env: server
            .env
            .iter()
            .map(|(name, value)| match value.strip_prefix(KEY_PREFIX) {
                Some(id) => Ok((name.clone(), key(keys, id)?)),
                None => Ok((name.clone(), text(value)?)),
            })
            .collect::<Result<_, String>>()?,
        mapping: server.mapping.clone(),
    };
    missing.sort();
    missing.dedup();
    Ok(Expanded {
        server: expanded,
        warnings: missing
            .into_iter()
            .map(|name| format!("variable {name} sin definir"))
            .collect(),
    })
}

/// La key `id`; sin ella el servidor no puede arrancar.
fn key(keys: &dyn KeyStore, id: &str) -> Result<String, String> {
    resolve_key(keys, id).ok_or_else(|| format!("falta la key {id}"))
}

/// Reemplaza cada `${…}` de `input`; las variables sin valor se anotan en `missing`.
fn substitute(
    input: &str,
    variables: &BTreeMap<String, String>,
    missing: &mut Vec<String>,
) -> Result<String, String> {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("${") {
        let Some(len) = rest[start..].find('}') else {
            break; // sin cierre: es texto literal
        };
        out.push_str(&rest[..start]);
        let reference = &rest[start + 2..start + len];
        out.push_str(&resolve(reference, variables, missing)?);
        rest = &rest[start + len + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Valor de la referencia (lo que va entre las llaves).
fn resolve(
    reference: &str,
    variables: &BTreeMap<String, String>,
    missing: &mut Vec<String>,
) -> Result<String, String> {
    let (name, default) = match reference.split_once(":-") {
        Some((name, default)) => (name, Some(default)),
        None => (reference.strip_prefix("env:").unwrap_or(reference), None),
    };
    if name.contains(':') {
        return Err(format!("{INTERACTIVE_REASON} (`${{{reference}}}`)"));
    }
    match (lookup(variables, name), default) {
        (Some(value), _) => Ok(value.to_owned()),
        (None, Some(default)) => Ok(default.to_owned()),
        (None, None) => {
            missing.push(name.to_owned());
            Ok(String::new())
        }
    }
}

/// Valor no vacío de la variable; en Windows los nombres no distinguen mayúsculas.
fn lookup<'a>(variables: &'a BTreeMap<String, String>, name: &str) -> Option<&'a str> {
    let found = match variables.get(name) {
        Some(value) => Some(value),
        None if cfg!(windows) => variables
            .iter()
            .find_map(|(k, v)| k.eq_ignore_ascii_case(name).then_some(v)),
        None => None,
    };
    found.map(String::as_str).filter(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::MemoryKeyStore;

    fn server(command: &str, args: &[&str], env: &[(&str, &str)]) -> McpServer {
        McpServer {
            command: command.to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
            env: env
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            mapping: Default::default(),
        }
    }

    /// Sin ninguna key en el almacén.
    const NONE: MemoryKeyStore = MemoryKeyStore::empty();

    fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn expands_the_three_forms_in_command_args_and_env() {
        let def = server(
            "${BIN}",
            &["--db=${env:FOO}", "--mode=${MODE:-fast}", "a${FOO}b${FOO}"],
            &[("T", "${FOO}")],
        );
        let out = expand(&def, &vars(&[("BIN", "tool"), ("FOO", "v")]), &NONE).unwrap();
        assert_eq!(out.server.command, "tool");
        assert_eq!(out.server.args, ["--db=v", "--mode=fast", "avbv"]);
        assert_eq!(out.server.env["T"], "v");
        assert!(out.warnings.is_empty());
    }

    #[test]
    fn an_unset_variable_is_empty_with_one_warning() {
        let def = server("x", &["${FOO}", "${FOO}", "${BAR:-d}"], &[("T", "${BAZ}")]);
        let out = expand(&def, &vars(&[("BAR", "")]), &NONE).unwrap();
        assert_eq!(out.server.args, ["", "", "d"]);
        assert_eq!(out.server.env["T"], "");
        assert_eq!(
            out.warnings,
            ["variable BAZ sin definir", "variable FOO sin definir"]
        );
    }

    #[test]
    fn interactive_or_unknown_forms_disable_the_server() {
        for form in ["${input:tok}", "${secret:x}", "${env:A:B}"] {
            let err = expand(&server("x", &[form], &[]), &vars(&[]), &NONE)
                .err()
                .unwrap();
            assert!(err.starts_with(INTERACTIVE_REASON), "{err}");
        }
    }

    #[test]
    fn unclosed_references_stay_literal() {
        let out = expand(
            &server("x", &["${FOO", "$FOO", "100%"], &[]),
            &vars(&[]),
            &NONE,
        )
        .unwrap();
        assert_eq!(out.server.args, ["${FOO", "$FOO", "100%"]);
    }

    #[test]
    fn a_key_reference_takes_the_value_from_the_store() {
        let keys = MemoryKeyStore::default().with("UNICORN_KEY_DOCS", "k-123");
        let def = server("x", &["key:no-es-env"], &[("T", "key:UNICORN_KEY_DOCS")]);
        let out = expand(&def, &vars(&[]), &keys).unwrap();
        assert_eq!(out.server.env["T"], "k-123");
        // solo el `env` entiende `key:`
        assert_eq!(out.server.args, ["key:no-es-env"]);
    }

    #[test]
    fn a_missing_key_disables_the_server() {
        let def = server("x", &[], &[("T", "key:UNICORN_KEY_MISSING")]);
        let err = expand(&def, &vars(&[]), &NONE).err().unwrap();
        assert_eq!(err, "falta la key UNICORN_KEY_MISSING");
    }
}
