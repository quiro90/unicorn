# unicorn-hooks

**Estado:** done, archivado (2026-12-03, usuario: "este spec archivalo, luego itero si hay problemas"). Falta la prueba a mano en los clientes. Versión: **0.3.0** (se quita `unicorn mcp`).

Autorización: usuario, 2026-12-03 ("hagamos un litespec con estos cambios"). Implementación: usuario, 2026-12-03 ("Sí, empezá", pasos 00 y 01; "si hace todo", 02 a 06). Commit: no (lo hace el usuario).

## Objetivo

Que el agente use unicorn **sin tener que decidirlo**, y simplificar lo que se instala:

1. **Hook donde el agente lo permite:** antes de ejecutar `rg`, `cat`, `Select-String`…, el agente le pregunta a `unicorn hook` y este le devuelve el comando con `unicorn` delante. Al empezar cada sesión, otro hook agrega la guía corta al contexto.
2. **Skill donde no hay hook:** corta y con un encabezado que ordena usar unicorn, porque es lo único que la IA lee siempre.
3. **Sin MCP:** no suma frente a la skill (cuesta unos 650 tokens fijos frente a 50, deja un proceso corriendo y obliga a la IA a cambiar de herramienta) y todos los clientes tienen terminal.
4. **El instalador ya no pregunta "skill / MCP":** según el cliente elegido, pone el hook (si lo soporta) o la skill.
5. **`unicorn stats`** directo, y la ventana en el idioma correcto.

## Acuerdo (usuario, 2026-12-03)

- **Hook o skill, automático por cliente.** Con hook, no se instala la skill: la guía llega por el hook de inicio de sesión.
- **MCP fuera por completo:** subcomando, dependencias (`rmcp`, `tokio`), tests, instalador y docs. Solo volvería si aparece un agente sin hook **y** sin terminal; hoy no hay ninguno. Menos opciones en la instalación.
- **Sin compatibilidad ni legado, limpio desde cero:** nada lee ni limpia el formato viejo (entradas MCP, `kind: mcp` del registro). El usuario borra su configuración anterior a mano. La desinstalación solo limpia lo que instala esta versión.
- **Hook y skill pueden convivir** (usuario, 2026-12-03): si una carpeta de skills la comparten varios clientes (por ejemplo `.agents/skills` de Codex, Antigravity y Zed) o se mezclan alcance global y de proyecto, un cliente con hook puede ver también la skill. No es un error y no se evita. Por eso la skill debe ser muy breve y el hook lo más práctico posible: si se juntan, se suman pocas líneas y el comando nunca queda con `unicorn unicorn`.
- **La skill es un solo texto** (`skills/unicorn/SKILL.md`): es la skill de los clientes sin hook y la guía que inyecta el hook de inicio. Se acorta y su `description` pasa a ser una orden.
- **`unicorn stats [ruta] [--all]`:** sin argumentos es el total de todos los proyectos (como `admin stats --all`); con ruta, ese proyecto; `--all` es lo mismo que sin nada. **No borra:** el borrado sigue solo en `unicorn admin stats --reset`. `admin stats` queda igual.
- **Idioma de la ventana:** sin `[ui] language`, se usa el idioma del sistema (`es*` → español; si no, inglés) en vez de inglés fijo.
- Comentarios en español, como el resto del repo. Sin dependencias nuevas en Rust.

## Hooks: qué se sabe (investigación 2026-12-03)

Fuentes en el paso 00. Formato "Claude" = `hookSpecificOutput` con `permissionDecision` y `updatedInput`.

| Cliente | Reescribe el comando | Formato | Primera versión |
|---|---|---|---|
| Claude Code | sí | Claude | hook |
| Codex | sí | casi Claude (`~/.codex/hooks.json`; hay que aprobarlo con `/hooks`) | hook |
| Qwen Code | sí | Claude (`~/.qwen/settings.json`) | hook |
| Qoder CLI | sí | Claude (`~/.qoder/settings.json`) | hook |
| Devin Local | sí | Claude (`~/.config/devin/config.json`; también lee `.claude/settings.json`) | hook |
| GitHub Copilot | no confirmado (paso 00: documentación contradictoria, y un error bloquea la herramienta) | propio (`~/.copilot/hooks/`) | skill |
| Gemini CLI | sí | `hookSpecificOutput.tool_input` | hook |
| Cursor, Antigravity | solo permitir o negar | propio | skill (por ahora) |
| OpenCode | sí, pero con un plugin JS | plugin | skill (por ahora) |
| Cline, Zed, ADE, MiniMax Code | no, o sin documentación | — | skill |

Un cliente cuyo formato no se confirme en el paso 00 queda con skill. Agregar uno después es una fila de la tabla del instalador y, si su formato es nuevo, una variante en `unicorn hook`.

## Continuidad

- `remove`: `crates/unicorn-cli/src/mcp.rs`, el subcomando `mcp`, `rmcp` y `tokio` del CLI; en el instalador, `mcpconfig.go`, `mcp_toml.go`, sus tests, `--components`, la pregunta "Skill / MCP" y `kindMCP`.
- `replace`: `mcp_json.go` → fusión JSON genérica para los archivos de hooks (la misma fusión mínima por posición, con `.bak-unicorn`).
- `add`: `unicorn hook` (CLI), `unicorn stats` (CLI), `hooks.go` en el instalador, `kindHook` en el registro.
- `extend`: `config.rs` (idioma del sistema para `[ui]`), `SKILL.md`, `run::guide()` (sigue siendo la fuente del texto), docs.
- `preserve`: la superficie de búsqueda (`unicorn rg …`) y su salida byte a byte, `admin index|status|eval|stats`, `stats.json`, el bloque opcional de `AGENTS.md`.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Formatos de hook por cliente](00-formatos.md) | none | done |
| [01 `unicorn stats` e idioma](01-stats.md) | none | done |
| [02 Quitar el MCP (Rust)](02-sin-mcp.md) | none | done |
| [03 Skill corta y en tono de orden](03-skill.md) | none | done |
| [04 `unicorn hook`](04-hook.md) | 00, 02, 03 | done |
| [05 Instalador: hook o skill](05-instalador.md) | 00, 04 | done |
| [06 Verificación y docs](06-verificacion-docs.md) | 01–05 | done (falta la prueba a mano en los clientes) |

01, 02 y 03 no se tocan entre sí.

## Verificación global

- `cargo fmt --all --check`.
- `cargo clippy --workspace --all-targets -- -D warnings`, también con `--no-default-features`.
- `cargo test --workspace`, también con `--no-default-features`.
- `go vet ./...` y `go test ./...` en `installer/`.
- Prueba a mano en Windows: Claude Code y Codex con el hook instalado; un `rg` del agente sale con el formato de unicorn.
- El aviso del linker "Creando biblioteca unicorn.lib" es previo y se ignora.

## Resultado de la verificación global (2026-12-03)

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` con y sin `--no-default-features`: en verde.
- `cargo test --workspace`: 260 del núcleo, 14 web, 17 + 7 del CLI; con `--no-default-features`: 217 + 17 + 7. En verde.
- `go vet ./...` y `go test ./...` en `installer/`: en verde.
- Prueba a mano del binario (`unicorn hook`, `unicorn stats`): ver paso 04. Falta la prueba en los clientes reales (paso 06).