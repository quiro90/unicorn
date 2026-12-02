# 07 Skill, MCP, instalador y docs

**Estado:** done.

**Resultado:** la IA aprende la superficie nueva con un texto corto, igual en la skill y en el MCP, y el instalador deja todo configurado.

## Contrato

- **Sin retrocompatibilidad** (ver [Reglas](spec.md#reglas-para-quien-implemente-leer-antes-de-empezar)): se borra y se reescribe; nada de alias, migraciones ni código legacy.

- **Skill** (`installer/payload/SKILL.md`), en inglés, corta. Base acordada (se ajusta al terminar los pasos 03–06, con los flags reales):

  ```text
  Search by putting `unicorn` in front of the usual tools: `unicorn <command> ... [--words "..."] [--weight "..."]`.
  Unicorn runs the real tool with your arguments, then sorts the results by relevance and adds the code around the best ones.

  Code and files (same syntax and flags as always):
    unicorn rg ... · unicorn grep ... · unicorn find ... · unicorn ls ...
    unicorn cat ... · head ... · tail ... · sed -n 'A,Bp' FILE   (read-only)
    PowerShell: unicorn Select-String ... · Get-ChildItem ... · Get-Content ...
    Also: FILE:A-B (a range) and FILE#name (a whole definition by name).

  Web:
    unicorn web "query"            search; the best pages come already summarized
    unicorn web SOURCE "query"     github, stackoverflow, wikipedia, crates, npm, pypi, arxiv, hackernews, ddg
    unicorn web URL ["question"]   only the parts of the page that answer
    unicorn curl ... · unicorn iwr ...   pages come back as `web URL`; downloads are saved and confirmed

  Results come sorted by relevance: the first ones with content, the rest in the tool's own format.
  The last line says what was left out and how to narrow it.

  **Important**
  --words "..."   the key words of what you look for; Unicorn adds synonyms and ranks with them.
                  Alone (no pattern), Unicorn builds the search from them.
  --weight "..."  more weight to expected words or folders (src/, decode). If unsure, don't use it.
  --words and --weight are not case sensitive (accents don't matter either), and are removed
  before running the tool.
  STATUS: weak or empty means it was not found. After 2 empty or 3 weak results, stop and answer with what you have.
  ```

- **MCP:** una sola herramienta `unicorn` con un parámetro `command` (la línea, por ejemplo `rg -i decode src/ --words "batch"`). Su descripción es el mismo texto de la skill. Se eliminan las herramientas actuales (`search`, `read`, `map`, `status`, `index`, `def`, `refs`).
- **Bloque opcional para `AGENTS.md`:** el mismo texto.
- **Instalador:** skill y MCP nuevos; `unicorn.toml` en lugar de `sources.toml`; `unicorn admin index` donde hoy llama a `index`.
- **Docs:** `cli.md` reescrito con la superficie nueva; README y README.ES con los ejemplos nuevos; índice actualizado.
- **Versión 0.2.1** en los `Cargo.toml` y en el instalador.

## Tareas

- [x] Skill final con la lista de comandos de los pasos 03–05.
- [x] MCP con una herramienta y la misma descripción; tests de `tests/mcp.rs` adaptados.
- [x] Instalador: payload y configuración nuevos, sin pasos para versiones anteriores; `go test`.
- [x] Docs y README.
- [x] Versión 0.2.1.

## Aceptación

- La skill y la descripción del MCP mencionan exactamente los comandos y flags que existen.
- Un test comprueba que cada comando nombrado en la skill está en la lista blanca.
