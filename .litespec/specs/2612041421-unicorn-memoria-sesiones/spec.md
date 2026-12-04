# Unicorn · Memoria de sesiones (borrador)

Estado: **borrador** (2026-12-04). Nada se implementa hasta cerrar la [memoria de archivos](../../archived/2612041420-unicorn-memoria-archivos/spec.md) y pasar la puerta del paso 00. Modelo y proveedores **sin elegir** (pendiente por licencias).

## Idea

Que un agente nuevo, u otro agente en el mismo proyecto, pueda retomar lo que se habló en sesiones anteriores: objetivos, propuestas con su estado (propuesta, aceptada, descartada, abierta), tareas y archivos, con fecha y fuente. Unicorn **no interpreta en caliente**: un proceso en segundo plano con un LLM chico arma fichas y temas, y en caliente solo se busca y se presenta como sugerencia.

## Lo decidido en la charla del 2026-12-04

- **Hace falta un LLM generativo.** Blink da vectores, no puede escribir una ficha. Detectar decisiones con reglas ("dale", "perfecto") se descartó: lo que dice el usuario es ambiguo y puede dejar algo a medio cerrar o darlo vuelta.
- **El LLM corre solo en segundo plano**, nunca en el camino de una consulta. Se actualiza "Sin LLM propios" en `AGENTS.md` y en los docs cuando se implemente.
- **Proveedores, uno a la vez y con orden de respaldo:** local por un servidor que el usuario ya tenga (Ollama, LM Studio; Unicorn no descarga modelos) o de terceros con clave (OpenRouter, NVIDIA, Groq, Ollama Cloud…). Casi todos aceptan chat compatible con OpenAI y salida con esquema JSON: un solo cliente, clave en el almacén seguro.
- **De terceros = se envían conversaciones.** Apagado por defecto, aviso claro en el Manager, desactivable por proyecto y censura de secretos antes de enviar.
- **Blink** agrupa fichas en temas (vectores + etiquetas). Sin otro modelo de embeddings.
- Base aparte: `~/.unicorn/memory/sessions.db`. Presupuesto propio (1 GB por defecto como referencia), separado del de relaciones.

## Flujo del daemon (lento, siempre en segundo plano)

1. **Leer:** encontrar los historiales de los agentes activos (Claude Code y Codex primero), con hash y offset por archivo, como en la memoria de archivos. Hay que leer antes de que el agente borre: Claude Code borra a los 30 días.
2. **Ficha por sesión (LLM):** solo texto del usuario y respuestas finales de la IA, nunca resultados de herramientas ni páginas web (privacidad, y que no se cuelen instrucciones). Si la sesión tiene un resumen de compactación, se usa ese. Salida con esquema fijo: objetivos, propuestas con estado, tareas, archivos y etiquetas, cada uno con la fuente (sesión, agente, fecha).
3. **Tema (Blink):** asignar la ficha a uno o más temas existentes, o crear uno.
4. **Integrar (LLM):** tema actual + ficha nueva, ambos con fecha → tema actualizado, con lo reemplazado marcado. Se graba solo al terminar, en una transacción por tema.
5. Las sugerencias que inyectó Unicorn no entran al resumen (evita bucles).

## Cuándo habla (en caliente, sin LLM)

- **A pedido:** `unicorn recall "tema"`. La skill le dice a la IA que lo use cuando el usuario habla de sesiones anteriores; la IA entiende el pedido en cualquier idioma, sin listas de frases.
- **Al iniciar sesión:** como mucho una línea si hubo una sesión reciente en el proyecto (`hint: last session here (fecha): …; run unicorn recall for details`).
- **Formato de sugerencia, nunca de verdad:** `hint (2026-10-10, user said): …`, con fuente, para que la IA pueda preguntar o verificar.
- Antirruido: umbral alto, sin repetir en la misma sesión, y que las recuperaciones automáticas no suban la importancia.

## Pasos tentativos

| ID | Resultado | Estado |
|---|---|---|
| 00 | **Puerta:** 10 sesiones reales del usuario, 2 o 3 modelos (uno local y uno de terceros), fichas calificadas a mano. Si no separan bien lo descartado de lo elegido, la memoria de sesiones no sigue | draft |
| 01 | Lectores (los de la memoria de archivos, ampliados a texto) y censura de secretos | draft |
| 02 | Cliente de proveedores, claves y orden de respaldo | draft |
| 03 | Fichas, temas e integración en el daemon | draft |
| 04 | `recall`, línea de inicio de sesión y skill | draft |
| 05 | Manager: tarjeta Memoria de sesiones, proveedores, presupuesto, borrar | draft |
| 06 | Medición y docs | draft |

## Abiertos

- Qué modelo y qué licencia.
- Formato y retención real de Cursor, Antigravity, Gemini CLI y opencode.
- Si se guardan extractos de la historia original antes de que el agente la borre, y cuánto.
- Contradicciones entre temas: por ahora se muestran las dos versiones con fecha.
