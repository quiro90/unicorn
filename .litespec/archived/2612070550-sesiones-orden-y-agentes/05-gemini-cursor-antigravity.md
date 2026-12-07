# 05 · Gemini CLI, Cursor y Antigravity

Requiere: 03.

## Resultado

La memoria de sesiones arma notas de Gemini CLI, de los chats de agente de Cursor (CLI y ventana Agents) y de Antigravity, a partir de sus transcripts en texto. Lo que no es texto legible (protobuf, `.pb` cifrados) no se toca.

## Formatos

| Agente | Raíz (variable / defecto) | Historial | `cwd` | Mensajes |
|---|---|---|---|---|
| Gemini CLI | `GEMINI_CLI_HOME` / `~/.gemini` | `tmp/<proyecto>/chats/session-*.jsonl` (no `checkpoint-*.json`, no subcarpetas de subagentes) | `projects.json` en la raíz: carpeta → id de proyecto; se invierte para el `<proyecto>` del historial | Primera línea: metadatos. Después registros con `type` `user`/`gemini`; texto en `content`; descartar `info`, `toolCalls`, `thoughts` |
| Cursor | `~/.cursor` | `projects/<proyecto>/agent-transcripts/*.jsonl` | Del registro si lo trae; si no, `meta.json` del chat o el nombre de la carpeta del proyecto si es una ruta reconocible; si no hay, se saltea | Mensajes con `role` `user`/`assistant` y partes de texto; descartar herramientas y razonamiento |
| Antigravity | `~/.gemini/antigravity` | `brain/<id>/.system_generated/logs/transcript.jsonl` (no `transcript_full.jsonl`, no `conversations/*.pb`) | Del registro si lo trae; si no, se saltea | Mensajes de usuario y del modelo con texto; descartar herramientas |

Fuentes: github.com/google-gemini/gemini-cli docs/cli/session-management.md y PR #23749 (JSONL, 2026); agentgrep.org/backends/cursor-cli, jazzyalex.github.io/agent-sessions (Cursor y Antigravity), agentgrep.org/backends/antigravity-cli.

Decisiones locales:
- Gemini: los `session-*.json` viejos (un objeto entero, no JSONL) se ignoran: Gemini los migra a JSONL al retomarlos. Si Gemini reescribe un historial, `head_hash` cambia y se relee entero, reconociendo lo ya visto (`fresh`), como hoy.
- Supuesto a verificar al aplicar, sin muestra real: los nombres exactos de campos de Cursor y Antigravity. Se escribe el lector tolerante (buscar `role`/`type` y texto en `content` como string o lista de partes `text`) y el fixture documenta la forma asumida. Si en una prueba manual no aparecen notas, se anota como pendiente en `memoria.md` sin bloquear el cambio.

## Tareas

- [x] Descubrimiento de los tres en `history.rs`.
- [x] Mapa de proyectos de Gemini (`projects.json`, leído una vez por corrida).
- [x] Lectores `gemini_line`, `cursor_line`, `antigravity_line` en `transcript.rs`.
- [x] Fixtures a mano: mensaje del usuario, respuesta, herramienta (no aparece), línea rota (se saltea); para Gemini además un `checkpoint-x.json` que no se lee y un proyecto ausente de `projects.json` (se saltea).

## Aceptación

- `cargo test -p unicorn-core sessions` pasa con los tres fixtures.
- Ningún archivo `.pb`, `store.db` ni `checkpoint-*.json` se abre (test de `discover`).

Docs: pendiente (paso 07).

## Resultado (2026-12-07)

- Hecho con el lector genérico de `agents.rs`. Gemini toma la carpeta de `tmp/<proyecto>/.project_root` o de `projects.json`; Cursor (y Qwen, si la línea no trae `cwd`) reconstruye la carpeta desde el nombre del proyecto recorriendo el disco (`unslug`); Antigravity, solo si la línea la trae.
- Tests: Gemini (`projects.json` y `.project_root`), Cursor y Antigravity, reconstrucción de carpetas y filtros de `discover` (no se leen `checkpoint-*`, `transcript_full`, `snapshots/`, `subagents/` ni `archive/`).
- Sin datos reales: los formatos siguen su documentación (pendiente en `memoria.md`).

Docs: `memoria.md`.
