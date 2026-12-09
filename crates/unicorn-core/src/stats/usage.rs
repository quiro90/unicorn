//! Cuánto entregó Unicorn frente a lo que habría dado la herramienta sola (el crudo), por tipo
//! de llamada. Es la única cuenta de ahorro: las vistas solo la muestran.
use serde::{Deserialize, Serialize};

use crate::tokens::tokens_for;

/// Tope del crudo de una llamada (tokens): más o menos lo máximo que da de una vez una
/// herramienta nativa de lectura. Sin él, un `rg` sobre todo el repo daría ahorros que nunca
/// habrían llegado a la IA.
const RAW_CAP_TOKENS: u64 = 25_000;

/// Qué clase de llamada fue. El orden de las variantes es el de las vistas (y el del mapa).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// `rg`, `grep`, `Select-String`.
    Search,
    /// `find`, `ls`, `tree`, `rg -l`, `-c`.
    List,
    /// `cat`, `head`, `tail`, `sed -n`, `Get-Content`.
    Read,
    /// Una lectura de algo que las herramientas del sistema no leen: Office, ODF o un comprimido.
    Document,
    /// `web`, `curl`, `Invoke-WebRequest`.
    Web,
    /// Lo que no dio una salida medible (errores, descargas): crudo = entregado.
    Other,
    /// La salida de un comando que la IA corrió por su cuenta y el hook achicó.
    Hook,
}

impl Kind {
    /// Es una consulta a Unicorn (no la salida de un comando ya corrido).
    pub fn is_query(self) -> bool {
        self != Kind::Hook
    }
}

/// Lo acumulado de un tipo: llamadas, crudo y entregado (tokens).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub calls: u64,
    pub raw: u64,
    pub out: u64,
}

impl Usage {
    /// Suma una llamada.
    pub fn record(&mut self, raw: u64, out: u64) {
        self.calls += 1;
        self.raw += raw;
        self.out += out;
    }

    pub fn add(&mut self, other: &Usage) {
        self.calls += other.calls;
        self.raw += other.raw;
        self.out += other.out;
    }

    /// Tokens que la IA no tuvo que recibir; 0 si Unicorn entregó más que el crudo.
    pub fn saved(&self) -> u64 {
        self.raw.saturating_sub(self.out)
    }

    /// Lo ahorrado como porcentaje (redondeado) del crudo.
    pub fn saved_pct(&self) -> u64 {
        (self.saved() * 100 + self.raw / 2)
            .checked_div(self.raw)
            .unwrap_or(0)
    }
}

impl<'a> std::iter::Sum<&'a Usage> for Usage {
    fn sum<I: Iterator<Item = &'a Usage>>(iter: I) -> Usage {
        let mut total = Usage::default();
        for u in iter {
            total.add(u);
        }
        total
    }
}

/// Tokens del crudo de una llamada, con el tope.
pub fn raw_tokens(chars: usize) -> u64 {
    (tokens_for(chars) as u64).min(RAW_CAP_TOKENS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_is_raw_minus_delivered_and_never_negative() {
        let mut u = Usage::default();
        u.record(1000, 100);
        u.record(0, 100);
        assert_eq!((u.calls, u.saved(), u.saved_pct()), (2, 800, 80));
        let over = Usage {
            calls: 1,
            raw: 10,
            out: 50,
        };
        assert_eq!((over.saved(), over.saved_pct()), (0, 0));
        assert_eq!(Usage::default().saved_pct(), 0);
        assert_eq!([u, over].iter().sum::<Usage>().raw, 1010);
    }

    #[test]
    fn the_raw_side_of_one_call_is_capped() {
        assert_eq!(raw_tokens(0), 0);
        assert!(raw_tokens(400) < RAW_CAP_TOKENS);
        assert_eq!(raw_tokens(100_000_000), RAW_CAP_TOKENS);
    }

    #[test]
    fn kinds_are_lowercase_keys_and_only_the_hook_is_not_a_query() {
        let map = std::collections::BTreeMap::from([(Kind::Web, Usage::default())]);
        let text = serde_json::to_string(&map).unwrap();
        assert!(text.starts_with("{\"web\":"), "{text}");
        let back: std::collections::BTreeMap<Kind, Usage> = serde_json::from_str(&text).unwrap();
        assert_eq!(back, map);
        assert!(Kind::Read.is_query() && !Kind::Hook.is_query());
    }
}
