# 03 · Base para más agentes

## Resultado

`history::discover` encuentra historiales de cualquier agente soportado con un solo punto de extensión por agente, y la memoria de archivos sigue mirando solo Claude Code y Codex. Codex se lee de todos sus perfiles.

## Código

- `crates/unicorn-core/src/memory/history.rs`:
  - `Agent`: sumar `MiniMax`, `OpenCode`, `Qoder`, `Qwen`, `Copilot`, `Gemini`, `Cursor`, `Antigravity` (cada paso 04–06 implementa su lector; acá solo el esqueleto que usan).
  - **nuevo** `Agent::name(self) -> &'static str` (`claude`, `codex`, `minimax`, `opencode`, `qoder`, `qwen`, `copilot`, `gemini`, `cursor`, `antigravity`): reemplaza a `sessions::run::agent_name` (borrarlo; actualizar `run.rs` y `sessions/eval.rs`).
  - **nuevo** `Agent::tracks_files(self) -> bool`: `true` solo para `Claude` y `Codex`.
  - `discover(home)`: separar en una función por agente (`claude_sources`, `codex_sources`, …) llamadas desde `discover`; flujo principal arriba. Mantener el orden por ruta al final.
  - **nuevo** `fn root(home, var, default) -> PathBuf`: la variable de entorno si está definida y no vacía, si no `home.join(default)`. Para testear sin tocar el entorno real, la lectura de variables se inyecta (por ejemplo `discover_with(home, env: &dyn Fn(&str) -> Option<String>)` usado por `discover` con `std::env::var`).
  - Codex: todas las carpetas `~/.codex*` con `sessions/` (como `.claude*`) y `$CODEX_HOME/sessions`, sin duplicar si coinciden (mismo criterio que `codexProfiles` en `installer/clients.go`).
- `crates/unicorn-core/src/memory/explore.rs:123` y `memory/eval.rs:64`: filtrar `discover` con `Agent::tracks_files` (la memoria de archivos no cambia).
- `crates/unicorn-core/src/memory/sessions/transcript.rs`: `read` despacha por agente; los agentes de líneas JSONL comparten `read_lines` (ya existe en `history.rs`) y solo aportan su `fn <agente>_line(&Value) -> Parsed`. Dejar el `match` exhaustivo para que cada agente nuevo obligue a definir su lector; mientras un paso no esté hecho, su brazo devuelve `Parsed::default()` (nada).
- El doc de módulo de `history.rs` y `transcript.rs` lista los formatos por agente (se completa en cada paso).

## Tareas

- [x] `Agent` ampliado, `name`, `tracks_files`; fuera `agent_name`.
- [x] `discover` por agente con raíces inyectables; Codex con perfiles.
- [x] Memoria de archivos filtrada por `tracks_files`.
- [x] Tests (`history.rs`):
  - el existente `discover_finds_claude_profiles_and_codex_sessions` sigue pasando;
  - `~/.codex-trabajo/sessions/…` y `CODEX_HOME` apuntando a otra carpeta se encuentran, sin duplicados;
  - un historial de un agente nuevo no aparece en la memoria de archivos (`explore`).

## Aceptación

- `cargo test -p unicorn-core memory` pasa; sin carpetas de otros agentes, `discover` devuelve lo mismo que hoy más los perfiles de Codex.

Docs: pendiente (paso 07: `memoria.md`, agentes y raíces; `estado.md`, qué lee Unicorn de cada agente).

## Resultado (2026-12-07)

- Hecho, con dos ajustes al contrato: en lugar de `Agent::tracks_files`, la memoria de archivos usa `history::discover_for_files` (Claude Code y Codex, sin abrir bases de otros agentes); y las variables se inyectan como `Deps::env` (`run::real_env` en la CLI, `|_| None` en los tests). `Agent::name` reemplaza a `run::agent_name`. La memoria de archivos ahora también lee los perfiles `~/.codex*` (no `$CODEX_HOME`).
- Tests nuevos en `history.rs`: `discover_finds_every_agent_and_only_their_histories` y `environment_variables_move_an_agent_without_repeating_codex`.

Docs: `memoria.md` (tabla de agentes, excepción de `$CODEX_HOME` en la memoria de archivos).
