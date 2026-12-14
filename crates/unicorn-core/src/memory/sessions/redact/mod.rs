//! Censura de secretos y datos sensibles en memoria de sesiones, ejecutada una sola vez
//! antes de enviar texto a cualquier modelo (local o remoto) y antes de guardar citas en base.
//!
//! Es una protección *best-effort* basada en patrones estructurales, validadores matemáticos
//! (Luhn + IIN, CBU/CVU, IBAN), adyacencia inmediata y entropía estricta: busca evitar
//! filtraciones sin arruinar código, GUIDs, hashes de Git ni rutas de archivos.
mod assignments;
mod entropy;
mod financial;
mod natural;
mod structural;
#[cfg(test)]
mod tests;
mod value;

use std::ops::Range;

use regex::{Captures, Regex};

/// Qué se reconoció: decide el marcador y qué valores cuentan como secreto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Pem,
    Password,
    Key,
    /// Una clave llamada solo `key` (`key=…`, `user_key`): en código casi nunca es un secreto.
    GenericKey,
    Token,
    Secret,
    Card,
    Pin,
    Data,
}

impl Kind {
    fn marker(self) -> &'static str {
        match self {
            Kind::Pem => "<hidden pem>",
            Kind::Password => "<hidden password>",
            Kind::Key | Kind::GenericKey => "<hidden key>",
            Kind::Token => "<hidden token>",
            Kind::Secret => "<hidden secret>",
            Kind::Card | Kind::Pin => "<hidden card>",
            Kind::Data => "<hidden data>",
        }
    }
}

/// Reemplaza secretos y datos sensibles reconocibles en `text` por marcadores tipados `<hidden ...>`.
/// De lo más inequívoco a lo más general; ninguna pasada vuelve a tapar un marcador.
pub fn redact(text: &str) -> String {
    let text = structural::mask_pem(text);
    let text = structural::mask_url_passwords(&text);
    let text = structural::mask_known_tokens(&text);
    let text = financial::mask_cards(&text);
    let text = financial::mask_bank_accounts(&text);
    let text = assignments::mask_assignments(&text);
    let text = natural::mask_phrases(&text);
    entropy::mask_high_entropy(&text)
}

/// Tapa el tramo que `judge` señala en cada coincidencia de `re`. Si no señala nada, sigue buscando
/// desde el final del grupo 1 (el nombre) y no desde el final de la coincidencia: en
/// `usá esto: API_KEY=…`, `esto:` también parece una asignación y se llevaría la verdadera.
fn mask_matches(
    text: &str,
    re: &Regex,
    judge: impl Fn(&Captures) -> Option<(Range<usize>, Kind)>,
) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut from) = (0, 0);
    while let Some(caps) = re.captures_at(text, from) {
        from = match judge(&caps) {
            Some((span, kind)) => {
                out.push_str(&text[copied..span.start]);
                out.push_str(kind.marker());
                copied = span.end;
                span.end
            }
            None => caps.get(1).map_or(text.len(), |name| name.end()),
        };
    }
    out.push_str(&text[copied..]);
    out
}
