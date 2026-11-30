//! Tokens a partir de caracteres. Calibrado el 2026-11-29 con los tokens que mide el proveedor
//! (Claude Haiku) sobre salidas reales de Unicorn: ~2.27 caracteres por token, igual en código
//! que en Markdown. Con 2.4 el desvío queda en ~5 %; la fracción evita flotantes.
const CHARS: usize = 12;
const TOKENS: usize = 5;

/// Tokens estimados de un texto: `ceil(chars / 2.4)`.
pub fn estimate_tokens(s: &str) -> usize {
    (s.chars().count() * TOKENS).div_ceil(CHARS)
}

/// Tokens estimados de `chars` caracteres (redondeo hacia arriba).
pub fn tokens_for(chars: usize) -> usize {
    chars.saturating_mul(TOKENS).div_ceil(CHARS)
}

/// Caracteres que caben en `tokens`.
pub fn chars_for(tokens: usize) -> usize {
    tokens.saturating_mul(CHARS) / TOKENS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimate_and_budget_agree() {
        assert_eq!(chars_for(2500), 6000);
        assert_eq!(estimate_tokens(&"x".repeat(6000)), 2500);
        assert_eq!(estimate_tokens("x"), 1);
        assert_eq!(estimate_tokens(""), 0);
    }
}
