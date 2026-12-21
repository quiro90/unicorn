# 00 — Formatos de Pi

Leídos en `earendil-works/pi`, rama `main`, el 2026-12-08 (`packages/coding-agent/src/core/`).

## Herramientas (`tools/*.ts`)

| Pi | `input` | Evento al estilo Claude que arma la extensión |
|---|---|---|
| `bash` | `command`, `timeout?` | `Bash` (en Windows es Git Bash: `docs/windows.md`) |
| `powershell` | igual que `bash` (`PowerShellToolDetails = BashToolDetails`) | `PowerShell` |
| `grep` | `pattern`, `path?`, `glob?`, `ignoreCase?`, `literal?`, `context?`, `limit?` | `Grep` (mismos `pattern`, `path`, `glob`) |
| `find` | `pattern` (glob), `path?`, `limit?` | `Glob` (`pattern`, `path`) |
| `ls` | `path?`, `limit?` | `list_directory` de Qwen (`path`) |

`grep`, `find` y `ls` vienen apagadas; si la persona las prende, se niegan con el comando de Unicorn igual que en Claude y Qwen.

## Resultado de `bash` y `powershell` (`tools/bash.ts`)

- `content: [{ type: "text", text }]` con la salida ya **cortada** por Pi (`DEFAULT_MAX_LINES`/`DEFAULT_MAX_BYTES`); `details.truncation` y, si cortó, `details.fullOutputPath` con la salida completa.
- `structuredContent.output`: la salida completa hasta `STRUCTURED_OUTPUT_MAX_BYTES`; `exit_code`.
- Código distinto de 0: `isError: true` y el texto termina con `Command exited with code N`. Con error no se achica (como en Claude Code).
- Mapeo: `tool_response.stdout` = `content[0].text`; `persistedOutputPath` = `details.fullOutputPath` si existe (Unicorn lee el archivo, como el de Claude Code).

## Eventos (`extensions/types.ts`, `docs/extensions.md`)

- `ExtensionContext.cwd` y `ctx.signal` (Esc).
- `tool_call`: `event.toolName`, `event.input` mutable, devuelve `{ block, reason }`.
- `tool_result`: `toolName`, `input`, `content`, `details`, `structuredContent?`, `isError`; devolver `content` sin `structuredContent` descarta el estructurado (ya no coincide).
- `before_agent_start`: `messageType` `"user"` o `"custom"`; devolver el mismo `systemPrompt + guía` en cada corrida es estable (el texto no cambia). Corre también en corridas `custom`; agregar la guía ahí es igual de válido.
- Carga con jiti: `import { spawn } from "node:child_process"` funciona sin compilar; la extensión no importa nada de Pi (sin tipos), así no depende de su versión.
- Pi no expone un transcript compatible con el de Claude Code: la extensión no manda `transcript_path` (el achique sin pedido del usuario ordena sin tema, ver `hook.md`).
