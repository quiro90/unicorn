/// Estimación de tokens: `ceil(chars / 4)`.
pub fn estimate_tokens(s: &str) -> usize {
    s.chars().count().div_ceil(4)
}
