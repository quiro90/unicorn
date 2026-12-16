//! Los proveedores: dirección, modelo liviano recomendado, límites de su plan gratis y cómo
//! dicen sus errores. Sumar otro compatible con OpenAI es agregar una entrada acá y su ficha en
//! el Manager (`installer/backend/sessions_cloud_providers.go`); `tests/contracts/sessions.json`
//! comprueba que los dos digan lo mismo.
use std::time::Duration;

use serde_json::{Value, json};

use crate::config::SessionsCloud;
use crate::sources::{Auth, Classifier, Failure, google_failure};

/// Valor de `cloudflare_model` que elige la alternativa.
pub const GPT_OSS: &str = "gpt-oss";

/// Un modelo y lo que hay que agregarle al pedido para que no gaste la respuesta razonando.
pub struct Model {
    pub id: &'static str,
    pub extra: fn() -> Value,
}

pub struct Provider {
    /// Nombre en `[sessions_cloud] providers`.
    pub name: &'static str,
    /// URL base, sin `/chat/completions`; `{account}` es la cuenta de Cloudflare.
    pub base: &'static str,
    pub(crate) auth: Auth,
    pub recommended: Model,
    pub alternative: Option<Model>,
    /// Descanso entre pedidos que pide el cupo por minuto.
    pub min_interval: Duration,
    /// Tokens de un pedido (entrada más salida) como mucho, si el cupo por minuto lo limita.
    pub max_request_tokens: Option<usize>,
    pub(crate) classifier: Option<Classifier>,
}

impl Provider {
    pub fn needs_account(&self) -> bool {
        self.base.contains("{account}")
    }

    /// El modelo elegido. Solo Cloudflare ofrece dos.
    pub fn model(&self, cfg: &SessionsCloud) -> &Model {
        match &self.alternative {
            Some(other) if cfg.cloudflare_model.as_deref() == Some(GPT_OSS) => other,
            _ => &self.recommended,
        }
    }
}

const fn bearer(key_id: &'static str) -> Auth {
    Auth {
        header: "Authorization",
        prefix: "Bearer ",
        key_id,
    }
}

fn no_template_thinking() -> Value {
    json!({"chat_template_kwargs": {"enable_thinking": false}})
}

/// En el orden inicial.
pub static PROVIDERS: [Provider; 6] = [
    Provider {
        name: "cloudflare",
        base: "https://api.cloudflare.com/client/v4/accounts/{account}/ai/v1",
        auth: bearer("UNICORN_KEY_SESSIONS_CLOUDFLARE"),
        recommended: Model {
            id: "@cf/google/gemma-4-26b-a4b-it",
            extra: no_template_thinking,
        },
        alternative: Some(Model {
            id: "@cf/openai/gpt-oss-20b",
            extra: || json!({"reasoning_effort": "low"}),
        }),
        min_interval: Duration::ZERO,
        max_request_tokens: None,
        classifier: Some(cloudflare),
    },
    Provider {
        name: "groq",
        base: "https://api.groq.com/openai/v1",
        auth: bearer("UNICORN_KEY_SESSIONS_GROQ"),
        recommended: Model {
            id: "openai/gpt-oss-20b",
            extra: || json!({"reasoning_effort": "low", "include_reasoning": false}),
        },
        alternative: None,
        // 8.000 tokens por minuto: un bloque típico ocupa casi todo
        min_interval: Duration::from_secs(60),
        max_request_tokens: Some(8_000),
        classifier: Some(groq),
    },
    Provider {
        name: "zai",
        base: "https://api.z.ai/api/paas/v4",
        auth: bearer("UNICORN_KEY_SESSIONS_ZAI"),
        recommended: Model {
            id: "glm-4.7-flash",
            extra: || json!({"thinking": {"type": "disabled"}}),
        },
        alternative: None,
        min_interval: Duration::ZERO,
        max_request_tokens: None,
        classifier: Some(zai),
    },
    Provider {
        name: "google",
        base: "https://generativelanguage.googleapis.com/v1beta/openai",
        auth: bearer("UNICORN_KEY_SESSIONS_GOOGLE"),
        recommended: Model {
            id: "gemma-4-26b-a4b-it",
            // en Gemma 4 el nivel mínimo es «apagado»
            extra: || json!({"reasoning_effort": "minimal"}),
        },
        alternative: None,
        // 16.000 tokens por minuto
        min_interval: Duration::from_secs(30),
        max_request_tokens: Some(16_000),
        classifier: Some(google_failure),
    },
    Provider {
        name: "openrouter",
        base: "https://openrouter.ai/api/v1",
        auth: bearer("UNICORN_KEY_SESSIONS_OPENROUTER"),
        recommended: Model {
            // solo la variante gratuita: sin `:free` cobraría
            id: "google/gemma-4-26b-a4b-it:free",
            extra: || json!({"reasoning": {"enabled": false}}),
        },
        alternative: None,
        min_interval: Duration::from_secs(3),
        max_request_tokens: None,
        classifier: Some(openrouter),
    },
    Provider {
        name: "nvidia",
        base: "https://integrate.api.nvidia.com/v1",
        auth: bearer("UNICORN_KEY_SESSIONS_NVIDIA"),
        recommended: Model {
            id: "nvidia/nemotron-3.5-lightning-30b-a3b",
            extra: no_template_thinking,
        },
        alternative: None,
        min_interval: Duration::from_secs(2),
        max_request_tokens: None,
        classifier: None,
    },
];

const QUOTA: Failure = Failure::Quota { reset: None };
const BUSY: Failure = Failure::Busy { wait: None };

/// `code` como número propio en un cuerpo JSON (`"code":3036` o `"code": "3036"`), no dentro de
/// otro número.
fn has_code(body: &str, code: &str) -> bool {
    body.match_indices(code).any(|(i, _)| {
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        !digit(body[..i].chars().next_back()) && !digit(body[i + code.len()..].chars().next())
    })
}

/// 3036: se acabaron las neuronas del día; 3040: sin capacidad en ese momento.
fn cloudflare(status: u16, body: &str) -> Option<Failure> {
    match status {
        429 if has_code(body, "3036") => Some(QUOTA),
        429 if has_code(body, "3040") => Some(BUSY),
        _ => None,
    }
}

/// El mensaje del 429 nombra el límite: por día (TPD, RPD) o por minuto (TPM, RPM).
fn groq(status: u16, body: &str) -> Option<Failure> {
    let daily = ["(TPD)", "(RPD)", "tokens per day", "requests per day"];
    let exhausted = status == 429 && daily.iter().any(|d| body.contains(d));
    exhausted.then_some(QUOTA)
}

/// Códigos propios: saldo o cupo agotado, y demasiados pedidos a la vez o por minuto.
fn zai(_: u16, body: &str) -> Option<Failure> {
    let has = |codes: &[&str]| codes.iter().any(|c| has_code(body, c));
    if has(&["1113", "1308", "1310"]) {
        Some(QUOTA)
    } else if has(&["1302", "1305"]) {
        Some(BUSY)
    } else {
        None
    }
}

/// El 429 del cupo diario de los modelos gratis dice `free-models-per-day`.
fn openrouter(status: u16, body: &str) -> Option<Failure> {
    let exhausted = status == 429 && body.contains("per-day");
    exhausted.then_some(QUOTA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_provider_tells_its_daily_quota_from_a_busy_minute() {
        for (name, body, quota) in [
            ("cloudflare", r#"{"errors":[{"code":3036}]}"#, true),
            ("cloudflare", r#"{"errors":[{"code":3040}]}"#, false),
            ("groq", "Limit on tokens per day (TPD): 200000", true),
            ("groq", "Limit on tokens per minute (TPM): 8000", false),
            ("zai", r#"{"error":{"code":"1308"}}"#, true),
            ("zai", r#"{"error":{"code":"1302"}}"#, false),
            ("openrouter", "Rate limit: free-models-per-day", true),
            ("openrouter", "Rate limit: free-models-per-min", false),
        ] {
            let p = PROVIDERS.iter().find(|p| p.name == name).unwrap();
            let found = p.classifier.unwrap()(429, body);
            assert_eq!(found == Some(QUOTA), quota, "{name}: {body}");
        }
        assert!(!has_code(r#"{"id":130360}"#, "3036"));
    }

    /// El mismo archivo lo comprueba el Manager (`installer/backend/contract_test.go`).
    #[test]
    fn names_and_keys_match_the_manager() {
        let contract: Value = serde_json::from_str(include_str!(
            "../../../../../../tests/contracts/sessions.json"
        ))
        .unwrap();
        let ours: Vec<Value> = PROVIDERS
            .iter()
            .map(|p| json!({"name": p.name, "key_id": p.auth.key_id}))
            .collect();
        assert_eq!(contract["cloud_providers"], Value::Array(ours));
        assert_eq!(contract["cloudflare_alternative"], GPT_OSS);
    }

    #[test]
    fn only_free_models_and_separate_keys() {
        for p in &PROVIDERS {
            assert!(p.auth.key_id.starts_with("UNICORN_KEY_SESSIONS_"));
            assert!(p.base.starts_with("https://"));
        }
        let openrouter = PROVIDERS.iter().find(|p| p.name == "openrouter").unwrap();
        assert!(openrouter.recommended.id.ends_with(":free"));
    }
}
