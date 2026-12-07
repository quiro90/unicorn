# 00 · Qué salida recibe el hook cuando es grande

Requiere: —

## Resultado

Confirmado, con fuente primaria, qué trae el evento post-ejecución cuando la salida supera el límite del agente.

## Qué confirmar

| Agente | Pregunta | Fuente |
|---|---|---|
| Claude Code | ¿`tool_response.stdout` es la vista previa? ¿Vienen `persistedOutputPath` y `persistedOutputSize`, y dónde (dentro de `tool_response` o arriba)? ¿Qué pasa si el comando falla (corte del medio, sin archivo)? | code.claude.com/docs/en/hooks y tools-reference; anthropics/claude-code#114402 |
| Copilot CLI | ¿`textResultForLlm` llega cortado? ¿Hay un archivo con la salida completa? | docs.github.com/en/copilot/reference/hooks-reference |

Si la documentación no alcanza, el usuario captura un evento real con un hook de prueba que guarde la entrada en un archivo (la IA no instala hooks en el agente del usuario).

## Aceptación

- Tabla con el campo exacto y su fuente; los fixtures de 01 se arman con esa forma.

Docs: none (lo usa 01).
