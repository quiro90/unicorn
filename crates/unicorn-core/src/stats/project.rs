//! Lo acumulado de un proyecto: consultas, tiempos, búsquedas con sus intentos y, por tipo,
//! cuánto se entregó frente al crudo.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::fingerprint::similar;
use super::usage::{Kind, Usage};

/// Una consulta parecida dentro de este tiempo es otro intento de la misma búsqueda.
pub const SAME_SEARCH_SECS: u64 = 10 * 60;
/// Límite superior (ms) de cada rango del histograma de tiempos; el último rango es "más".
pub const BUCKETS_MS: [u64; 15] = [
    1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000, 30_000,
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Primera y última consulta (segundos desde 1970).
    pub since: u64,
    pub last: u64,
    pub queries: u64,
    pub ms_total: u64,
    pub ms_hist: [u64; 16],
    pub files: u64,
    pub parts: u64,
    pub searches: u64,
    pub tries_min: u32,
    pub tries_max: u32,
    pub tries_cur: u32,
    /// El mayor crudo (tokens) de los intentos de la búsqueda en curso.
    pub raw_cur: u64,
    /// Huella de la última consulta: sus palabras o, en una lectura, sus archivos.
    pub last_words: Vec<u32>,
    pub cache_hit: u64,
    pub cache_miss: u64,
    pub index_runs: u64,
    pub index_ms: u64,
    /// Llamadas, crudo y entregado por tipo: la única fuente de los tokens.
    pub kinds: BTreeMap<Kind, Usage>,
}

/// El menor de dos valores donde 0 es "sin dato" (primera consulta, mínimo de intentos).
fn min_set<T: Ord + Default>(a: T, b: T) -> T {
    let zero = T::default();
    match (a, b) {
        (a, b) if a == zero => b,
        (a, b) if b == zero => a,
        (a, b) => a.min(b),
    }
}

impl Project {
    /// Todos los tipos juntos, el hook incluido.
    pub fn usage(&self) -> Usage {
        self.kinds.values().sum()
    }

    /// Solo las consultas a Unicorn (sin el hook): lo que se entregó al responder.
    pub fn queries_usage(&self) -> Usage {
        self.kinds
            .iter()
            .filter(|(kind, _)| kind.is_query())
            .map(|(_, u)| u)
            .sum()
    }

    /// Intentos por búsqueda: mínimo y máximo, contando la búsqueda en curso.
    pub fn tries_range(&self) -> (u32, u32) {
        (
            min_set(self.tries_min, self.tries_cur),
            self.tries_max.max(self.tries_cur),
        )
    }

    /// p95 aproximado (ms): el límite del rango donde se llega al 95 % de las consultas.
    pub fn p95_ms(&self) -> Option<u64> {
        let total: u64 = self.ms_hist.iter().sum();
        if total == 0 {
            return None;
        }
        let goal = total.saturating_mul(95).div_ceil(100);
        let mut seen = 0;
        for (i, n) in self.ms_hist.iter().enumerate() {
            seen += n;
            if seen >= goal {
                return Some(BUCKETS_MS.get(i).copied().unwrap_or(u64::MAX));
            }
        }
        None
    }

    /// Una consulta con huella `key` a los `now` segundos sigue la búsqueda en curso.
    pub(super) fn continues_search(&self, key: &[u32], now: u64) -> bool {
        self.queries > 0
            && !key.is_empty()
            && now.saturating_sub(self.last) < SAME_SEARCH_SECS
            && similar(&self.last_words, key)
    }

    /// Cuenta un intento: sigue la búsqueda en curso (`same`) o abre otra. Devuelve el crudo que
    /// suma: de una búsqueda solo cuenta su intento mayor, así lo entregado en todos los intentos
    /// se compara con lo que habría dado una sola llamada.
    pub(super) fn track_search(&mut self, same: bool, raw: u64) -> u64 {
        if !same {
            self.close_search();
            self.searches += 1;
            self.tries_cur = 1;
            self.raw_cur = raw;
            return raw;
        }
        self.tries_cur += 1;
        let extra = raw.saturating_sub(self.raw_cur);
        self.raw_cur = self.raw_cur.max(raw);
        extra
    }

    /// Suma el tiempo de una consulta al total y a su rango del histograma.
    pub(super) fn record_ms(&mut self, ms: u64) {
        self.ms_total += ms;
        let bucket = BUCKETS_MS
            .iter()
            .position(|&b| ms <= b)
            .unwrap_or(BUCKETS_MS.len());
        self.ms_hist[bucket] += 1;
    }

    /// Cierra la búsqueda en curso: sus intentos pasan al mínimo y al máximo.
    fn close_search(&mut self) {
        (self.tries_min, self.tries_max) = self.tries_range();
        self.tries_cur = 0;
        self.raw_cur = 0;
    }

    /// Suma `other` (para el total de `--all`). Las búsquedas en curso de los dos se cierran.
    pub(super) fn add(&mut self, other: &Project) {
        self.since = min_set(self.since, other.since);
        self.last = self.last.max(other.last);
        self.queries += other.queries;
        self.ms_total += other.ms_total;
        for (a, b) in self.ms_hist.iter_mut().zip(other.ms_hist) {
            *a += b;
        }
        self.files += other.files;
        self.parts += other.parts;
        self.searches += other.searches;
        self.close_search();
        let (min, max) = other.tries_range();
        self.tries_min = min_set(self.tries_min, min);
        self.tries_max = self.tries_max.max(max);
        self.cache_hit += other.cache_hit;
        self.cache_miss += other.cache_miss;
        self.index_runs += other.index_runs;
        self.index_ms += other.index_ms;
        for (kind, usage) in &other.kinds {
            self.kinds.entry(*kind).or_default().add(usage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_a_search_keeps_its_tries() {
        let mut p = Project {
            tries_min: 2,
            tries_max: 4,
            ..Project::default()
        };
        // sin búsqueda en curso no cambia nada
        p.close_search();
        assert_eq!((p.tries_min, p.tries_max, p.tries_cur), (2, 4, 0));
        p.tries_cur = 1;
        p.close_search();
        assert_eq!((p.tries_min, p.tries_max, p.tries_cur), (1, 4, 0));
        p.tries_cur = 6;
        assert_eq!(p.tries_range(), (1, 6));
        assert_eq!((min_set(0, 3), min_set(3, 0), min_set(5, 3)), (3, 3, 3));
    }

    #[test]
    fn a_search_counts_only_the_largest_raw_of_its_tries() {
        let mut p = Project::default();
        assert_eq!(p.track_search(false, 500), 500);
        // un intento menor no suma crudo; uno mayor suma solo la diferencia
        assert_eq!(p.track_search(true, 300), 0);
        assert_eq!(p.track_search(true, 800), 300);
        assert_eq!((p.searches, p.tries_cur, p.raw_cur), (1, 3, 800));
        // otra búsqueda empieza de cero
        assert_eq!(p.track_search(false, 100), 100);
        assert_eq!((p.searches, p.tries_range()), (2, (1, 3)));
    }

    #[test]
    fn queries_leave_the_hook_out() {
        let mut p = Project::default();
        p.kinds.entry(Kind::Read).or_default().record(100, 10);
        p.kinds.entry(Kind::Hook).or_default().record(50, 5);
        assert_eq!((p.usage().raw, p.queries_usage().raw), (150, 100));
    }
}
