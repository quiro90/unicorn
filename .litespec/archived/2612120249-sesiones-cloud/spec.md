# Sesiones Cloud, modelo local recomendado y pausas por tipo de fallo

Estado `done` · Explore confirmado · Archivada el 12 de diciembre de 2026, sin Groq en la web (06) y con Gemma 4 12B sin probar (05). Los dos pendientes siguen en [index.md](../../docs/index.md#pendientes-abiertos).

## Objetivo

Procesar la memoria de sesiones con API gratuitas de LLM, en el orden que elija la persona, para ir más rápido y sin cargar la PC. El modelo local sigue siendo obligatorio y es la última opción. Además: recomendar bien entre Gemma 4 E4B y 12B según el equipo, castigar a cada proveedor según su fallo (también en la web) y sumar Groq a las respuestas web.

## Acuerdo

- **Local primero en importancia, último en uso.** Por defecto solo trabaja el modelo local. Sesiones Cloud se habilita únicamente con la memoria de sesiones activa. Si la memoria se desactiva, los cloud dejan de usarse; sus claves y su configuración se conservan.
- **Cascada, de a un bloque y de a un proveedor.** Sin paralelismo. `llama-server` se carga solo cuando ningún cloud puede procesar el bloque.
- **Orden inicial:** Cloudflare, Groq, Z.AI, Google AI Studio, OpenRouter, NVIDIA. La persona reordena los activos; los inactivos quedan debajo.
- **NVIDIA entra, última,** aunque sus condiciones pidan no enviar datos confidenciales.
- **Tiempos por defecto:** 10 s para empezar a responder y 60 min de pausa por fallo, propios de la memoria y separados de los 20 min de la web.
- **Dos castigos:** uno corto por fallo ocasional o demora y uno más largo por quedarse sin cupo. La misma regla se aplica a las API web.
- **Solo lo gratuito.** Sin modelos pagos. La persona no escribe modelos: usa el recomendado y, si el proveedor ofrece Gemma y GPT-OSS, elige entre los dos.
- **Mismo tamaño de bloque que el local.**
- **Privacidad:** alcanza con advertir antes de activar. Sin exclusión por proyecto para la nube (la exclusión general existente no cambia).
- **Claves separadas.** La memoria y Servicios API no comparten clave aunque sea el mismo proveedor: la persona la escribe dos veces si quiere.
- **E4B predeterminado,** 12B opcional. El Manager recomienda uno; nunca impide elegir el otro. Ante la duda, E4B.

**Autorización.** Implementación pedida el 12 de diciembre de 2026. La persona cargó y configuró los seis proveedores con sus claves y pidió archivar el mismo día. La descarga del 12B y el commit **no** están autorizados.

### Interpretaciones a confirmar durante la revisión

Elegidas para no frenar el spec; cambiar cualquiera afecta solo al paso indicado.

| Tema | Elección | Motivo | Paso |
|---|---|---|---|
| «10 s de respuesta» | Tiempo hasta que **empieza** a responder (con streaming). Una respuesta que ya empezó tiene hasta 120 s en total | 10 s para la respuesta entera castigaría 60 min a modelos gratuitos que funcionan pero escriben despacio | 02 |
| Castigo por cupo | 24 h, configurable de 1 a 168 h; si el servidor informa cuándo se renueva, vale esa hora | Los cupos conocidos son diarios: con 2 días se perdería uno entero | 01 |
| Clave rechazada | Mismo castigo largo, y se levanta al guardar otra clave o al probar la conexión con éxito | Reintentar una clave inválida no sirve, pero corregirla no debe obligar a esperar | 01, 04 |
| Límite por minuto | No es un fallo: el proveedor descansa y le toca al siguiente | Groq admite casi un bloque por minuto; castigarlo 60 min cada vez lo dejaría casi sin uso | 02 |
| Ubicación | Tercera pestaña de Memorias: Relaciones de archivos, Sesiones, **Sesiones Cloud** | Depende de la memoria y no mezcla sus claves con Servicios API | 04 |

## Fuera de alcance

Paralelismo entre proveedores, bloques más grandes, adaptar `admin sessions-eval` a la nube, proxies o URL personalizadas, modelos escritos a mano, modelos pagos, exclusión de proyectos solo para la nube, y los proveedores descartados abajo.

## Continuidad

- `preserve` · `required`: lectura de historiales, armado de bloques, prompt, notas, temas, `recall`, ritmo de las tandas, calibración, flags elegidos a mano y base `sessions.db` (esquema 3, sin cambios). Con Sesiones Cloud apagado, una corrida hace lo mismo que hoy.
- `preserve` · `required`: `[web] api_penalty_minutes` (20), orden y claves actuales de las API web.
- `extend`: `unicorn.toml` (sección `[sessions_cloud]`, clave `web.api_quota_hours`), catálogo de `llama.json`, API web con Groq, censura de secretos.
- `replace` · `breaking-approved` por la regla del repo (sin migraciones): `llama.json` pasa de `model` a `models`; `last_run` suma campos y una corrida vieja deja de mostrarse hasta la próxima.

## Hechos verificados

**Código**
- `memory/sessions/run/mod.rs::work` levanta el modelo antes de la primera tanda; `no_resources` revisa batería y RAM antes de empezar.
- `memory/sessions/pipeline.rs::extract_block` junta preparar el texto, pedir (con un reintento y `fit`) y leer las notas. `llm.rs::Chat` solo habla con `llama-server`.
- `sources/net.rs::SourceClient` ya da clave en cabecera, bloqueo de direcciones internas, tope de bytes y `api_attempt`, que guarda la pausa en `api_penalty` de `tmp/sources.db`. Hoy todo fallo recibe la misma duración y `NetError::Status` pierde el cuerpo del error, que es donde cada proveedor dice si fue el cupo.
- `sources/answers.rs::PROVIDERS` es el patrón de catálogo: una tabla estática con base, modelo, alternativa, clave y funciones.
- `config/catalog.rs::BOUNDS` alimenta solo la pantalla Avanzado con claves `sección.clave`. Por eso la sección nueva es plana y no `[sessions.cloud]`.
- Guardar una clave nueva no levanta hoy la pausa de una API web.

**Medición local** (Iris Xe, 12 de diciembre de 2026): 8 bloques en 1.811 s, unos 226 s por bloque, con 814 pendientes. Un bloque típico: ~6.000 tokens de entrada y ~450 de salida (estimación de `calibrate.rs`).

**Proveedores** (documentación oficial del 12 de diciembre de 2026, salvo lo marcado ¹, que viene de terceros)

| Id | Modelo recomendado (alternativa) | Cupo gratis | Bloques por día, estimado | Datos |
|---|---|---|---|---|
| `cloudflare` | `@cf/google/gemma-4-26b-a4b-it` (`@cf/openai/gpt-oss-20b`) | 10.000 neuronas/día; Gemma 9.091/27.273 por millón de tokens de entrada/salida, GPT-OSS 18.182/27.273 | ~150 (~80) | No entrena ni retiene |
| `groq` | `openai/gpt-oss-20b` | 30 por minuto, 1.000 por día, 8.000 tokens/min, 200.000 tokens/día | ~26 | No retiene por defecto |
| `zai` | `glm-4.7-flash` | Gratis; límites sin publicar, uno por vez¹ | Sin dato | No entrena con la API, salvo seguridad y abuso |
| `google` | `gemma-4-26b-a4b-it` | 30 por minuto, 16.000 tokens/min y 14.400 por día¹; sin plan pago para Gemma | Sin dato oficial | Puede usar el contenido y leerlo personas; condiciones distintas en EEE, Suiza y Reino Unido |
| `openrouter` | `google/gemma-4-26b-a4b-it:free` | 20 por minuto, 50 por día (1.000 con 10 créditos comprados) | 50 | Lo sirve Google AI Studio |
| `nvidia` | `nvidia/nemotron-3.5-lightning-30b-a3b` | Variable; ~40 por minuto¹ | Sin dato | Servicio de prueba: registra el uso y pide no enviar datos personales o confidenciales |

Fuentes: [Cloudflare: precios](https://developers.cloudflare.com/workers-ai/platform/pricing/), [errores](https://developers.cloudflare.com/workers-ai/platform/errors/) y [datos](https://developers.cloudflare.com/workers-ai/platform/data-usage/) · [Groq: límites](https://console.groq.com/docs/rate-limits) y [datos](https://console.groq.com/docs/your-data) · [Z.AI: precios](https://docs.z.ai/guides/overview/pricing), [códigos](https://docs.z.ai/api-reference/api-code) y [privacidad](https://docs.z.ai/legal-agreement/privacy-policy) · [Google: condiciones](https://ai.google.dev/gemini-api/terms) · [OpenRouter: límites](https://openrouter.ai/docs/api-reference/limits) · [NVIDIA: modelo](https://build.nvidia.com/nvidia/nemotron-3.5-lightning-30b-a3b); el aviso de datos de NVIDIA se leyó en la [documentación de Kilo](https://kilo.ai/docs/gateway/models-and-providers), no en sus condiciones.

**Descartados:** Kilo (Gemma gratis ya no está en su catálogo y los modelos gratuitos restantes pueden entrenar con los datos), Requesty (Gemma 31B, más pesado y servido por Google), Ollama Cloud y Cerebras (sin plan gratis permanente), Mistral (sin API en el plan gratis). Vaaya queda en observación: Gemma 26B y 200.000 tokens/día, pero es poco conocido.

## Arquitectura

```
run ─► round ─► engine::Engine ─┬─► cloud::Chain ─► sources::SourceClient (HTTP, clave, pausas)
                                └─► model::Model (llama-server, se levanta al primer uso)
pipeline: prepare(block) ─► texto ─► quien responda ─► finish(respuesta) ─► notas
```

- **Responsabilidades:** `pipeline` prepara y lee; `cloud` sabe de proveedores; `model` sabe de `llama-server`; `engine` decide quién atiende; `run` y `round` no conocen proveedores.
- **Extender sin tocar el centro:** un proveedor compatible con OpenAI es una entrada en `cloud/catalog.rs` y su ficha visible en el Manager.
- **Sin trait nuevo:** hay un solo tipo de cadena cloud y un solo modelo local, siempre en ese orden. Las pruebas reemplazan red, claves, reloj y arranque del modelo por las dependencias que ya se inyectan.
- **Catálogo en un solo lugar:** modelos, límites y reglas en Rust; el Manager los pide por la CLI. Nombre visible, ayuda y enlace de la clave viven en Go, como en `providers.go`.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Pausas según el tipo de fallo](01-pausas-por-fallo.md) | — | done |
| 02 | [Cadena de proveedores cloud](02-cadena-cloud.md) | 01 | done |
| 03 | [Corrida con cloud y local a demanda](03-corrida.md) | 02 | done |
| 04 | [Pestaña Sesiones Cloud](04-manager.md) | 03 | done; los seis configurados con claves reales |
| 05 | [Modelo local recomendado según el equipo](05-modelo-local.md) | — | done; 12B sin probar |
| 06 | [Groq en las respuestas web](06-groq-web.md) | 01 | no empezado: falta una respuesta real |

01 → 02 → 03 → 04 es el camino principal. 05 y 06 son independientes y se pueden entregar antes o después.

## Aceptación global

1. Con Sesiones Cloud apagado, la corrida no abre ninguna conexión externa y procesa como hoy.
2. Con Cloudflare y Groq activos y sanos, los bloques salen por Cloudflare, Groq recibe cero pedidos y `llama-server` no se inicia.
3. Si Cloudflare responde que agotó el cupo, el mismo bloque se guarda con Groq, y Cloudflare no recibe otro pedido hasta su vencimiento, tampoco en corridas nuevas.
4. Si todos fallan, el mismo bloque se guarda con el modelo local. Ningún bloque se pierde ni se guarda dos veces.
5. Al desactivar la memoria no hay pedidos cloud; al reactivarla vuelven orden, modelos y claves.
6. Ninguna conversación ni clave queda en `sources.db`, en los registros ni en los mensajes de error.
7. En la PC de referencia (40 GB de RAM, Iris Xe) el Manager recomienda E4B.

## Verificación global

Las de [AGENTS.md](../../../AGENTS.md#verification), con red simulada en 127.0.0.1, `UNICORN_HOME` temporal y `keyring.MockInit()`. Cada paso actualiza su documentación en el mismo cambio.

**A cargo de la persona, con claves propias** (gastan cupo y envían texto afuera): «Probar conexión» en cada proveedor activado y una corrida real con al menos Cloudflare, revisando a mano las notas. La calidad de los modelos cloud frente a E4B queda **sin medir** hasta entonces, por decisión de no adaptar `sessions-eval`.

**Pendiente de medir o confirmar:** límites reales de Google, Z.AI y NVIDIA; cuánto tarda cada uno en empezar a responder (¿alcanzan 10 s?); si Groq cuenta los tokens de salida pedidos o los usados; consumo y velocidad del 12B; Linux y macOS.

## Riesgos

- **Catálogos que cambian.** Un modelo gratis puede desaparecer: se ve como fallo, pasa al siguiente y se corrige en una versión nueva.
- **Cuentas pagas.** Una cuenta de Cloudflare, Groq o Z.AI con facturación activa puede cobrar lo que exceda el cupo gratis. Unicorn no puede saberlo por la clave: la ventana lo advierte y recomienda una cuenta gratuita.
- **Respuestas de baja calidad.** Las notas cloud pasan por los mismos controles que las locales, incluida la marca `unverified`.
