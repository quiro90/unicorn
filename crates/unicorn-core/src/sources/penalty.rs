//! Por qué falló una API y cuánto queda en pausa: una sola regla para las API web y para las de
//! la memoria de sesiones. Funciones puras: ni red ni base.
//!
//! El cuerpo del error manda sobre el estado HTTP, porque es donde cada proveedor dice si un 429
//! es el límite del minuto o el cupo del día. Un texto que no se reconoce cae en la regla
//! general: se castiga de menos, nunca de más.
use std::time::Duration;

use super::NetError;
use crate::config::WebLimits;

/// Un vencimiento informado por el servidor vale hasta acá: uno absurdo no apaga la API.
const MAX_RESET: Duration = Duration::from_secs(7 * 24 * 3600);

/// Por qué no sirvió un pedido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Tardó demasiado.
    Timeout,
    /// Red, 5xx o una respuesta vacía, cortada o ilegible.
    Failed,
    /// Límite por minuto o servidor saturado; `wait` es lo que pidió el servidor.
    Busy { wait: Option<Duration> },
    /// Cupo agotado; `reset` es cuándo se renueva, si lo dijo.
    Quota { reset: Option<Duration> },
    /// La clave no sirve: reintentar no la arregla.
    InvalidKey,
    /// El pedido no entra en el límite del proveedor: no es culpa suya.
    TooLarge,
}

/// Lectura propia de un proveedor: estado HTTP y cuerpo del error. `None` deja la regla general.
pub type Classifier = fn(u16, &str) -> Option<Failure>;

impl Failure {
    /// El código que se guarda con la pausa; el Manager lo traduce.
    pub fn code(self) -> &'static str {
        match self {
            Self::Timeout => "timeout",
            Self::Failed => "failed",
            Self::Busy { .. } => "busy",
            Self::Quota { .. } => "quota",
            Self::InvalidKey => "invalid_key",
            Self::TooLarge => "too_large",
        }
    }

    /// El fallo detrás de `error`. Lo que no es de red es una respuesta que no se pudo usar.
    pub fn of(error: &anyhow::Error, special: Option<Classifier>) -> Self {
        let Some(net) = error.downcast_ref::<NetError>() else {
            return Self::Failed;
        };
        let (status, wait, detail) = match net {
            NetError::Timeout => return Self::Timeout,
            NetError::Status { code, detail } => (*code, None, detail),
            NetError::RateLimited { code, wait, detail } => (*code, *wait, detail),
            _ => return Self::Failed,
        };
        let found = special
            .and_then(|f| f(status, detail.text()))
            .unwrap_or_else(|| Self::by_status(status));
        // quien lee el cuerpo no ve las cabeceras: el plazo del servidor se suma acá
        match found {
            Self::Busy { wait: None } => Self::Busy { wait },
            Self::Quota { reset: None } => Self::Quota { reset: wait },
            other => other,
        }
    }

    fn by_status(status: u16) -> Self {
        match status {
            429 | 503 => Self::Busy { wait: None },
            402 | 432 => Self::Quota { reset: None },
            401 | 403 => Self::InvalidKey,
            413 => Self::TooLarge,
            _ => Self::Failed,
        }
    }
}

/// Cuánto dura la pausa según el fallo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Penalties {
    /// Fallo ocasional o demora.
    pub failure: Duration,
    /// Sin cupo o con la clave rechazada.
    pub quota: Duration,
}

impl Penalties {
    pub fn new(minutes: usize, hours: usize) -> Self {
        Self {
            failure: Duration::from_secs(minutes as u64 * 60),
            quota: Duration::from_secs(hours as u64 * 3600),
        }
    }

    pub fn duration(&self, failure: Failure) -> Duration {
        match failure {
            Failure::Timeout | Failure::Failed | Failure::TooLarge => self.failure,
            Failure::Busy { wait } => self.failure.max(wait.unwrap_or_default().min(MAX_RESET)),
            // con el plazo del servidor no hace falta adivinar, aunque sea más corto
            Failure::Quota { reset } => reset.unwrap_or(self.quota).min(MAX_RESET),
            Failure::InvalidKey => self.quota,
        }
    }
}

/// Las pausas de las API web.
impl From<&WebLimits> for Penalties {
    fn from(limits: &WebLimits) -> Self {
        Self::new(limits.api_penalty_minutes, limits.api_quota_hours)
    }
}

/// Gemini API (`RESOURCE_EXHAUSTED`): la cuota violada lleva `PerDay` o `PerMinute` en su id. Una
/// clave inválida llega como 400.
pub fn google(status: u16, body: &str) -> Option<Failure> {
    match status {
        429 if body.contains("PerDay") => Some(Failure::Quota { reset: None }),
        400 if body.contains("API_KEY_INVALID") || body.contains("API key not valid") => {
            Some(Failure::InvalidKey)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::net::Detail;

    const HOUR: Duration = Duration::from_secs(3600);

    fn status(code: u16, body: &str) -> anyhow::Error {
        NetError::Status {
            code,
            detail: Detail::new(body),
        }
        .into()
    }

    fn limited(wait: Option<Duration>, body: &str) -> anyhow::Error {
        NetError::RateLimited {
            code: 429,
            wait,
            detail: Detail::new(body),
        }
        .into()
    }

    #[test]
    fn each_failure_has_its_own_pause() {
        let p = Penalties::new(20, 24);
        let pause = |e: &anyhow::Error| p.duration(Failure::of(e, None));
        assert_eq!(pause(&NetError::Timeout.into()), HOUR / 3);
        assert_eq!(pause(&anyhow::anyhow!("empty answer")), HOUR / 3);
        assert_eq!(pause(&status(500, "")), HOUR / 3);
        assert_eq!(pause(&status(402, "")), 24 * HOUR);
        assert_eq!(pause(&status(401, "")), 24 * HOUR);
        assert_eq!(pause(&limited(None, "")), HOUR / 3);
        assert_eq!(pause(&limited(Some(2 * HOUR), "")), 2 * HOUR);
        // un plazo absurdo no apaga la API para siempre
        assert_eq!(pause(&limited(Some(9999 * HOUR), "")), 7 * 24 * HOUR);
    }

    #[test]
    fn the_body_wins_over_the_status_and_keeps_the_server_deadline() {
        let daily = limited(
            Some(HOUR),
            r#"{"quotaId":"GenerateRequestsPerDayPerProject"}"#,
        );
        let found = Failure::of(&daily, Some(google));
        assert_eq!(found, Failure::Quota { reset: Some(HOUR) });
        assert_eq!(Penalties::new(20, 24).duration(found), HOUR);
        let minute = limited(None, r#"{"quotaId":"GenerateRequestsPerMinute"}"#);
        assert_eq!(
            Failure::of(&minute, Some(google)),
            Failure::Busy { wait: None }
        );
        let key = status(400, "API key not valid");
        assert_eq!(Failure::of(&key, Some(google)), Failure::InvalidKey);
        assert_eq!(Failure::of(&key, None), Failure::Failed);
    }
}
