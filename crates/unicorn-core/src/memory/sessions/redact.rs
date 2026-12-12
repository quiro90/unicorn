//! Censura de secretos antes de mandar texto a cualquier modelo (local o remoto) y antes de
//! guardar una cita. Prefiere tapar de más: una frase con `[secret]` sigue sirviendo, una clave
//! filtrada no tiene arreglo.
use std::sync::LazyLock;

use regex::Regex;

const MASK: &str = "[secret]";

/// Bloques de clave privada, prefijos de claves conocidas y `Bearer …`.
static TOKENS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(?:-----END [A-Z ]*PRIVATE KEY-----|\z)",
        r"|\bsk-[A-Za-z0-9_-]{16,}",
        r"|\bgh[pousr]_[A-Za-z0-9]{20,}",
        r"|\bgithub_pat_[A-Za-z0-9_]{20,}",
        r"|\bglpat-[A-Za-z0-9_-]{16,}",
        r"|\bxox[abprs]-[A-Za-z0-9-]{10,}",
        r"|\bAKIA[0-9A-Z]{16}\b",
        r"|\bAIza[0-9A-Za-z_-]{35}",
        r"|\bhf_[A-Za-z0-9]{20,}",
        r"|\bgsk_[A-Za-z0-9]{20,}",
        r"|\bnvapi-[A-Za-z0-9_-]{20,}",
        // un JWT: encabezado, datos y firma en base64
        r"|\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]+",
        r"|(?i:\bbearer\s+)[A-Za-z0-9._~+/=-]{16,}",
    ))
    .unwrap()
});

/// La contraseña de `esquema://usuario:contraseña@host`.
static URL_PASSWORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\b[A-Za-z][A-Za-z0-9+.-]*://[^\s/:@]*:)[^\s/]+@").unwrap());

/// Asignaciones de algo que se llama clave, token, secreto o contraseña.
static ASSIGNMENTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)\b([A-Za-z0-9_.-]*(?:key|token|secret|password|passwd|pwd))(\s*[:=]\s*)["']?[^\s"',;]{6,}["']?"#,
    )
    .unwrap()
});

/// `text` con cada secreto reconocible reemplazado por `[secret]`.
pub fn redact(text: &str) -> String {
    let text = URL_PASSWORD.replace_all(text, format!("${{1}}{MASK}@"));
    let text = TOKENS.replace_all(&text, MASK);
    ASSIGNMENTS
        .replace_all(&text, format!("${{1}}${{2}}{MASK}"))
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_secrets_are_masked() {
        let cases = [
            ("usá sk-ant-api03-AbCdEfGhIjKlMnOp1234", "usá [secret]"),
            (
                "Authorization: Bearer abcdefghijklmnop12345",
                "Authorization: [secret]",
            ),
            ("token ghp_0123456789abcdefghijABCDEFGHIJ", "token [secret]"),
            ("OPENAI_API_KEY=abc123def456", "OPENAI_API_KEY=[secret]"),
            ("password: \"hunter22\"", "password: [secret]"),
            (
                "-----BEGIN RSA PRIVATE KEY-----\nMIIE\n-----END RSA PRIVATE KEY----- fin",
                "[secret] fin",
            ),
            (
                "groq gsk_0123456789abcdefghijABCDEF y nvapi-0123456789abcdefghij_-AB",
                "groq [secret] y [secret]",
            ),
            (
                "jwt eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjMifQ.c2lnbmF0dXJl.",
                "jwt [secret].",
            ),
            (
                "postgres://app:p@ss:w0rd@db.local:5432/x",
                "postgres://app:[secret]@db.local:5432/x",
            ),
        ];
        for (input, want) in cases {
            assert_eq!(redact(input), want, "{input}");
        }
    }

    #[test]
    fn plain_text_is_untouched() {
        let text = "Decidimos usar la key del almacén seguro; el token se pide en el Manager.";
        assert_eq!(redact(text), text);
        let url = "mirá http://localhost:8080/ruta y https://a.dev/x?u=a@b";
        assert_eq!(redact(url), url);
    }
}
