# Memoria de sesiones · Orden de procesado y más agentes

Estado del cambio: **done** (2026-12-07). Explore confirmado el 2026-12-07. Implementación autorizada por el usuario el 2026-12-07 («Sí, aplicalo»: pasos 01–07). Archivo autorizado el 2026-12-07 («Sí, archivalo»), antes de la prueba manual en el Manager, que queda pendiente.

## Objetivo

1. **Orden:** cada corrida procesa primero lo de hoy y ayer (para retomar sesiones) y reserva parte del cupo a lo más viejo, empezando por lo más antiguo (para que no se pierda: Claude Code y Gemini CLI borran sus historiales a los 30 días por defecto).
2. **Más agentes:** la memoria de sesiones lee también los historiales de MiniMax Code, OpenCode, Qoder CLI, Qwen Code, GitHub Copilot CLI, Gemini CLI, Cursor (CLI/Agents), Antigravity y los perfiles de Codex (`CODEX_HOME`, `~/.codex*`).
3. **Web:** por defecto, respuesta de una API 900 tokens y texto de una página 700.
4. **Manager:** el texto de «Procesar» avisa que puede tardar y en qué orden trabaja.

Fuera de alcance: la memoria de archivos (relaciones) sigue leyendo solo Claude Code y Codex; Cline, Zed, Devin Local y ADE (guardan dentro del editor, sin formato legible estable); los `.pb` cifrados de Antigravity y los blobs protobuf de Cursor.

## Acuerdo (Explore)

Charla del 2026-12-07:

- «Procesar ahora» y la tarea programada corren lo mismo (`SessionsRunNow` → `unicorn memory sessions`). Hoy el orden es solo «lo más reciente primero» ([run.rs](../../../crates/unicorn-core/src/memory/sessions/run.rs) `run`), con tope de 20 bloques o 30 minutos por corrida: con atraso grande lo más viejo puede no llegar antes de que el agente lo borre.
- Propuesta aceptada: recientes = modificados en las últimas **48 h**, del más nuevo al más viejo, hasta 15 de 20 bloques; atrasados = el resto, **del más viejo al más nuevo**, con al menos 5 reservados; el cupo que un grupo no usa pasa al otro.
- Agentes: «hagamos todo, en el peor de los casos si no se encuentra o no es leíble se saltea y ya… la mayoría de gente tendrá 1 o 2 agentes».
- Web: «Respuesta de una API por defecto sea 900 tokens. Texto de una página ampliaría a 700 tokens».
- Texto de «Procesar» aceptado (ver paso 02).
- «Hagamos todo un LiteSpec, con los pasos detallados (no 2 specs distintos)».

## Decisiones compartidas

- **Un lector que falla no corta nada:** carpeta ausente, archivo ilegible, formato desconocido o base bloqueada → ese historial se saltea en silencio (como hoy con `transcript::read` en `explore`). Nunca se escribe en los archivos ni en las bases de los agentes: solo lectura (SQLite con `mode=ro`).
- **Mismo modelo de avance:** cada historial es una fila de `sources` (`path`, `offset`, `size`, `modified`, `head_hash`). Para los JSONL el offset son bytes, como hoy. Para OpenCode, `path` es virtual (`<opencode.db>#<session_id>`) y `offset` es el último `seq` leído (paso 06). Sin cambios de esquema en `sessions.db`.
- **Formato común:** cada lector devuelve `transcript::Message` (rol, texto, fecha, `cwd`, offset). Solo texto del usuario y de la IA; nunca herramientas, razonamiento, subagentes ni contexto inyectado (misma política que el doc de `transcript.rs`). Sin `cwd` no hay proyecto: el historial se saltea.
- **Raíces por variable de entorno:** cada agente respeta su variable si está definida (`CODEX_HOME`, `MINIMAX_DATA_DIR`, `QODER_CONFIG_DIR`, `QWEN_HOME`, `COPILOT_HOME`, `GEMINI_CLI_HOME`); si no, la carpeta por defecto bajo el home inyectado en `Deps::home`.
- **Formatos sin muestra real** (Qoder, Qwen, Copilot, Gemini, Cursor, Antigravity): se implementan según su documentación (fuentes en cada paso) y se prueban con fixtures escritos a mano. *Supuesto*: los formatos son los documentados a 2026-12; si cambian, el lector saltea y se actualiza en otro cambio. MiniMax, OpenCode, Claude y Codex tienen datos reales en el equipo del usuario.

## Continuidad

- `replace` el orden «más reciente primero» por recientes/atrasados con cupo (sin compatibilidad: comportamiento interno).
- `extend` `history::Agent` y `history::discover` con los agentes nuevos; `preserve` la memoria de archivos (`memory/explore.rs`, `memory/eval.rs`) limitada a Claude y Codex.
- `replace` los valores por defecto `web.answer_tokens` (800→900) y `web.content_tokens` (600→700); `preserve` lo que el usuario fijó en `unicorn.toml`.
- Compatibilidad: `not-applicable` (sin cambios de formato de archivos de Unicorn).

## Aceptación general

- Con historiales recientes y atrasados listos, una corrida procesa hasta 15 bloques recientes (del más nuevo) y al menos 5 atrasados (del más viejo); sin uno de los grupos, el otro usa los 20 (test).
- Con fixtures de cada agente bajo un home temporal, `unicorn memory sessions` (con modelo falso en los tests) arma bloques con su `cwd` y su nombre de agente; un archivo roto se saltea y el resto se procesa (tests).
- Con los datos reales del usuario, una corrida manual encuentra las sesiones de MiniMax y OpenCode (verificación manual, la corre el usuario).
- `unicorn web` sin `unicorn.toml` usa 900/700; Avanzado muestra esos valores por defecto.
- Verificación global de `AGENTS.md` (cargo fmt/clippy/test, frontend check/build, gofmt/vet/test).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [01](01-orden-procesado.md) | Recientes primero con cupo; atrasados del más viejo, con reserva | — | done |
| [02](02-web-y-texto.md) | Web 900/700 por defecto y texto nuevo de «Procesar» | 01 | done |
| [03](03-base-lectores.md) | `Agent` extensible, raíces por variable, perfiles de Codex, memoria de archivos filtrada | — | done |
| [04](04-agentes-jsonl.md) | Qoder, Qwen, Copilot CLI y MiniMax | 03 | done |
| [05](05-gemini-cursor-antigravity.md) | Gemini CLI, Cursor (JSONL) y Antigravity (transcript) | 03 | done |
| [06](06-opencode.md) | OpenCode desde `opencode.db`, avance por `seq` | 03 | done |
| [07](07-docs.md) | Documentación viva, README y texto del Manager al día | 01–06 | done |

## Verificación (2026-12-07)

- `cargo fmt --all --check` limpio; `cargo clippy --workspace --all-targets -- -D warnings` limpio; `cargo test --workspace`: núcleo 477, CLI 26 + 9, integración 1 + 23, todo ok.
- `installer/frontend`: `npm run check` (0 errores) y `npm run build` ok. Go no cambió (sin `gofmt`/`go vet`/`go test`).
- Datos reales, solo lectura y sin modelo: MiniMax 18 historiales y 43 mensajes, OpenCode 52 y 129, Claude Code 264 y 4.692, Codex 36 y 373; todos los mensajes con carpeta de proyecto.
- **Pendiente (lo corre el usuario):** con la memoria de sesiones activa, «Procesar ahora» y luego Memorias → Sesiones: notas de `minimax` y `opencode` en sus proyectos. Avanzado → Web muestra 900 y 700.
- **Sin verificar:** Qoder, Qwen, Copilot CLI, Gemini CLI, Cursor y Antigravity con sesiones reales.
## Cierre (2026-12-07)

- Docs al día: `memoria.md` (agentes, orden del lote, pendientes), `estado.md`, `fuentes.md`, `index.md`, README es/en y `AGENTS.md`.
- Límites: la prueba en el Manager y los agentes sin sesiones reales quedan como «Sin verificar» en `memoria.md`.
