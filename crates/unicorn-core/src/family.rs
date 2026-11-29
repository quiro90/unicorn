//! Familias de símbolos: nombres que comparten raíz tras quitar el verbo inicial
//! y el sufijo de tipo (`StartLocationShareService` y `StopLocationShareService`
//! tienen la raíz `LocationShare`).
use crate::tokenize::split_identifier;

/// Verbos de acción que se quitan del inicio del nombre. Lista cerrada: un verbo
/// desconocido haría familias con raíces arbitrarias.
const VERBS: &[&str] = &[
    "start",
    "stop",
    "get",
    "set",
    "update",
    "create",
    "delete",
    "register",
    "unregister",
    "add",
    "remove",
    "open",
    "close",
    "list",
    "send",
    "load",
    "save",
    "init",
    "begin",
    "end",
];

/// Sufijos de tipo que se quitan del final del nombre (cierran el patrón de servicios/DTOs).
const TYPE_SUFFIXES: &[&str] = &[
    "service",
    "handler",
    "controller",
    "helper",
    "request",
    "response",
];

/// Una raíz más corta (`Id`, `Db`) es demasiado genérica para agrupar símbolos.
const MIN_ROOT_CHARS: usize = 4;

/// Nombre descompuesto en verbo y raíz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameParts {
    /// Verbo inicial en `Capitalizado` (`Start`), si el nombre empieza por uno.
    pub verb: Option<String>,
    /// Palabras de la raíz en minúsculas.
    pub root_words: Vec<String>,
    /// Las palabras de la raíz unidas sin separador (clave de familia).
    pub root_key: String,
    /// Raíz en `PascalCase` para mostrar (`LocationShare`).
    pub root_display: String,
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Descompone un nombre; `None` si la raíz queda vacía o demasiado corta.
pub fn split_name(name: &str) -> Option<NameParts> {
    let mut words = split_identifier(name);
    let verb = words
        .first()
        .is_some_and(|w| VERBS.contains(&w.as_str()))
        .then(|| words.remove(0));
    if words
        .last()
        .is_some_and(|w| TYPE_SUFFIXES.contains(&w.as_str()))
    {
        words.pop();
    }
    let root_key = words.concat();
    (root_key.chars().count() >= MIN_ROOT_CHARS).then(|| NameParts {
        verb: verb.as_deref().map(capitalize),
        root_display: words.iter().map(|w| capitalize(w)).collect(),
        root_words: words,
        root_key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(name: &str) -> (Option<String>, String) {
        let p = split_name(name).unwrap_or_else(|| panic!("{name}"));
        (p.verb, p.root_display)
    }

    #[test]
    fn strips_verb_and_type_suffix() {
        assert_eq!(
            parts("StartLocationShareService"),
            (Some("Start".into()), "LocationShare".into())
        );
        assert_eq!(
            parts("UnregisterDeviceService"),
            (Some("Unregister".into()), "Device".into())
        );
        assert_eq!(
            parts("_registerDevice"),
            (Some("Register".into()), "Device".into())
        );
        assert_eq!(
            parts("get_location_share"),
            (Some("Get".into()), "LocationShare".into())
        );
    }

    #[test]
    fn verb_less_names_keep_their_whole_root() {
        assert_eq!(
            parts("LocationShareService"),
            (None, "LocationShare".into())
        );
        assert_eq!(parts("LocationShare"), (None, "LocationShare".into()));
    }

    #[test]
    fn siblings_share_the_root_key() {
        let key = |n: &str| split_name(n).unwrap().root_key;
        assert_eq!(
            key("StartLocationShareService"),
            key("StopLocationShareService")
        );
        assert_ne!(
            key("StartLocationShareService"),
            key("RegisterDeviceService")
        );
    }

    #[test]
    fn bare_verbs_and_short_roots_have_no_family() {
        for name in ["Start", "Get", "GetService", "GetId", "SetDb", "x"] {
            assert!(split_name(name).is_none(), "{name}");
        }
    }
}
