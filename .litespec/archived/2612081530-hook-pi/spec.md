# Hook · Pi con una extensión

Estado del cambio: **done** (2026-12-08). Archivo autorizado el 2026-12-08 («si archiva»); la prueba en un Pi instalado queda en los pendientes de [index.md](../../docs/index.md#pendientes-abiertos). Pedido del usuario el 2026-12-08 («Sí, armemos el spec»), después de [agentes-zed-daex-pi](../2612081400-agentes-zed-daex-pi/spec.md), que dejó a Pi solo con la skill. Implementación autorizada el 2026-12-08 («Sí, aplicalo»).

## Objetivo

Que Pi (`earendil-works/pi`, antes `badlogic/pi-mono`) tenga lo mismo que los clientes con hook: las lecturas simples de su terminal pasan por `unicorn`, una salida grande se achica después de correr y la guía llega al empezar. Elegir o desmarcar Pi en el Manager instala o quita la extensión.

Fuera de alcance: herramientas propias de Pi que no son de terminal ni de búsqueda (`edit`, `write`, `codemode`, MCP); Pi no trae web nativa.

## Cómo engancha Pi (documentación, 2026-12-08)

Pi no tiene hooks en JSON: tiene **extensiones** TypeScript que carga con jiti, sin compilar (`packages/coding-agent/docs/extensions.md`).

| Qué | Dónde |
|---|---|
| Carpeta global | `~/.pi/agent/extensions/*.ts`; `PI_CODING_AGENT_DIR` (o `--agent-dir`) mueve `~/.pi/agent`. Las globales no piden confiar en el proyecto. Se leen al arrancar o con `/reload` |
| Antes de una herramienta | `tool_call`: `event.toolName`, `event.input` **mutable** (cambiar `input.command` cambia lo que corre); devolver `{ block: true, reason }` la niega |
| Después | `tool_result`: puede devolver `{ content }` y reemplaza la salida que ve la IA |
| Guía | `before_agent_start`: puede devolver `systemPrompt` (encadenado) o un `message` persistente |
| Herramientas | Por defecto `read`, `bash`, `edit`, `write`; opcionales `powershell` (Windows), `grep`, `find`, `ls`. En Windows `bash` es Git Bash |

## Diseño

- **La extensión es fina y el CLI decide.** La extensión no reescribe nada por su cuenta: arma el evento en el formato de Claude Code (`tool_name` con el nombre de Pi: `bash`, `powershell`, `grep`…, `tool_input`, `cwd`, `tool_response.stdout`), llama a `unicorn hook <evento> --agent pi` por stdin y aplica la respuesta. Así la reescritura, el achique y sus tests siguen en Rust, y la extensión no cambia cuando cambian las reglas.
- **Falla abierta**, como los demás hooks: un error, una salida vacía, un JSON inválido o más de ~5 s sin respuesta dejan la herramienta como estaba. Llamada asíncrona (`child_process.spawn`), sin bloquear el proceso de Pi, y con `ctx.signal` para que Esc la corte.
- **Guía en el system prompt**, no como mensaje: `session-start` se pide una vez por sesión y se agrega igual en cada `before_agent_start`. El texto no cambia entre turnos, así que no rompe la caché del prompt; un `message` quedaría guardado en cada sesión.
- **Archivo propio** `<agent-dir>/extensions/unicorn.ts`, como el `unicorn.json` de Copilot: el Manager lo escribe entero con la ruta del binario, lo reconoce por una marca en la primera línea y al desinstalar lo borra. No hace falta fusionar nada.
- **Aviso:** «Pi: reinicia Pi o usa /reload para cargar la extensión».

## Pasos

| Paso | Qué | Estado |
|---|---|---|
| [00](00-formatos.md) | Confirmar en el código de Pi los campos que faltan | done |
| [01](01-cli.md) | `--agent pi` en `hook.rs` y la identidad del agente | done |
| [02](02-extension.md) | La extensión `unicorn.ts` | done |
| [03](03-manager.md) | El Manager instala, detecta y quita la extensión | done |
| [04](04-docs.md) | Docs y prueba manual | docs done; prueba en Pi real pendiente |

## Sin verificar

- Pi no está instalado en la PC de desarrollo (`~/.pi` no existe): la prueba manual del paso 04 necesita instalarlo (preguntar antes: nombre, origen y tamaño).
