//! El tema de una salida: los patrones literales del comando y las palabras del último pedido
//! del usuario. Solo ordenan, nunca excluyen.
use std::sync::LazyLock;

use regex::Regex;

use crate::tokenize::{fold_tokens, is_stopword};

/// Palabras del pedido del usuario que se usan como tema.
const TOPIC_WORDS: usize = 8;

/// Patrones literales del comando: `-Pattern`, `-Filter`, `-Include`, `-like`, `-match`,
/// `-name` y el primer argumento de `rg`/`grep`/`findstr`. Solo ordenan: nunca excluyen.
pub(super) fn command_patterns(command: &str) -> Vec<String> {
    static FLAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?i)-(?:pattern|filter|include|like|match|i?name|i?path)\s+(?:'([^']*)'|"([^"]*)"|([^\s;|)}]+))"#,
        )
        .unwrap()
    });
    static TOOL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?i)(?:^|[;|&({]\s*)(?:rg|grep|egrep|findstr|git\s+grep)(?:\s+-[\w-]+)*\s+(?:'([^']*)'|"([^"]*)"|([^\s;|)}-][^\s;|)}]*))"#,
        )
        .unwrap()
    });
    let mut out: Vec<String> = vec![];
    for re in [&*FLAG, &*TOOL] {
        for c in re.captures_iter(command) {
            if let Some(m) = c.get(1).or(c.get(2)).or(c.get(3))
                && !out.iter().any(|p| p == m.as_str())
            {
                out.push(m.as_str().to_owned());
            }
        }
    }
    out
}

/// Palabras con contenido del pedido del usuario: sin palabras vacías ni números sueltos.
pub(super) fn topic_words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for t in fold_tokens(text) {
        if t.chars().count() >= 4
            && !is_stopword(&t)
            && !t.chars().all(|c| c.is_ascii_digit())
            && !out.contains(&t)
        {
            out.push(t);
        }
        if out.len() == TOPIC_WORDS {
            break;
        }
    }
    out
}
