# 01 — `--agent hermes` y `--agent openclaw` en el hook

Todo en `crates/unicorn-cli/src/hook/`. `unicorn-core` no cambia, salvo la lista `SESSION_VARS` si el paso 00 encuentra una variable de sesión.

## `agent.rs` (único lugar que conoce los formatos)

- `Agent::Hermes` y `Agent::OpenClaw`, con su comentario de una línea que dice qué los distingue (como los demás). `Agent::parse`: `"hermes"` y `"openclaw"`.
- `SHELL_TOOLS`: agregar `terminal`, que es el de Hermes. `exec` ya está.
- `Agent::shell`: Hermes y OpenClaw según el paso 00 (Posix fuera de Windows; en Windows, lo que diga el 00 o `Unknown`).
- `Agent::render`:
  - **Hermes:**
    - Rewrite → `{"action":"modify","args":<entrada>}`.
    - Deny → la forma que elija el 00.
    - Replace → `{"result": <texto>}`.
    - Context → `{"context": <guía>}`.
  - **OpenClaw:** el formato de Claude Code (`hookSpecificOutput`), como Pi, porque lo interpreta nuestro plugin. Así el plugin no tiene una tabla propia.
- **Lectura del evento:**
  - Hermes usa `tool_name`/`tool_input` (y `is_first_turn` en `pre_llm_call`).
  - OpenClaw llega ya en el formato de Claude, armado por el plugin.
  - Si Hermes nombra distinto algún campo (paso 00), se traduce **aquí**, en una función chica, y no en `hook.rs`.

## `tools.rs` (búsquedas nativas)

- Hermes:
  - `search_files`: con `target: "name"` va a `Glob`, si no a `Grep` (`pattern`, `path`, `file_glob`).
  - `web_search`: va a `unicorn web "<query>"`.
  - `web_extract`: va a `unicorn web <url>`, solo para la primera URL; si trae más, se niega con un comando por URL.
- OpenClaw: `grep`, `find` y `ls` como los de Pi; `web_search` y `web_fetch` como `WebSearch`/`WebFetch` de Claude.
- Se reutiliza `search(...)` y la negación existente. No se agrega un camino nuevo.

## `session-start` solo en el primer turno (Hermes)

- Con `--agent hermes`, si el payload trae `is_first_turn: false`, la salida es vacía (no-op).
- La decisión vive en el hook, no en el Manager ni en un script.

## Backend o host remoto

Según el paso 00, punto 5: si el evento dice que el comando corre fuera de la máquina (Hermes `docker`/`ssh`/…, OpenClaw `host: sandbox`/`node`), `pre-tool` no reescribe y responde vacío. Es falla abierta, porque allá no hay `unicorn`.

## Tests (en `hook/tests.rs`, sin red)

- `hermes_rewrites_terminal_with_modify`, `hermes_blocks_native_search_with_unicorn_command`.
- `hermes_session_context_only_on_first_turn`, que también comprueba que Hermes no admite reemplazar la salida (sin post-tool, paso 00).
- `openclaw_uses_its_own_tool_names`.
- `remote_exec_is_not_rewritten` (OpenClaw; Hermes lo resuelve el Manager con `terminal.backend`, `TestHermesRemoteTerminalSkipsPreTool`).
- Ampliar `each_agent_gets_its_format` y `the_manager_writes_only_known_agents_and_events` con los dos agentes nuevos.

Estado: done.
