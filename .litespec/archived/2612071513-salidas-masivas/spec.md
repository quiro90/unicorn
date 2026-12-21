# Salidas masivas · Más margen solo en los casos extremos

Estado del cambio: **done** (2026-12-07). Explore del 2026-12-07, a partir de [salida-post-ejecucion](../2612071513-salida-post-ejecucion/spec.md). Archivo autorizado el 2026-12-07 («todo ok archivemos»).

## Objetivo

Cuando una salida es enorme (muchas veces el tope normal), Unicorn no la recorta al tope normal: entrega lo relevante hasta un **techo masivo** configurable. Vale para el hook `post-tool`, el contenido de páginas web, la respuesta de las API inteligentes y `unicorn recall`. Además:

- El `post-tool` analiza la salida **completa**, también cuando Claude Code la cortó antes del hook.
- Si la IA repite un comando parecido en los 15 minutos siguientes, recibe lo que no se le mostró, no lo mismo otra vez.

Fuera de alcance: cambiar los topes normales; la cantidad de resultados de la web (10 candidatos, 3 con extracto y 5 sugerencias; con API, 1 y 4); la memoria de repetición para `unicorn rg`/`find` (ya tienen strikes y paginado).

## Acuerdo (Explore)

Charla del 2026-12-07:

- Problema: «recortar eso a 1K en un caso real me parece un montón… quiero evitar que esos casos extremos unicorn corte agresivamente sin fundamento».
- Dos multiplicadores sobre la base de cada salida, elegibles por el usuario:
  - **Disparador** (qué es «mucho»): ×4 a ×12, **×9 por defecto**.
  - **Ampliación** (techo masivo): ×2 a ×4 en pasos de 0,5, **×2,5 por defecto**. No se permite más.
- «No es un ×2,5 estricto»: es un **techo, no una meta**. Si lo relevante ocupa 1,1k, se entrega 1,1k.
- Web: «es solo tokens en contenido»; la cantidad de URLs no cambia.
- Memoria de corto plazo: «tabla temporal, fecha hora 15 minutos, si viene un prompt MUY similar… comando anterior, resultados devueltos, pista de descartados».
- Hallazgo del explore (fuentes secundarias, a confirmar en 00): Claude Code guarda las salidas de más de ~30.000 caracteres en su propio archivo y le pasa al `PostToolUse` solo una vista previa de ~2.000, con `persistedOutputPath` y `persistedOutputSize`. Con eso, el `post-tool` actual casi nunca actúa en salidas grandes.

## Decisiones compartidas

- **Relativo a la base.** Cada salida usa su propio tope normal: `output.total_tokens` (1000) en el `post-tool`, `web.content_tokens` (700) en el extracto de página, `web.answer_tokens` (900) y `web.answer_content_tokens` (300) con API. Los dos multiplicadores son los mismos para todas.
- **Rampa, sin salto.** Por debajo de 2× la base no se toca nada (como hoy). Entre 2× y el disparador, el techo crece en línea recta desde la base hasta base × ampliación; desde el disparador, es base × ampliación. Una salida de 8,9k no recibe menos que una de 9k.
- **Techo, no meta.** Se entrega lo relevante que entre; nunca se rellena. La regla de ahorrar al menos un tercio sigue igual: si no ahorra, la salida llega tal cual.
- **Omitir sin esconder.** Lo que se corta queda contado y la salida completa se puede pedir.
- **Sin LLM**, como el resto de la búsqueda.

## Continuidad

- `extend` `run/after.rs` (presupuesto con rampa, salida completa, repetición), `hook.rs` (`persistedOutputPath`), `config.rs` (dos opciones nuevas con sus rangos, que el Manager ya muestra en opciones avanzadas), `run/web/online.rs` y `retrieve.rs` (techo en el contenido).
- `preserve` los topes normales, la cantidad de resultados web y el `pre-tool`.
- Compatibilidad: `not-applicable` (sin formatos viejos; la tabla de corto plazo es nueva).

## Aceptación general

- Con una salida de ~20k tokens de rutas relevantes, el `post-tool` entrega hasta ~2,5k; con una de 3k entrega lo mismo que hoy; con una enorme de puro ruido entrega menos de 1k (tests).
- Con Claude Code y una salida de más de 30.000 caracteres, el hook analiza el archivo completo (verificación manual, la corre el usuario).
- El mismo comando repetido dentro de 15 minutos recibe lo no mostrado; pasados 15 minutos, la salida normal (tests).
- Una página web de más de 9 × 700 tokens con muchos pasajes que responden entrega más de 700 y como mucho 1750; los resultados siguen siendo 3 + 5 (tests).
- Verificación global de `AGENTS.md`.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [00](00-confirmar-eventos.md) | Confirmado qué salida recibe el hook en Claude Code y Copilot CLI cuando es grande | — | done |
| [01](01-salida-completa.md) | El `post-tool` lee la salida completa de Claude Code (`persistedOutputPath`) | 00 | done |
| [02](02-configuracion.md) | `output.massive_trigger` y `output.massive_factor` con sus rangos | — | done |
| [03](03-techo-post-tool.md) | Presupuesto con rampa y techo en el `post-tool` | 01, 02 | done |
| [04](04-repeticion.md) | Tabla de corto plazo: un comando repetido recibe lo no mostrado | 03 | done |
| [05](05-web.md) | Techo masivo en el contenido de páginas y en la respuesta de API | 02 | done |
| [06](06-medir-docs.md) | Medición corta y documentación viva al día | 03, 04, 05 | done |
| [07](07-recall.md) | `recall`: detalle de 3 temas y el índice de los demás dentro del techo masivo | 02 | done |

## Implementación (2026-12-07)

- 00: confirmado con un historial real de Claude Code (`toolUseResult` de un Bash con 35.307 caracteres): `tool_response` trae `stdout` cortado (~30.000), `persistedOutputPath` y `persistedOutputSize`; la IA ve una vista previa de 2 KB. La documentación oficial (tools-reference) confirma la vista previa con ruta. Copilot CLI no documenta un corte: se usa `textResultForLlm` como llega.
- Diferencias con lo propuesto:
  - Un valor fuera de rango es un error, como el resto de `BOUNDS` (no se lleva al límite); `massive_factor` que no va de a 0,5 también.
  - La tabla de corto plazo vive en `after/recent.json` (junto a las salidas completas), no en `tmp/`. Guarda un hash por ruta mostrada; de las coincidencias, por archivo.
  - La respuesta de API se corta en el último fin de oración o de línea que entra (`answers::cut`), como antes, no por párrafo.
  - La página web: el lector entrega lo que responde; con una pregunta que todos los pasajes contestan igual, puede quedar por debajo del tope normal (techo, no meta). El test compara el mismo texto sin pregunta con los dos presupuestos.
- Medición (build de depuración, salidas reales de `crates/`, eventos de Claude Code armados con `stdout` cortado a 30.000 caracteres y `persistedOutputPath`):

  | Caso | Tokens antes | Después | Tiempo |
  |---|---|---|---|
  | `Get-ChildItem crates -Recurse -Name` | ~7,5k | 980 (agrupado) | 56 ms (5,7 s en frío, recién compilado) |
  | Ídem, repetido | ~7,5k | 637 (las 301 rutas no mostradas) | 41 ms |
  | `… \| Select-String -Pattern "fn "` (2.391 coincidencias) | ~96k | 2.493 (rankeado, techo 2.500) | 4,7 s |
  | Ídem, repetido | ~96k | 2.553 (1.985 líneas no mostradas) | 4,0 s |
  | Ídem, tercera vez | ~96k | 2.560 (tal cual hasta el techo) | 0,3 s |

  Antes de este cambio, el hook de Claude Code analizaba solo los primeros ~30.000 caracteres (lo que trae `stdout`) y el marcador apuntaba a esa parte.