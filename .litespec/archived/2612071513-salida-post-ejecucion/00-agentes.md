# 00 · Evento post-ejecución de cada agente

Requiere: —

## Resultado

Una tabla confirmada en la documentación o el código de cada agente, con la decisión de cuáles entran en este cambio.

## Qué confirmar por agente

- Nombre del evento y matcher para la shell (`Bash`, `PowerShell`, `run_shell_command`, `exec`…).
- Campos de entrada: dónde viene la salida (`tool_response`, `tool_output`, `output`), si trae stdout y stderr por separado, el código de salida y `transcript_path` (lo usa el paso 03).
- Campo de salida que **reemplaza** el resultado y la forma exacta que espera (objeto o texto).
- Límites: tamaño máximo de la respuesta del hook y timeout.

| Agente | Fuente primaria a revisar |
|---|---|
| Claude Code | code.claude.com/docs/en/hooks (`PostToolUse`, `updatedToolOutput`); forma de la salida de `PowerShell`, además de `Bash` |
| Copilot CLI | docs.github.com/en/copilot/reference/hooks-reference (`postToolUse`, `modifiedResult`) |
| OpenCode | opencode.ai/docs/plugins (`tool.execute.after` v1 y la API v2); cómo se instala un plugin a nivel usuario |
| Gemini CLI | geminicli.com/docs/hooks/reference (`AfterTool`: `decision: "deny"` + `reason` frente a `tailToolCallRequest`) |
| Codex | codex `PostToolUse` y el estado de openai/codex#63283 y #63369 |
| Qwen Code | docs de hooks y el estado de QwenLM/qwen-code#18217 |
| Cursor | cursor.com/docs/hooks (`postToolUse`, `afterShellExecution`) |
| Qoder, Devin Local | sus docs de hooks, si existen |

## Criterio de entrada

- **Entra:** el agente reemplaza la salida de su herramienta de shell con un campo documentado.
- **Entra con cuidado (Gemini):** solo si el reemplazo indirecto no se muestra a la IA como un error o una negación. Si se muestra así, queda afuera.
- **Queda afuera:** solo `additionalContext` (suma tokens). Se anota para revisar cuando el agente agregue el reemplazo.
- **Cliente nuevo en el Manager (Copilot CLI, OpenCode):** se agrega solo si entra y su instalación a nivel usuario está documentada; si no, se anota y no se agrega.

## Hecho (2026-12-07)

| Agente | Confirmado | Fuente |
|---|---|---|
| Claude Code | `PostToolUse` recibe `tool_input` y `tool_response` (`Bash`: `stdout`, `stderr`, `interrupted`, `isImage`; si falló, el texto del error). `updatedToolOutput` reemplaza el resultado; con otra forma, la IA recibe la original | code.claude.com/docs/en/hooks (PostToolUse input y decision control) |
| Copilot CLI | `postToolUse` con `cwd`, `toolName` (`bash`, `powershell`), `toolArgs` (texto JSON con `command`) y `toolResult` (`resultType`, `textResultForLlm`). `modifiedResult` vale en hooks de archivo. Archivos de usuario: `~/.copilot/hooks/*.json` (o `$COPILOT_HOME/hooks/`), `{"version": 1, "hooks": {...}}`. Handlers: `type`, `command` (bash y PowerShell), `matcher` (regex sobre `toolName`), `timeoutSec` | docs.github.com/en/copilot/reference/hooks-reference; tutorials/copilot-cli-hooks |
| Gemini CLI | `AfterTool` con `decision: "deny"`: el resultado pasa a `Tool result blocked: <reason>` con `error.type = EXECUTION_FAILED`. La IA lo ve como un error, así que **queda afuera** | gemini-cli `packages/core/src/core/coreToolHookTriggers.ts` (main) |
| OpenCode | `tool.execute.after` muta `output.output` en v1; la v2 lo quitó | opencode.ai/docs/plugins; guía de migración v1→v2 |
| Codex, Qwen, Cursor | Solo `additionalContext` o bloquear | openai/codex#63283 y #63369; QwenLM/qwen-code#18217; cursor.com/docs/hooks |

No se capturó un evento real de ningún agente: los fixtures se armaron según la documentación (la prueba manual queda pendiente).

## Aceptación

- La tabla del spec queda confirmada, con fuente por fila, y cada agente queda marcado como «entra» o «afuera».

Docs: none (lo usan 05 y 06).
