# 02 · Cadena de proveedores cloud

**Resultado.** Dado un texto ya preparado, el núcleo devuelve la respuesta del primer proveedor cloud que pueda atenderlo, o dice que ninguno pudo. Todavía no lo usa la corrida.

**Requiere del 01:** `Failure`, `Penalties`, la función de excepciones por proveedor y `Store::resume_api`.

## Configuración

Sección nueva, solo en el archivo del usuario (un repo clonado no puede activar envíos externos; mismo rechazo que `[sessions]` en `layer.rs`):

```toml
[sessions_cloud]
enabled = true
providers = ["cloudflare", "groq"]   # los activos, en orden de uso
response_secs = 10                   # 3 a 60: hasta que empieza a responder
penalty_minutes = 60                 # 1 a 1440: fallo ocasional o demora
quota_hours = 24                     # 1 a 168: sin cupo o clave rechazada
cloudflare_account = "…"             # 32 hexadecimales; no es un secreto
cloudflare_model = "gpt-oss"         # ausente = el recomendado
```

- `enabled = false` por defecto. `providers` expresa a la vez activación y prioridad: una sola lista, sin estados contradictorios.
- Un nombre desconocido o repetido, o una cuenta mal formada, es un error de configuración con el nombre de la clave.
- Los tres números van en `BOUNDS` (pestaña `memory`, grupo `cloud`), así aparecen en Avanzado.
- Las claves van al almacén seguro como `UNICORN_KEY_SESSIONS_<PROVEEDOR>`, distintas de las web (`UNICORN_KEY_GEMINI`, `UNICORN_KEY_GROQ`). Sin clave, o Cloudflare sin cuenta, el proveedor no participa.

## Diseño

Módulo nuevo `memory/sessions/cloud/`:

**`catalog.rs`**, tabla estática como `answers.rs::PROVIDERS`:

| Campo | Para qué |
|---|---|
| `name`, `auth`, `base` | Identidad, clave y URL. `{account}` se reemplaza en Cloudflare |
| `models` | Recomendado y, solo en Cloudflare, la alternativa GPT-OSS |
| `extra` | Campos propios del cuerpo, sobre todo para apagar o bajar el razonamiento |
| `min_interval` | Descanso entre pedidos |
| `max_request_tokens` | Tope de entrada más salida, si el cupo por minuto lo impone |
| `classify` | Excepciones de fallo del paso 01 |

| Proveedor | Base (`/chat/completions` al final) | Razonamiento | Intervalo | Tope |
|---|---|---|---|---|
| `cloudflare` | `https://api.cloudflare.com/client/v4/accounts/{account}/ai/v1` | Gemma: apagado; GPT-OSS: `reasoning_effort: low` | 0 | — |
| `groq` | `https://api.groq.com/openai/v1` | `reasoning_effort: low`, `include_reasoning: false` | 60 s | 8.000 |
| `zai` | `https://api.z.ai/api/paas/v4` | `thinking: {type: disabled}` | 0 | — |
| `google` | `https://generativelanguage.googleapis.com/v1beta/openai` | nivel mínimo | 30 s | 16.000 |
| `openrouter` | `https://openrouter.ai/api/v1` | `reasoning: {enabled: false}` | 3 s | — |
| `nvidia` | `https://integrate.api.nvidia.com/v1` | apagado | 2 s | — |

Los campos de razonamiento de Cloudflare con Gemma, Google con Gemma y NVIDIA son **supuestos** hasta confirmarlos en su documentación al implementar. Un campo no soportado se omite: no se envían parámetros a ciegas.

**`chain.rs`**: `Chain::ask(prompt, input) -> Outcome`, con `Outcome::Reply { provider, reply }` u `Outcome::Unavailable`. Para cada activo, en orden:

1. En pausa guardada → siguiente.
2. Entrada estimada más salida reservada supera `max_request_tokens` → siguiente, sin pedir ni castigar.
3. Descansando → siguiente, recordando cuándo vuelve.
4. Pide **una vez**, sin reintentos: reintentar es pasar al siguiente.
5. Éxito → devuelve. Fallo → aplica el castigo del 01 y sigue.

Si nadie respondió pero alguno solo descansa y vuelve en 90 s o menos, espera y lo intenta: es más barato que cargar un modelo de 5 GB. La espera pasa por el reloj inyectado. Un `Busy` de hasta 90 s es descanso; uno mayor, o sin plazo, es castigo corto.

**Transporte.** Reutiliza `SourceClient`, con la política `retries = 0`, `robots = false` y **`cache_ttl = 0`**: con caché, las conversaciones quedarían en `sources.db`. La pausa se guarda como `sessions:<nombre>`, así Groq web y Groq memoria se castigan por separado.

**Tiempos.** `Policy` suma un tope opcional hasta las cabeceras (`timeout_recv_response` de `ureq`) igual a `response_secs`, más un total de 120 s. Se pide `stream: true` para que las cabeceras lleguen al empezar a escribir.

**Respuesta.** El lector de SSE que hoy está dentro de `answers.rs::brave_parse` pasa a una función común que junta los `delta.content`; Brave sigue interpretando sus etiquetas aparte. Válida solo si terminó (`[DONE]` o `finish_reason`) y tiene texto. Cortada, vacía o solo con razonamiento es `Transient`: guardarla avanzaría el historial y perdería el bloque. `nothing` es válida.

**Pipeline.** `extract_block` se separa en `prepare(block, embed)` (acorta, arma prompt y entrada) y `finish(respuesta, preparado, origen, embed)` (lee, marca `unverified`, calcula vectores). El reintento y `fit` quedan en el camino local. `extract_block` sigue existiendo para la corrida local y `sessions-eval`, compuesta con esas dos partes: ambos caminos producen notas con el mismo código.

**Secretos.** Ampliar `redact.rs`: `gsk_…`, `nvapi-…`, JWT (`eyJ….….…`) y la contraseña de una URL (`esquema://usuario:clave@`). Vale también para el local.

## Tareas

- [x] Configuración, validación, rangos y comentario de ejemplo en `config/`.
- [x] Catálogo y cadena; constructor que recibe `Client`, `KeyStore`, configuración y reloj.
- [x] Tope de inicio de respuesta en `Policy` y lector SSE común, sin cambiar lo que entrega Brave.
- [x] Separar `pipeline.rs` sin cambiar la salida local.
- [x] Ampliar la censura.
- [x] `dev_log!`: proveedor, resultado, ms y tokens estimados. Nunca texto, cuerpo ni cabeceras.
- [x] Documentar catálogo, cascada y configuración en `memoria.md`; aclarar en `fuentes.md` que la memoria puede salir a la red si la persona lo activa.

## Aceptación

Con servidores en 127.0.0.1 y `MemoryKeyStore`:

- Dos proveedores sanos: el segundo recibe cero pedidos. Al invertir `providers`, se invierte.
- El primero tarda 11 s en empezar: se corta, queda en pausa 60 min y responde el segundo. Uno que empieza a los 2 s y termina a los 20 es válido.
- Una entrada de 9.000 tokens saltea Groq sin pedirle y sin pausa.
- Dos bloques seguidos con solo Groq: el segundo espera el minuto; con Z.AI detrás, lo atiende Z.AI.
- Respuesta cortada, vacía o `401`: pasa al siguiente con el castigo correspondiente.
- Después de un pedido, `sources.db` no contiene la entrada ni la respuesta.
- `[sessions_cloud]` en el archivo de un proyecto es un error.
- Las pruebas actuales de `pipeline.rs` y `answers.rs` pasan sin cambiar lo esperado.

## Resultado

Estado `done` (12 de diciembre de 2026). La persona configuró después los seis proveedores con claves reales sin errores; falta procesar conversaciones reales.

- Los parámetros de razonamiento se confirmaron en la documentación. La excepción es Google: `reasoning_effort: minimal` por la interfaz compatible con OpenAI es una inferencia.
- Los 10 s cuentan hasta las cabeceras: un servidor que las manda antes de escribir solo queda limitado por los 120 s.
