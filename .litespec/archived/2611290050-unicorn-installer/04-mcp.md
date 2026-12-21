# 04 — Registro del MCP por cliente

Estado: done (verificado solo por compilación; tests escritos sin ejecutar, por decisión del usuario) · Prerrequisitos: 01
Execution: medium | review: la fusión preserva el resto del archivo de configuración de cada cliente

## Resultado

Con `Plan.MCP` activo, el instalador registra el servidor `unicorn` en cada cliente elegido que soporte MCP. El comando es la ruta absoluta de `~/.unicorn/bin/unicorn[.exe]` con el argumento `mcp`. Se escribe en el archivo de proyecto o de usuario, según el alcance elegido. Los clientes sin MCP documentado se informan y se omiten.

## Diseño

- **Tabla de clientes:** para cada uno de los 14, el archivo de proyecto, el archivo de usuario, el formato (JSON o TOML) y la clave raíz. Las rutas se verifican con la documentación oficial al implementar. Las que no se puedan confirmar se marcan como no soportadas; no se adivinan. Ejemplos que hay que confirmar:

  | Cliente | Proyecto | Usuario |
  |---|---|---|
  | Claude Code | `.mcp.json` (`mcpServers`) | `~/.claude.json` (`mcpServers`) |
  | Codex | — | `~/.codex/config.toml` (`[mcp_servers.unicorn]`) |
  | GitHub Copilot en VS Code | `.vscode/mcp.json` (`servers`) | `mcp.json` de usuario de VS Code |
  | Cursor | `.cursor/mcp.json` | `~/.cursor/mcp.json` |
  | OpenCode | `opencode.json` (`mcp`) | — |
  | Gemini CLI | `.gemini/settings.json` (`mcpServers`) | — |

  Si un cliente solo tiene config de usuario y se eligió alcance de proyecto, se usa la de usuario y se avisa.
- **Fusión:**
  - **JSON:** se lee el archivo, se agrega o reemplaza solo la clave `unicorn` bajo la raíz que corresponda y se conservan las demás claves y su orden.
    - Con `encoding/json` normal el orden se pierde. Se usa un parser que lo conserve, o una edición mínima.
    - Si el archivo tiene comentarios (JSONC) y no se puede preservar, no se toca y se muestra la entrada para agregarla a mano.
  - **TOML (Codex):** se reemplaza o se agrega solo la tabla `[mcp_servers.unicorn]`, como texto, sin reformatear el resto.
  - Antes de escribir se crea un respaldo `<archivo>.bak-unicorn`. Si el archivo no existía, se crea con la entrada mínima.
- **Rutas:** absolutas, con `/`. En Windows, comillas o escapes según el formato.
- **Reinstalación:** se actualiza la entrada `unicorn` existente; nunca queda duplicada.

## Tareas

- [x] Tabla de clientes, con las rutas verificadas y las fuentes citadas en este paso.
- [x] Fusión de JSON y de TOML con respaldo.
- [x] Tests:
  - archivo inexistente: se crea;
  - archivo con otro servidor: se conserva, byte a byte en lo que no es `unicorn`;
  - reinstalación sin duplicar;
  - JSONC sin soporte: no se toca y se muestra la instrucción manual;
  - TOML de Codex con otras tablas, que se conservan.

## Aceptación

- `go test ./...`.
- Ejemplo: un `.mcp.json` con `{"mcpServers":{"otro":{"command":"x"}}}` queda con `otro` intacto y con `unicorn` agregado.

## Continuación

Implementado en `installer/` (2026-11-28). Verificación acordada: solo compilación y análisis estático; los tests se escribieron pero **no se ejecutaron**.

- `gofmt -l .`: sin diferencias. `go build ./...`: el único error es de otro paso en curso (`install.go:35`: `installSkills` ahora pide `environment`, cambio del paso 03); `mcpconfig.go`, `mcp_json.go`, `mcp_toml.go` y `mcpconfig_test.go` no dan errores propios. Como `go vet` se detiene por ese error, el vet completo queda pendiente hasta que el padre cablee el paso 03.
- Pendiente: `go test ./...` y el ejemplo de aceptación.

Archivos: `mcpconfig.go` (tabla `mcpSpecs` por nombre de cliente, flujo, respaldo, aviso manual), `mcp_json.go` (edición mínima de JSON), `mcp_toml.go` (edición como texto de `[mcp_servers.unicorn]`), `mcpconfig_test.go`.

Diseño:
- JSON: si el archivo es JSON válido (`json.Valid`) se ubican por posición los miembros de la ruta y solo se reemplaza el valor de `unicorn` o se inserta un miembro nuevo, con la sangría, el fin de línea y el estilo (compacto o multilínea) del archivo; el resto queda byte a byte. Si no es válido (comentarios, JSONC, comas finales), si la raíz no es objeto o si un tramo de la ruta no es objeto, devuelve `errUnmergeable`: no se toca el archivo y se muestra la entrada para agregar a mano.
- TOML: se quita la tabla `[mcp_servers.unicorn]` y sus subtablas y se deja la nueva en su lugar (o al final); se valida con go-toml/v2 antes y después, y si el resultado no es válido se trata como no fusionable.
- Respaldo `<archivo>.bak-unicorn` solo si el archivo existía y cambia; si ya tenía exactamente la entrada no se escribe nada. Escritura atómica (`writeAtomic`), permisos del archivo conservados.
- Comando: ruta absoluta con `/` y `args = ["mcp"]`.

Tabla de clientes (fuentes: Claude Code `code.claude.com/docs/en/mcp`; Codex `learn.chatgpt.com/docs/extend/mcp` (ex developers.openai.com/codex/mcp); VS Code `code.visualstudio.com/docs/agents/reference/mcp-configuration`; Cursor `cursor.com/docs/context/mcp`; OpenCode `opencode.ai/docs/mcp-servers` y `/docs/config`; Gemini CLI `geminicli.com/docs/tools/mcp-server`; Qwen Code `qwenlm.github.io/qwen-code-docs/en/users/features/mcp`; Antigravity `antigravity.google/docs/mcp`):

| Cliente | Proyecto | Usuario | Raíz |
|---|---|---|---|
| Claude Code | `.mcp.json` | `~/.claude.json` | `mcpServers` |
| Codex | `.codex/config.toml` (solo proyectos de confianza) | `~/.codex/config.toml` | `[mcp_servers.unicorn]` |
| GitHub Copilot | `.vscode/mcp.json` | — (ruta por SO no confirmada) | `servers`, `type: stdio` |
| Cursor | `.cursor/mcp.json` | `~/.cursor/mcp.json` | `mcpServers`, `type: stdio` |
| OpenCode | `opencode.json` | `~/.config/opencode/opencode.json` | `mcp.servers`, `type: local`, `command: [bin, "mcp"]` |
| Gemini CLI | `.gemini/settings.json` | `~/.gemini/settings.json` | `mcpServers` |
| Qwen Code | `.qwen/settings.json` | `~/.qwen/settings.json` | `mcpServers` |
| Antigravity | `.agents/mcp_config.json` | `~/.gemini/config/mcp_config.json` | `mcpServers` |

Sin MCP confirmado (solo skill, con aviso): Qoder CLI (la documentación no respondió), Cline (solo la ruta del CLI `~/.cline/data/settings/cline_mcp_settings.json`; la del IDE depende del SO y no hay archivo de proyecto), Devin Local, ADE, MiniMax Code (sin documentación hallada), Zed (la página no da la ruta de `settings.json`, que además suele tener comentarios).

Desvíos y puntos a vigilar:
- Falta el home del usuario en la firma. `installMCP(plan, binPath, ui)` lo obtiene con `os.UserHomeDir()`; los tests usan `installMCPAt(plan, binPath, userHome, ui)`. El padre puede cablear `installMCPAt(plan, binPath, env.userHome, ui)` desde `install.go` y dejar `installMCP` solo si hace falta.
- La tabla vive en `mcpSpecs` (mapa por nombre), no en `Client.MCP`/`MCPTarget` de `clients.go`; el padre puede plegarla ahí.
- Copilot: la documentación de VS Code marca `.vscode/mcp.json` como del arnés local heredado y menciona `.mcp.json` / `~/.copilot/mcp-config.json` (clave `mcpServers`) para configuraciones nuevas; esas rutas no se adoptaron porque el formato de entrada no quedó confirmado.
- OpenCode: la documentación actual usa `mcp.servers`; una versión anterior usaba `mcp.<nombre>`, y la config puede dejar de validar en versiones viejas.
- `~/.claude.json` lo reescribe Claude Code mientras corre; se edita igual con respaldo.
- Los archivos `.jsonc` (por ejemplo `opencode.jsonc`) no se contemplan: se usa `opencode.json`.

- Integración (principal):
  - `installMCP(plan, binPath, userHome, ui)` recibe `env.userHome` desde `install.go`. Eliminé el wrapper que usaba `os.UserHomeDir()`.
  - Eliminé `MCPTarget` y `Client.MCP`, que no se usaban; la tabla queda en `mcpSpecs`.
- Riesgos que hay que vigilar en la prueba real:
  - Claude Code con alcance de usuario edita `~/.claude.json`, que el propio cliente reescribe mientras corre. Si se usa `CLAUDE_CONFIG_DIR`, la ruta puede ser otra.
  - Copilot queda solo con `.vscode/mcp.json`.

Executed: executor-then-principal; corrections: 0.
Docs: instalador — fusión mínima de JSON por posición (o TOML como texto en Codex), con respaldo `.bak-unicorn`; JSONC no se toca. Clientes con MCP: Claude Code, Codex, Copilot (VS Code), Cursor, OpenCode, Gemini CLI, Qwen Code y Antigravity.
