# 01 · Pausas según el tipo de fallo

**Resultado.** Una sola regla reconoce por qué falló una API y cuánto queda en pausa. La usan las API web desde este paso y la memoria desde el 02.

## Contexto

`SourceClient::api_attempt` (`crates/unicorn-core/src/sources/net.rs`) clasifica y guarda la pausa a la vez, siempre con los mismos minutos. `NetError::Status(u16)` y `NetError::RateLimited { wait }` no conservan el cuerpo. Sin ese cuerpo, un 429 por minuto y uno por cupo diario son iguales.

## Diseño

Módulo nuevo `sources/penalty.rs`, sin red ni base (funciones puras):

```rust
pub enum Failure {
    Busy { wait: Option<Duration> },      // límite por minuto o servidor saturado
    Transient,                            // demora, red, 5xx, respuesta vacía o ilegible
    Quota { reset: Option<Duration> },    // cupo agotado
    InvalidKey,                           // 401, 403
    TooLarge,                             // el pedido no entra: no es culpa del proveedor
}
pub struct Penalties { pub failure: Duration, pub quota: Duration }
```

**Clasificación general**

| Señal | Tipo |
|---|---|
| Timeout, red, 5xx salvo 503 | `Transient` |
| 429 o 503 | `Busy`, con `Retry-After` si vino |
| 402, 432 | `Quota` |
| 401, 403 | `InvalidKey` |
| 413 | `TooLarge` |
| Otro 4xx, respuesta vacía o ilegible | `Transient` |

**Excepciones por proveedor.** El cuerpo manda sobre el estado. Cada catálogo puede dar una función `fn(u16, &str) -> Option<Failure>` que se consulta primero:

- Cloudflare: código `3036` → `Quota`; `3040` → `Busy`.
- Z.AI: `1113`, `1308`, `1310` → `Quota`; `1302`, `1305` → `Busy`.
- Groq: 429 que nombra el límite por día (`TPD`, `RPD`) → `Quota`; por minuto (`TPM`, `RPM`) → `Busy`; 413 → `TooLarge`.
- Google: 429 cuya cuota violada es por día → `Quota`.
- OpenRouter: 429 del límite diario de modelos gratis → `Quota`.

Los textos de Groq, Google y OpenRouter se fijan con las respuestas documentadas y se comprueban con una real cuando haya claves. Un texto no reconocido cae en la regla general: se castiga de menos, nunca de más.

**Duración**

| Tipo | API web | Memoria (02) |
|---|---|---|
| `Transient` | `web.api_penalty_minutes` (20) | `sessions_cloud.penalty_minutes` (60) |
| `Busy` | igual que `Transient`, o `Retry-After` si es mayor (como hoy) | descanso sin castigo si es breve; si no, como `Transient` |
| `Quota` | `web.api_quota_hours` (24), o el vencimiento del servidor | `sessions_cloud.quota_hours` (24), o el del servidor |
| `InvalidKey` | igual que `Quota`, hasta cambiar la clave | igual |
| `TooLarge` | como `Transient` | sin castigo |

El vencimiento informado por el servidor se acepta hasta 7 días: uno absurdo no puede apagar al proveedor para siempre.

## Tareas

- [x] `NetError::Status` y `RateLimited` llevan el cuerpo del error, hasta 2 KB, sin mostrarlo en `Display` ni en `dev_log!`: puede repetir texto enviado.
- [x] Crear `penalty.rs` con la clasificación, las excepciones y las duraciones. `api_attempt` queda como coordinador: consulta la pausa, pide, clasifica y guarda.
- [x] `answers.rs` (cinco proveedores) y `web/` (motores con clave) usan la regla. Los motivos guardados son códigos cortos (`timeout`, `busy`, `quota`, `invalid_key`, `failed`); el Manager los traduce.
- [x] Configuración `web.api_quota_hours`: 24 por defecto, de 1 a 168, en `config/mod.rs`, `layer.rs` y `catalog.rs` (grupo `sources`), con su texto en `Advanced.svelte`.
- [x] `Store::resume_api(source)` borra una pausa. `unicorn apis --resume NOMBRE` lo expone; `installer/keys.go::installKeys` lo llama después de guardar una clave nueva. Sin binario instalado no hay pausa que levantar.
- [x] `ProviderRows.svelte`: motivo traducido y vencimiento. «Sin cupo hasta…», «Clave rechazada: revisala», «En pausa hasta…».
- [x] Documentar en `fuentes.md` (Prioridad y pausas) y `estado.md`.

## Aceptación

Pruebas con servidor local; ampliar `net_tests.rs::api_failure_penalty_uses_configured_minutes_or_longer_retry_after` y `absolute_retry_after_pauses_only_the_failed_api`.

- Un timeout con los valores por defecto pausa 20 min; un 402 pausa 24 h; un 429 con `Retry-After` de 2 h pausa 2 h.
- El mismo 429 con cuerpo Cloudflare `3036` es cupo y con `3040` es saturación.
- Un 401 pausa al proveedor; guardar otra clave lo habilita en la siguiente búsqueda. Cambiar la clave de uno no levanta la pausa de otro.
- Un fallo ocasional posterior no acorta una pausa por cupo vigente.
- El cuerpo de un error con el texto enviado no aparece en el mensaje, la base ni el registro de diagnóstico.
- La cadena web sigue pasando al siguiente proveedor y la búsqueda nativa no cambia.

## Resultado

Estado `done` (12 de diciembre de 2026).

`Transient` quedó separado en `Timeout` y `Failed`, porque la ventana los explica distinto. Los textos de cupo de Groq, Google y OpenRouter siguen su documentación; falta contrastarlos con respuestas reales.
