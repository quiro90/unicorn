# 05 Búsqueda y listado nativos

**Resultado:** en cada agente con hook, sus herramientas propias de búsqueda (grep), patrón de archivos (glob) y listado de carpeta se niegan, y el motivo trae el comando `unicorn` equivalente. Hoy solo pasa con `Grep`/`Glob` de Claude (`hook.rs::replacement`). La lectura nativa no se niega (decisión del spec).

Requiere **00**: nombres y campos confirmados. Las herramientas sin confirmar quedan fuera.

## Diseño

- **New: tabla `(Agent, tool_name) → (tipo, campos)`** en `hook.rs`, con tres tipos y su comando:

  | Tipo | Comando |
  |---|---|
  | búsqueda | `unicorn rg -n PATTERN [-g GLOB] [PATH]` |
  | glob | `unicorn rg --files -g PATTERN [PATH]` |
  | listado | `unicorn ls PATH` (bash) o `unicorn Get-ChildItem PATH` (Windows sin bash) |

  Reemplaza el `if agent == Agent::Claude && matches!(tool, "Grep" | "Glob")` de `pre_tool`. Filas previstas, sujetas a 00:
  - Claude: `Grep`, `Glob`
  - Gemini: `search_file_content`, `glob`, `list_directory`
  - Qwen: `grep_search`, `glob`, `list_directory`
  - Qoder: `Grep`, `Glob`, `LS`
  - Devin: `grep`, `glob`, `ls`
- **La negación según el formato del agente:**
  - Gemini: `{"decision":"deny","reason"}`, como `web_replacement`.
  - Los demás: `deny()`.

  Codex no tiene herramientas así.
- **Mensaje sin `--words "..."` literal:** hoy el agente puede copiar los puntos tal cual. Se arma el comando sin `--words` y se agrega una sola frase en inglés: «add `--words "<key words>"` to rank by meaning». Se conserva el entrecomillado de `quote()`.
- `ClaudeLike` hoy agrupa Qwen, Qoder y Devin: hace falta saber cuál es para la tabla. Se separa en variantes, o la tabla usa el nombre de `--agent`.

## Tareas

- [x] `crates/unicorn-cli/src/hook.rs`:
  - tabla
  - `replacement` generalizado
  - `Agent` distingue Qwen/Qoder/Devin
  - tests por fila (evento → negación con el comando esperado) y uno con campos faltantes → sin salida
- [x] `installer/hooks.go`: matchers nuevos por cliente (Gemini, Qwen, Qoder, Devin) y tests en Go del JSON escrito.
- [x] Docs:
  - `.litespec/docs/hook.md` («Qué responde» y «Qué escribe el Manager»)
  - `.litespec/docs/instalador.md` si cambian los avisos

## Aceptación

- Gemini `glob {"pattern":"**/*.rs"}` → deny con `unicorn rg --files -g '**/*.rs'`.
- Qwen `grep_search {"pattern":"decode","path":"src"}` → deny con `unicorn rg -n decode src`.
- `read_file` en cualquier agente → sin salida.
- Ningún motivo contiene `--words "..."`.

## Hecho

- `hook.rs::native_search` (tabla `(Agent, tool) → NativeSearch {kind, pattern, path, glob}`) reemplaza el `if` de Claude y a `replacement`. `deny_for` arma la negación según el agente. `Agent::Qwen` queda separado de `ClaudeLike` (Qoder, Devin).
- **Filas activas:**
  - Claude: `Grep`, `Glob`.
  - Gemini: `grep_search`, `search_file_content` (alias viejo), `glob`, `list_directory`.
  - Qwen: `grep_search`, `glob`, `list_directory`.
- **Qoder y Devin quedan fuera:** sus campos no están confirmados (00).
- El motivo de `Grep` ahora dice «(add --words with your key terms to rank by meaning)»; ya no trae `--words "..."`.
- `installer/clients.go`:
  - Gemini: `run_shell_command|grep_search|search_file_content|glob|list_directory|google_web_search|web_fetch`
  - Qwen: `run_shell_command|grep_search|glob|list_directory|web_search|web_fetch` (incluye las de 06)
  - `hooks_test.go` al día.
- **Checks (2026-12-05):**
  - `cargo test -p unicorn-cli --bin unicorn`: 21 ok (`gemini_and_qwen_search_tools_are_denied_with_the_unicorn_command`, `claude_grep_and_glob_…` actualizado).
  - `gofmt -l .` vacío, `go vet ./...` ok, `go test ./...` ok.

Docs: hook — tabla de búsqueda y listado nativos por agente (la lectura nativa nunca se niega); matchers nuevos de Gemini y Qwen.
