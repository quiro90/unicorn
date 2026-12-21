# 00 Formatos de herramientas nativas

**Resultado:** para cada agente con hook, los nombres y campos exactos de sus herramientas nativas de búsqueda, listado y web, más la forma real del comando de terminal en Windows. Todo confirmado en la doc oficial o en un evento real. 03, 05 y 06 leen solo esta tabla.

## Qué confirmar

| Agente | Búsqueda / listado | Web | Terminal |
|---|---|---|---|
| Gemini CLI | `glob` (`pattern`, `path`), `search_file_content` (`pattern`, `path`, `include`), `list_directory` (`path`, `ignore`) | ya confirmado (`unicorn-web` 00) | — |
| Qwen Code | `glob`, `grep_search` (¿o `search_file_content`?), `list_directory`: nombres y campos | `web_fetch`, `web_search`: la doc daba 404, reintentar | — |
| Qoder | `Grep`, `Glob`, `LS`: ¿mismos campos que Claude? | `WebSearch`/`search_web`, `WebFetch`/`fetch_content`: nombre y campos | `Bash`/`run_in_terminal` |
| Devin | `grep`, `glob`, `ls`: nombres y campos | `webfetch` (sin búsqueda): campos | `exec`: ¿indica la shell? |
| Codex | sin herramientas propias (todo por la shell) | alojada: fuera | `tool_input.command`: ¿string o lista? ¿envuelto en `bash -lc` o `powershell.exe -Command`? ¿hay campo de shell? |

- Los nombres de la tabla vienen de memoria y son supuestos hasta confirmarlos.
- **Devin y `~/.claude/settings.json`:** confirmar con qué `tool_name` llegan sus herramientas al hook de Claude, y que no haya doble reescritura. Hoy `wraps("unicorn rg …")` da `false`, así que una segunda pasada no toca el comando.

## Tareas

- [x] Leer la doc oficial de hooks y de herramientas de cada agente (fuentes de `unicorn-hooks` 00 y `unicorn-web` 00) y llenar "Hecho" con fecha y URL.
- [x] Codex en Windows: la forma de `command` quedó confirmada en el código fuente (string sin envolver), así que no hace falta el evento real.
- [x] Lo que no se confirme queda marcado «sin confirmar», y esa herramienta queda fuera de 03, 05 y 06.

## Aceptación

- Cada fila de 05 y 06 tiene nombre de herramienta y campos con fuente y fecha.
- La forma del comando de Codex en Windows quedó confirmada o marcada como pendiente de evento real.

## Hecho

Leído en código fuente y documentación oficial el 2026-12-05 (investigación delegada, solo lectura).

| Agente | Herramienta (`tool_name`) | Campos | Fuente |
|---|---|---|---|
| Gemini | `glob` | `pattern`, `dir_path` | gemini-cli `packages/core/src/tools/definitions/base-declarations.ts`, `glob.ts`; `docs/reference/tools.md` |
| Gemini | `grep_search` (alias viejo `search_file_content`) | `pattern`, `dir_path`, `include_pattern` | ídem, `ripGrep.ts`/`grep.ts`, `tool-names.ts` (`TOOL_LEGACY_ALIASES`) |
| Gemini | `list_directory` | `dir_path` | ídem, `ls.ts` |
| Qwen | `glob` | `pattern`, `path` | qwen-code `packages/core/src/tools/tool-names.ts`, `glob.ts` |
| Qwen | `grep_search` | `pattern`, `path`, `glob` | `grep.ts`, `ripGrep.ts` |
| Qwen | `list_directory` | `path` | `ls.ts` |
| Qwen | `web_search` | `query` | `web-search.ts` |
| Qwen | `web_fetch` | `url`, `prompt` | `web-fetch.ts` |
| Codex | `Bash` | `command`: **string**, el comando crudo del modelo; la shell va aparte y no llega a `tool_input` | codex-rs `core/src/tools/handlers/unified_exec/exec_command.rs` (`ExecCommandArgs.cmd: String`), learn.chatgpt.com/docs/hooks |

- **Qwen:** `docs/users/features/hooks.md` confirma que el hook recibe el nombre interno (`run_shell_command`, `grep_search`…). Los nombres de Claude solo sirven como alias exacto en el matcher.
- **Codex:** no envuelve el comando (`bash -lc`/`powershell -Command`) ni lo manda como lista. Por eso en 03 no hay nada que desenvolver, y su shell sigue siendo `Unknown` en Windows.

**Sin confirmar (quedan fuera de 05 y 06, solo skill):**
- **Qoder CLI:** usa nombres tipo Claude (`Grep`, `Glob`) en los matchers, pero no hay esquema de sus campos. La página del IDE se contradice sobre si `tool_name` trae el nombre nativo o el de Claude. Tampoco documenta su web.
- **Devin:** `grep`, `glob` y `webfetch` existen, pero sin campos documentados. No hay listado ni búsqueda web. `exec` trae `shell_id` (una sesión), no el tipo de shell.
  - Los hooks que carga de `~/.claude/settings.json` (por defecto) reciben nombres de Devin (`exec`): el matcher de Claude (`Bash|…`) no coincide con `exec`, así que no hay doble reescritura. Lo tapa el hook propio de Devin.


Docs: none (los formatos los consumen 05 y 06, que actualizan hook.md).
