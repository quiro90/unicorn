# 05 · Evento `post-tool` en el hook

Requiere: 00, 02, 04

## Resultado

`unicorn hook post-tool --agent <cliente>` lee el evento, toma la salida de la herramienta de shell, aplica `after` y responde con el formato de reemplazo de ese agente. Si `after` no cambia nada, no imprime nada y sale con 0.

## Respuesta por agente (según lo confirmado en 00)

| Agente | Respuesta |
|---|---|
| Claude Code | `hookSpecificOutput.updatedToolOutput` con la misma forma que la original (`stdout` reemplazado; `stderr`, `interrupted` e `isImage` tal cual) |
| Copilot CLI | `modifiedResult` |
| Gemini CLI | solo si 00 lo dejó entrar |
| OpenCode | no pasa por aquí: el plugin del paso 06 llama a `unicorn hook post-tool --agent opencode` con la salida en stdin y usa la respuesta |

## Decisiones locales

- Solo herramientas de shell (las mismas de `pre-tool`). `Read`, `Grep` y la web nativa no se tocan.
- Si el comando ya empezaba con `unicorn`, no se toca: su salida ya está reducida.
- El evento se parsea una vez (`respond_to`), como hoy. También se anota como evento de memoria si corresponde.

## Tareas

- [ ] Rama `post-tool` en `respond_to` y una función por agente para la respuesta.
- [ ] Tests con los fixtures de 00 (o escritos a mano según la doc): salida grande reemplazada con la forma correcta; salida chica sin respuesta; comando con `unicorn` sin respuesta; agente sin reemplazo sin respuesta.

## Aceptación

- `cargo test -p unicorn-cli hook` pasa.

Docs: pendiente (paso 07).
