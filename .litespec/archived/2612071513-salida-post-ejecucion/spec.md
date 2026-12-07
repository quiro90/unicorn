# Salida post-ejecución · Unicorn reduce lo que ya corrió

Estado del cambio: **done** (2026-12-07). Explore del 2026-12-07. Implementación autorizada por el usuario el 2026-12-07 («has todo, ve midiendo… tambien no olvide test»). Archivo autorizado el 2026-12-07 («todo ok archivemos»).

## Objetivo

Cuando la IA corre un comando o un script que Unicorn no captó antes (bucles, `foreach`, pipes, `.ps1` en línea), el comando **corre crudo, como siempre**. **Después**, un hook post-ejecución le pasa la salida a Unicorn, que:

- **No la toca** si es chica, si no trae rutas o líneas `archivo:línea` o si no puede deducir nada (el caso normal: "casi no jode").
- **La reduce** si es grande y la entiende: colapsa el ruido conocido, agrupa rutas por carpeta y, con un tema claro, rankea lo relevante arriba.
- **Nunca omite en silencio:** lo que se omite queda dicho con conteo y carpeta, y la salida completa se puede pedir.

Lo aplican todos los agentes que permiten reemplazar la salida. Los demás no reciben nada: agregar contexto suma tokens y va en contra del objetivo.

Fuera de alcance: reescribir o envolver scripts antes de ejecutarlos (descartado en el explore por permisos, comillas y entorno); negar comandos para sugerir Unicorn (gasta un turno); el `pre-tool` actual, que no cambia.

## Acuerdo (Explore)

Charla del 2026-12-07:

- Problema: los agentes leen con scripts (`foreach ($p in $c){ if(Test-Path $p){ Get-ChildItem … } }`) que el hook no capta, porque la reescritura es todo o nada sobre lecturas simples.
- Descartado: que el hook pase el script entero a `unicorn ps '<script>'`, porque las reglas de permiso verían `unicorn` en vez del comando real; tampoco reemplazar solo la búsqueda dentro del script, porque rompe los pipelines de objetos de PowerShell y no sirve en bucles.
- Aceptado: «tomar esa salida de texto, evaluar… si hay rutas a montón evalúa… si no deduce nada devuelve tal cual o si no hay rutas devuelve tal cual (casi no jode)».
- Niveles: 0 no tocar, 1 ruido conocido, 2 agrupar, 3 rankear por tema. El usuario prefiere que sea «inteligente»; el nivel 3 entra con la regla de confianza (paso 03).
- «Evaluamos todos los agentes posibles… lo ideal que la mayoría compatible lo aplique.»

## Agentes (confirmado en 00)

| Agente | Evento | ¿Reemplaza la salida? | Cómo | Decisión |
|---|---|---|---|---|
| Claude Code | `PostToolUse` | **Sí** | `hookSpecificOutput.updatedToolOutput` con la forma de la herramienta (`Bash`: `stdout`, `stderr`, `interrupted`, `isImage`); si la forma no coincide, usa la original | **entra** |
| Copilot CLI | `postToolUse` | **Sí** | `modifiedResult` (`resultType: "success"`, `textResultForLlm`) | **entra** (cliente nuevo con hook) |
| Gemini CLI | `AfterTool` | **Como error** | `decision: "deny"` llega a la IA como `Tool result blocked: <reason>` con `EXECUTION_FAILED` | afuera |
| OpenCode | plugin `tool.execute.after` | Sí, en v1 | muta `output.output`; la v2 quitó ese hook y cambió la API | afuera (plugin JS sin API estable) |
| Codex | `PostToolUse` | **No** (openai/codex#63283, #63369) | solo `additionalContext` o `block` | afuera |
| Qwen Code | `PostToolUse` | **No todavía** (QwenLM/qwen-code#18217 lo planea) | solo `additionalContext` | afuera |
| Cursor | `postToolUse`, `afterShellExecution` | **No** | solo `additional_context` | afuera |
| Qoder, Devin Local | sin documentación del evento post | ? | ? | afuera |

Fuentes en [00](00-agentes.md).

## Decisiones compartidas

- **Ante la duda, no actuar.** Error de parseo, forma desconocida, agente sin reemplazo, salida chica o confianza baja → el hook no imprime nada y sale con 0 (como el `pre-tool`).
- **Solo texto.** La salida se analiza como texto; binario, imágenes o salidas con `interrupted` se dejan igual.
- **Sin LLM.** Igual que la búsqueda: reutiliza `found::parse_files`, `analyze::rank_paths` y `page::paths`/`page::lines`, más los embeddings Blink si el daemon está cargado.
- **Omitir sin esconder.** Cada omisión lleva conteo y carpeta. La salida completa se guarda en un archivo temporal de Unicorn y el marcador dice cómo leerla (paso 04).
- **El hook post no cambia permisos:** el comando ya corrió como el agente lo aprobó.

## Continuidad

- `extend` `hook.rs` con el evento `post-tool` y la respuesta por agente; `preserve` el `pre-tool` y `session-start`.
- `extend` el Manager (`hooks.go`, `clients.go`) con el evento post en los clientes que lo soportan; clientes nuevos (Copilot CLI, OpenCode) solo si el paso 00 los confirma.
- `extend` `stats` con las intervenciones post-ejecución.
- Compatibilidad: `not-applicable` (sin formatos viejos que conservar).

## Aceptación general

- Con salidas de ejemplo (listado chico, listado de 5.000 rutas con `node_modules/`, `Select-String` sobre 300 archivos, texto sin rutas, tabla de `Format-Table`), el post-hook devuelve: nada, reducido, rankeado, nada, nada (tests).
- En Claude Code, un `foreach` de `Get-ChildItem -Recurse` real llega reducido a la IA y el marcador permite leer la salida completa (verificación manual, la corre el usuario).
- Los agentes sin reemplazo no reciben configuración nueva.
- Verificación global de `AGENTS.md`.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [00](00-agentes.md) | Formato confirmado del evento post de cada agente y la decisión de cuáles entran | — | done |
| [01](01-clasificar-salida.md) | Clasificación de la salida: chica, rutas, `archivo:línea`, otra cosa | — | done |
| [02](02-reducir.md) | Niveles 1 y 2: ruido conocido y agrupación por carpeta | 01 | done |
| [03](03-tema-y-ranking.md) | Nivel 3: tema del comando y de la conversación, ranking con umbral de confianza | 02 | done |
| [04](04-salida-completa.md) | Salida completa guardada y marcador para pedirla | 02 | done |
| [05](05-hook-post.md) | `unicorn hook post-tool --agent X` con la respuesta de cada agente | 00, 02, 04 | done |
| [06](06-manager.md) | El Manager registra el evento post en los clientes confirmados | 00, 05 | done |
| [07](07-stats-docs.md) | `stats` de intervenciones y documentación viva al día | 05, 06 | done (falta la prueba manual) |

## Implementación (2026-12-07)

- Núcleo: `run/after.rs` reutiliza el ranking y la página de `unicorn rg`/`find` (`Paging` con `after_run`: sin strikes, `TRY`/`STOP` ni anexos). El tema de la conversación sale de `memory::sessions::last_user_text`, que lee solo los últimos 256 KB del historial.
- Diferencias con lo propuesto:
  - Las palabras del pedido del usuario solo ordenan rutas, no coincidencias: con coincidencias, el ranking omite archivos sin relación y el aviso hablaría de `--words`, que la IA no escribió.
  - Con tema no se omite nada: lo menos relacionado queda al final y el corte por presupuesto lo cuenta (`-- N more`).
  - También se prueban las rutas relativas a una carpeta que nombra el comando (`Get-ChildItem crates -Recurse -Name`), porque en la medición ese caso se escapaba.
- Decisión del paso 04 (tomada al implementar, porque el usuario pidió hacerlo todo): se guarda la salida completa en `~/.unicorn/after/` y se borra a las 24 h. Volver a correr el comando no sirve, porque el hook la achicaría otra vez.
- Medición (build de depuración, salidas reales de este repo):

  | Caso | Tokens antes | Después | Tiempo |
  |---|---|---|---|
  | `Get-ChildItem -Recurse -Name` (44k rutas, con `target/` y `node_modules/`) | ~992k | 255 (agrupado) | 7,5 s |
  | `Get-ChildItem crates -Recurse -Name` | 4,5k | 493 (agrupado) | 38 ms |
  | Ídem, con el pedido «donde se configura el hook de sesiones memoria» | 4,5k | 618 (`hook.rs` primero) | 78 ms |
  | `… \| Select-String -Pattern "fn "` (2.363 coincidencias) | 57,8k | 606 (rankeado) | 4,9 s |
  | Script de opencode del explore, `git log -n 300`, `Select-String` chico | — | sin cambio | ~20 ms |

  Pendiente: latencia en release y prueba en Claude Code y Copilot CLI reales.
