//! `unicorn.toml`: topes de salida, ejecución de herramientas, strikes y memoria de archivos.
//!
//! Se lee de `<home de Unicorn>/unicorn.toml` (usuario) y `.unicorn/unicorn.toml` del
//! proyecto (el más cercano hacia arriba); el del proyecto gana campo a campo. Todo es
//! opcional: sin archivos valen los valores por defecto.
//!
//! ```toml
//! [output]
//! min_tokens = 600           # piso: hasta acá no recorta por porcentaje (solo reordena)
//! max_tokens = 5000          # techo de seguridad indicativo para toda salida
//! search_high_percent = 40   # techo porcentual de la etapa de alta relevancia
//! search_rest_percent = 20   # techo porcentual de la etapa de baja relevancia
//! list_percent = 40          # techo porcentual de listados filtrados
//! max_candidates = 10        # resultados con contenido
//! related_tokens = 120       # anexo de definiciones que usa el código mostrado (0 = sin anexo)
//! related_max = 3            # definiciones del anexo `-- related:` (0 = sin anexo)
//! often_used_max = 3         # archivos de `-- often used with:` (0 = sin sugerencias)
//!
//! [search]
//! max_files = 300         # archivos de la salida que se rankean
//! test_weight = 0.6       # factor de los tests (1 = sin castigo)
//! noise_weight = 0.5      # factor de generados, vendorizados y lockfiles
//! docs_weight = 0.75      # factor de la documentación cuando el patrón pide código
//! omit_unrelated_from = 2 # archivos sin relación con `--words` desde los que se omiten
//! exclude = ["*.min.js", ".git/", ".unicorn/"]   # no aparecen al explorar, salvo que se los nombre
//!
//! [semantic]              # solo en el archivo del usuario
//! candidates = 30         # candidatos léxicos por ventana que reordena Blink
//! timeout_secs = 15
//! idle_minutes = 2        # vida del daemon de embeddings (0 = sin daemon)
//!
//! [run]
//! max_lines = 15000       # líneas de la salida de la herramienta que se analizan
//! timeout_secs = 20
//!
//! [strikes]
//! empty = 2
//! weak = 3
//!
//! [memory]
//! relations_mb = 300    # tope de la memoria de archivos (entre 300 y 1024)
//! recent_secs = 120     # memoria corta: lo ya entregado a un agente baja al final (30 a 900)
//! ```
use std::time::Duration;

pub const FILE: &str = "unicorn.toml";

/// Políticas de tamaño y anexos de la salida (`[output]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Output {
    /// Piso mínimo de tokens: por debajo no se aplica recorte porcentual, y por encima el techo
    /// proporcional nunca cae por debajo de este valor.
    pub min_tokens: usize,
    /// Techo de seguridad indicativo en tokens para salidas grandes (búsqueda, listados,
    /// documentos y volcados sin filtro).
    pub max_tokens: usize,
    /// Porcentaje máximo del original asignado a la etapa de alta relevancia en búsquedas.
    pub search_high_percent: usize,
    /// Porcentaje máximo del original asignado a la etapa de baja relevancia en búsquedas.
    pub search_rest_percent: usize,
    /// Porcentaje máximo del original asignado a listados filtrados.
    pub list_percent: usize,
    /// Resultados con contenido como máximo.
    pub max_candidates: usize,
    /// Tokens del anexo `-- related:` (definiciones que usa el código mostrado); 0 lo apaga.
    pub related_tokens: usize,
    /// Definiciones del anexo `-- related:` como máximo; 0 lo apaga.
    pub related_max: usize,
    /// Archivos de `-- often used with:` como máximo; 0 apaga la sugerencia.
    pub often_used_max: usize,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            min_tokens: 600,
            max_tokens: 5000,
            search_high_percent: 40,
            search_rest_percent: 20,
            list_percent: 40,
            max_candidates: 10,
            related_tokens: 120,
            related_max: 3,
            often_used_max: 3,
        }
    }
}

/// Límites al ejecutar la herramienta real.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// Líneas de la salida de la herramienta que se analizan antes de ordenar; el resto se corta.
    /// 15.000 y no 5000: en una búsqueda enorme cuesta ~1 a 1,5 s más y compiten más archivos.
    pub max_lines: usize,
    pub timeout: Duration,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            max_lines: 15_000,
            timeout: Duration::from_secs(20),
        }
    }
}

/// Respuestas seguidas sin resultado que cortan la búsqueda (`STOP`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strikes {
    pub empty: u32,
    pub weak: u32,
}

impl Default for Strikes {
    fn default() -> Self {
        Self { empty: 2, weak: 3 }
    }
}

/// Memoria de archivos (`memory`): siempre activa; se eligen su tope y la ventana de la memoria
/// corta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    /// Tope de `memory/relations.db` en MB.
    pub relations_mb: u64,
    /// Segundos que se recuerda lo entregado a cada agente ([`crate::memory::recent`]).
    pub recent_secs: u64,
}

/// Rango permitido de `relations_mb`: menos no deja margen para repos grandes y más no hace
/// falta (el uso real es de pocos MB por proyecto).
pub const RELATIONS_MB: std::ops::RangeInclusive<u64> = 300..=1024;

impl Default for Memory {
    fn default() -> Self {
        Self {
            relations_mb: 300,
            recent_secs: 120,
        }
    }
}

/// Idioma de lo que lee la persona (`unicorn stats`): `es` o `en`; sin la clave, el del
/// sistema. Lo que lee la IA (skill, hook, salida de búsqueda) es siempre inglés.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ui {
    pub language: String,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            language: "en".to_owned(),
        }
    }
}

/// Ruido y alcance del ranking de la salida de una herramienta (`[search]`).
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    /// Archivos de la salida que se rankean: si hay más, los que más prometen por `--words` y
    /// `--weight`. El resto queda en el orden de la herramienta.
    pub max_files: usize,
    /// Factores (1 = sin castigo) de los tests, del ruido y de los docs cuando se pide código.
    pub test_weight: f32,
    pub noise_weight: f32,
    pub docs_weight: f32,
    /// Desde cuántos archivos sin relación con `--words` se omiten (con menos, van al final).
    pub omit_unrelated_from: usize,
    /// Lo que no aparece al explorar ([`crate::exclude`]); la lectura directa no se filtra.
    pub exclude: Vec<String>,
}

impl Default for Search {
    fn default() -> Self {
        Self {
            max_files: crate::run::analyze::MAX_FILES,
            test_weight: crate::score::TEST_PENALTY,
            noise_weight: crate::score::NOISE_PENALTY,
            docs_weight: crate::run::analyze::DOCS_WHEN_CODE,
            omit_unrelated_from: crate::run::analyze::OMIT_FROM,
            exclude: crate::exclude::DEFAULT.map(str::to_owned).to_vec(),
        }
    }
}

/// Globs de `[search] exclude` como mucho.
pub const MAX_EXCLUDE: usize = 50;

/// Motor semántico (`[semantic]`): solo en el archivo del usuario, porque el daemon es uno solo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Semantic {
    /// Candidatos léxicos por ventana que reordena Blink.
    pub candidates: usize,
    /// Tope de tiempo de la fase semántica.
    pub timeout: Duration,
    /// Minutos que el daemon sigue vivo sin uso; 0 = sin daemon.
    pub idle_minutes: u64,
}

impl Default for Semantic {
    fn default() -> Self {
        Self {
            candidates: crate::neural::DEFAULT_CANDIDATES,
            timeout: Duration::from_secs_f64(crate::neural::DEFAULT_TIMEOUT_S),
            idle_minutes: crate::neural::DEFAULT_IDLE_MINUTES,
        }
    }
}

impl Semantic {
    /// Cuánto vive el daemon sin uso; `None` = sin daemon.
    pub fn engine_idle(&self) -> Option<Duration> {
        (self.idle_minutes > 0).then(|| Duration::from_secs(self.idle_minutes * 60))
    }
}

/// Configuración resuelta de `unicorn.toml`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Config {
    pub output: Output,
    pub search: Search,
    pub semantic: Semantic,
    pub run: Run,
    pub strikes: Strikes,
    pub ui: Ui,
    pub memory: Memory,
}

mod catalog;
mod layer;
#[cfg(test)]
mod tests;

pub use catalog::{BOUNDS, Bound, Setting, bound, catalog};
