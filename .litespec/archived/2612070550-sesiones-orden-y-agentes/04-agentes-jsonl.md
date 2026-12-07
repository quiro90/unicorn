# 04 · Qoder, Qwen, Copilot CLI y MiniMax

Requiere: 03 (`Agent`, raíces por variable, despacho en `transcript::read`).

## Resultado

La memoria de sesiones arma notas de estos cuatro agentes, con su `cwd` como proyecto y su nombre de agente en la nota. Un archivo que no se reconoce se saltea.

## Formatos

| Agente | Raíz (variable / defecto) | Historial | `cwd` | Mensajes |
|---|---|---|---|---|
| Qoder CLI | `QODER_CONFIG_DIR` / `~/.qoder` | `projects/<slug>/<id>.jsonl` (no `subagents/`) | `cwd` por línea | Compatible con Claude Code: reusar `claude_line` |
| Qwen Code | `QWEN_HOME` / `~/.qwen` | `projects/<carpeta>/chats/<id>.jsonl` (no `archive/`) | `cwd` en el sobre de cada línea | `type` user/assistant; texto en `message.parts[].text`; descartar `thought`, `functionCall`, `functionResponse` |
| Copilot CLI | `COPILOT_HOME` / `~/.copilot` | `session-state/<id>/events.jsonl` (y el formato viejo `session-state/<id>.jsonl`) | `workspace.yaml` junto al historial (`cwd`; si falta, `git_root`) | Eventos de mensaje del usuario y respuesta final del asistente; descartar herramientas y salida de shell |
| MiniMax Code | `MINIMAX_DATA_DIR` / `~/.minimax` | `v2/sessions/AAAA/MM/DD/<sesión>/messages.jsonl` (no `snapshots/`) | `v2/sqlite/runtime-state.sqlite`, tabla `local_runtime_sessions`, `workspace_dir` por `session_id` (= `sessionId` de `manifest.json`), solo lectura | `message.role` `user`/`assistant`, partes `type: text`; descartar `toolResult`, `custom`, `compactionSummary`. Del usuario, solo el rango `canonicalTextRange` (UTF-16) si está, porque el bloque puede traer recordatorios del runtime |

Fuentes: docs.qoder.com/cli/sessions; qwenlm.github.io/qwen-code-docs (headless) y QwenLM/qwen-code#10579; docs.github.com (Copilot CLI session data / chronicle) y github/copilot-cli#714; MiniMax-AI/minimax-code#575 y el equipo del usuario (17 sesiones, 2026-12-07: `message_id`, `turn_id`, `message{role, content, timestamp, canonicalTextRange, hostMetadata}`; `manifest.json` sin `cwd`).

Decisiones locales:
- Copilot y MiniMax no traen `cwd` en las líneas: se lee una vez por historial (archivo hermano o SQLite) y se pasa como `cwd` inicial al lector (`read_lines` ya admite un `cwd` de arranque en `chunk.cwd`).
- MiniMax: la base de MiniMax se abre en solo lectura, se lee una vez por corrida en un mapa `session_id → workspace_dir`; si está bloqueada o no existe, sus historiales se saltean. Supuesto a verificar en la aplicación: `hostMetadata` podría traer el `cwd`; si lo trae, se prefiere y no hace falta la base.
- Fecha del mensaje (`Message::at`): el campo de fecha de cada formato convertido a ISO; si es milisegundos Unix (MiniMax), convertir.

## Tareas

- [x] Descubrimiento de los cuatro en `history.rs` (funciones por agente del paso 03).
- [x] Lectores en `transcript.rs`: `qwen_line`, `copilot_line`, `minimax_line`; Qoder usa `claude_line`.
- [x] `cwd` de Copilot (`workspace.yaml`, sin dependencia nueva: solo la línea `cwd:`) y de MiniMax (SQLite con `rusqlite`, ya en el proyecto).
- [x] Fixtures a mano en los tests (home temporal, `UNICORN_HOME` de prueba), uno por agente, con: un mensaje del usuario, una respuesta, una herramienta (que no debe aparecer) y una línea rota (que se saltea).
- [x] Test: un `messages.jsonl` de MiniMax sin fila en la base → se saltea, el resto sigue.
- [x] Doc de módulo de `transcript.rs` con los formatos nuevos.

## Aceptación

- `cargo test -p unicorn-core sessions` pasa: cada fixture produce exactamente los mensajes de usuario y asistente, con el `cwd` esperado y `Agent::name` correcto.
- Usuario (manual): con la memoria de sesiones activa, «Procesar ahora» y luego Memorias → Sesiones muestra notas con agente `minimax`.

Docs: pendiente (paso 07).

## Resultado (2026-12-07)

- Hecho en un archivo nuevo, `sessions/agents.rs` (en vez de crecer `transcript.rs`): un lector genérico de rol y texto (Qwen, Copilot y los del paso 05) y uno propio para MiniMax; Qoder usa `claude_line`. `transcript::read` despacha y toma la carpeta inicial de `agents::start_cwd`.
- MiniMax: `hostMetadata` no trae la carpeta (solo tareas de fondo); se usa `local_runtime_sessions.workspace_dir`. El rango `canonicalTextRange` coincide con lo tipeado al final del texto armado (21 de 22 mensajes del usuario; el otro es del runtime).
- Tests: Qwen, Copilot (con y sin `workspace.yaml`), MiniMax (con y sin fila en la base) y fechas en milisegundos.
- Prueba con datos reales, solo lectura y sin modelo (test temporal, borrado): MiniMax 18 historiales, 43 mensajes, todos con carpeta.

Docs: `memoria.md`, `estado.md`.
