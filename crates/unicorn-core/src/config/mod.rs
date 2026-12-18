//! `unicorn.toml`: topes de salida, ejecución de herramientas, strikes, web y memoria.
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
//! [recall]
//! points = 16             # puntos completos, los más pertinentes de todos los temas
//! extracts = 8            # temas más, con un extracto breve (0 = ninguno)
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
//!
//! [sessions]            # memoria de sesiones; solo en el archivo del usuario
//! enabled = false
//! server = "~/.unicorn/llama/llama-server"
//! model = "~/.unicorn/models/gemma-4-E4B-it-Q5_K_M.gguf"
//! args = ["-ngl", "99", "-ub", "256"]   # los deja la calibración del Manager
//! budget_mb = 500       # tope de sessions.db (entre 300 y 3072)
//! max_blocks = 20       # por tanda
//! max_minutes = 30      # la tanda base
//! while_away = true     # con la PC inactiva y enchufada, sigue con más tandas
//!
//! [sessions_cloud]      # proveedores cloud de la memoria de sesiones; solo en el archivo del usuario
//! enabled = false       # además hace falta `[sessions] enabled`
//! providers = ["cloudflare", "groq"]    # los activos, en orden de uso
//! response_secs = 10    # lo que puede tardar en empezar a responder (3 a 60)
//! penalty_minutes = 60  # pausa tras un fallo ocasional o una demora (1 a 1440)
//! quota_hours = 24      # pausa sin cupo o con la clave rechazada (1 a 168)
//! cloudflare_account = "0123456789abcdef0123456789abcdef"   # no es un secreto
//! cloudflare_model = "gpt-oss"   # sin la clave, el recomendado
//!
//! [web]
//! language = "es-AR"
//! candidates = 10
//! timeout_secs = 5
//! page_bytes = 4194304
//! footer_tokens = 50     # pie: lo omitido y los enlaces relacionados
//! top = 3                # búsqueda sin API: resultados con extracto
//! suggestions = 5        # búsqueda sin API: resultados en una línea
//! log_limit = 50         # últimos registros por proveedor en tmp/sources.db (0 = apagado)
//! api_penalty_minutes = 20 # pausa de una API web tras un fallo ocasional (1 a 1440)
//! api_quota_hours = 24   # pausa sin cupo o con la clave rechazada (1 a 168)
//! answer_tokens = 1500   # techo indicativo de la respuesta de una API inteligente
//! answer_top = 1         # con respuesta de API: resultados con extracto
//! answer_suggestions = 4
//! answer_content_tokens = 300 # con respuesta de API: tokens de los extractos
//! ```
//!
//! El modelo y la URL de cada API van aparte, en `apis.toml` (ver `sources::apis`).
use std::path::PathBuf;
use std::time::Duration;

pub const FILE: &str = "unicorn.toml";

const DEFAULT_LANGUAGE: &str = "en";

/// Políticas de tamaño y anexos de la salida (`[output]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Output {
    /// Piso mínimo de tokens: por debajo no se aplica recorte porcentual, y por encima el techo
    /// proporcional nunca cae por debajo de este valor.
    pub min_tokens: usize,
    /// Techo de seguridad indicativo en tokens para salidas grandes (búsqueda, listados, web,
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

/// Memoria de sesiones (`sessions`): opcional, la activa y la calibra el Manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sessions {
    pub enabled: bool,
    /// `llama-server` y el modelo GGUF que usa.
    pub server: Option<PathBuf>,
    pub model: Option<PathBuf>,
    /// Flags de `llama-server` (los que dejó la calibración o los que eligió la persona).
    pub args: Vec<String>,
    /// Tope de `memory/sessions.db` en MB.
    pub budget_mb: u64,
    /// Bloques como mucho por tanda y minutos de la tanda base: lo que no entra queda para la
    /// próxima tanda o corrida.
    pub max_blocks: usize,
    pub max_minutes: u64,
    /// Si la PC está inactiva y enchufada, sigue con más tandas sin cerrar el modelo
    /// (`sessions::pace`).
    pub while_away: bool,
}

/// Rango permitido de `sessions.budget_mb`. El Manager lo lee de `sessions-status`.
pub const SESSIONS_MB: std::ops::RangeInclusive<u64> = 300..=3072;

impl Default for Sessions {
    fn default() -> Self {
        Self {
            enabled: false,
            server: None,
            model: None,
            args: vec![],
            budget_mb: 500,
            max_blocks: 20,
            max_minutes: 30,
            while_away: true,
        }
    }
}

/// Proveedores cloud de la memoria de sesiones (`sessions::cloud`): opcionales, antes que el
/// modelo local. Las claves van al almacén seguro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionsCloud {
    pub enabled: bool,
    /// Los activos, en orden de uso.
    pub providers: Vec<String>,
    /// Segundos que puede tardar un proveedor en empezar a responder.
    pub response_secs: u64,
    /// Minutos en pausa tras un fallo ocasional o una demora.
    pub penalty_minutes: usize,
    /// Horas en pausa sin cupo o con la clave rechazada.
    pub quota_hours: usize,
    /// Account ID de Cloudflare: 32 hexadecimales.
    pub cloudflare_account: Option<String>,
    /// `gpt-oss` elige la alternativa; sin la clave, el recomendado.
    pub cloudflare_model: Option<String>,
}

impl Default for SessionsCloud {
    fn default() -> Self {
        Self {
            enabled: false,
            providers: vec![],
            response_secs: 10,
            penalty_minutes: 60,
            quota_hours: 24,
            cloudflare_account: None,
            cloudflare_model: None,
        }
    }
}

/// Límites por fuente web.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebLimits {
    /// Minutos en pausa de una API tras un fallo ocasional.
    pub api_penalty_minutes: usize,
    /// Horas en pausa sin cupo o con la clave rechazada.
    pub api_quota_hours: usize,
    /// Candidatos máximos por fuente.
    pub candidates: usize,
    pub timeout: Duration,
    /// Tamaño máximo de una página descargada. 4 MB: las especificaciones de una sola página
    /// (RFC 9110, 1,2 MB) entran enteras y leerlas tarda lo mismo que cortadas a 1 MB.
    pub page_bytes: usize,
    /// Tokens del pie: lo omitido y los enlaces relacionados.
    pub footer_tokens: usize,
    /// Búsqueda sin respuesta de API: resultados con extracto y en una línea.
    pub top: usize,
    pub suggestions: usize,
    /// Techo indicativo en tokens de la respuesta de una API inteligente.
    pub answer_tokens: usize,
    /// Con respuesta de API: resultados con extracto, en una línea y tokens de los extractos.
    pub answer_top: usize,
    pub answer_suggestions: usize,
    pub answer_content_tokens: usize,
    /// Filas máximas del registro de búsquedas web en `tmp/sources.db` (0 = desactivado).
    pub log_limit: usize,
}

impl Default for WebLimits {
    fn default() -> Self {
        Self {
            api_penalty_minutes: 20,
            api_quota_hours: 24,
            candidates: 10,
            timeout: Duration::from_secs(5),
            page_bytes: 4 * 1024 * 1024,
            footer_tokens: 50,
            top: 3,
            suggestions: 5,
            answer_tokens: 1500,
            answer_top: 1,
            answer_suggestions: 4,
            answer_content_tokens: 300,
            log_limit: 50,
        }
    }
}

/// Sección `[web]` resuelta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebConfig {
    /// Idioma/región (`es-AR`); por defecto el del sistema operativo.
    pub language: String,
    pub limits: WebLimits,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            language: DEFAULT_LANGUAGE.to_owned(),
            limits: WebLimits::default(),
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
    /// Archivos de la salida que se rankean; el resto queda en el orden de la herramienta.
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

/// `unicorn recall`: puntos completos y temas secundarios de la respuesta (`[recall]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recall {
    pub points: usize,
    pub extracts: usize,
}

impl Default for Recall {
    fn default() -> Self {
        Self {
            points: crate::memory::sessions::recall::POINTS,
            extracts: crate::memory::sessions::recall::EXTRACTS,
        }
    }
}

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
    pub recall: Recall,
    pub semantic: Semantic,
    pub run: Run,
    pub strikes: Strikes,
    pub web: WebConfig,
    pub ui: Ui,
    pub memory: Memory,
    pub sessions: Sessions,
    pub sessions_cloud: SessionsCloud,
}

mod catalog;
mod layer;
#[cfg(test)]
mod tests;

pub use catalog::{BOUNDS, Bound, Setting, bound, catalog};
pub use layer::save_sessions_args;
