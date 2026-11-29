# 04 · MCP externos como fuente

Execution: medium | review: el `env` de los servidores nunca se escribe en disco, en logs ni en la salida

**Prerrequisitos:** 01 (`Source`, `Origin::Mcp`) y 02 (`sources.db` para la salud y `sources.toml`).

**Resultado:** `unicorn search "x" --mcp jira` arranca el servidor configurado, usa su herramienta de búsqueda y devuelve resultados rankeados. Si el servidor no se puede usar, se informa y queda desactivado.

## Decisiones
- `rmcp` suma las features `client` + `transport-child-process`. Solo stdio: las entradas con `url` (remotas) se listan como no disponibles.
- Origen de las definiciones, con la prioridad: `.unicorn/sources.toml` > `~/.unicorn/sources.toml` > config de los clientes, leída en tiempo de ejecución (Claude Code `~/.claude.json` y perfiles, Codex `config.toml`, Cursor, VS Code/Copilot, OpenCode, Gemini, Qwen y Antigravity; las rutas salen de `installer/mcpconfig.go`). Se excluye la entrada `unicorn`.
- `command`, `args` y `env` se pasan tal cual al proceso hijo. Unicorn no pide tokens ni inicia logins.
- Mapeo general: búsqueda = la primera herramienta cuyo nombre contiene `search` (o `query`/`find`) y tiene un parámetro string requerido; lectura = `get`/`read`/`fetch` con un parámetro de id/url. Del resultado (JSON en `structuredContent` o texto JSON) se toman los arrays de objetos, y de cada objeto title/name/summary/key, id/key/number, url/html_url/link y description/body/snippet. Si es texto plano, cada bloque es un candidato. `sources.toml` puede fijar herramientas, parámetros y campos.
- Salud: si falla al arrancar, el `initialize` falla o se pide autenticación, queda `disabled`; con 3 timeouts seguidos, también. El estado se resetea con `--refresh` o cuando cambia la definición.

## Tareas
- [ ] Descubrimiento de servidores (clientes + `sources.toml`) con un nombre estable por servidor.
- [ ] `McpSource`: spawn, initialize, list_tools, mapeo, call_tool y timeout, con el proceso hijo cerrado al terminar.
- [ ] Un servidor MCP falso por stdio (binario de test con rmcp server) con variantes: resultados JSON, texto, error de auth y cuelgue.

**Hecho (2026-11-29).** Executed: executor; corrections: 0.
- Evidencia: fmt, clippy (con y sin `--no-default-features`) y `cargo test --workspace` en verde (core 194, `tests/mcp_source.rs` 10, CLI `mcp_source.rs` 3). Los tests usan el servidor falso `crates/fake-mcp` (variantes json, text, auth y hang).
- Review del `env`: los motivos que se guardan pasan por `McpSource::safe` (redacción de los valores del `env`). El hash de salud usa los nombres de las variables. Un test comprueba que el secreto no aparece en `sources.db`, en la salida compact ni en el JSON.
- Módulos: `sources/mcp/{mod, client, discover, mapping}.rs`. `ClientEnv` (home y variables) es inyectable. Las claves de salud son `mcp:<nombre>`. `McpMapping` suma `read_tool` y `read_param`. Nuevo `Candidate::external`.
- Orden de descubrimiento: Claude Code (`.mcp.json` y luego perfiles, proyecto antes que global) > Codex > Cursor > Copilot > OpenCode > Gemini > Qwen > Antigravity. Las entradas `sources.toml` ganan; las remotas quedan "remoto: solo stdio".
- Límites conocidos: el proceso se lanza en cada consulta (el arranque en frío vía `npx` puede pasar los 5 s; se ajusta con `limits.timeout_s`); en Windows los nietos pueden sobrevivir al cierre; solo se probó con el servidor falso.

Docs: fuentes.md — MCP stdio leído de las configs de los clientes (orden fijo) con `sources.toml` como prioridad; el `env` se pasa en memoria y se redacta en los errores; la salud por `mcp:<nombre>` desactiva por auth o arranque, o tras 3 timeouts.

## Aceptación
- Con el servidor falso: `--mcp fake` da candidatos `mcp:fake:<id>`; la variante con auth da `✗ requiere autenticación` y en la siguiente llamada ya no aparece como disponible.
- Un test comprueba que el valor de `env` del servidor falso no aparece en `sources.db` ni en la salida.
