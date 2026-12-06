# 00 · Prototipo y puerta: elegir modelo con historiales reales

**Por qué primero.** Todo el cambio depende de que un modelo chico, en una PC promedio (16 GB de RAM, GPU modesta o ninguna), distinga decisiones de propuestas, reconozca lo reemplazado y no invente. Eso no se sabe con benchmarks generales: se prueba con conversaciones reales del usuario, que tienen varios temas, divagaciones, correcciones y propuestas descartadas.

**Qué es.** Un prototipo descartable (`unicorn admin sessions-eval`, oculto) que corre el flujo completo sobre historiales reales **sin tocar ninguna base real**: escribe todo en una carpeta de salida (`UNICORN_HOME` temporal o `--out`). Lo que sirva se reutiliza en los pasos 01–04; el resto se borra.

## Descargas (se piden al usuario antes, con nombre, origen y tamaño exactos)

- `llama-server`: release de `ggml-org/llama.cpp` con soporte para Qwen3.5 y Gemma 4 (o el que ya tenga instalado).
- GGUF desde Hugging Face, solo texto (sin `mmproj`): Qwen3.5-2B Q6_K, Qwen3.5-4B Q5_K_M, Gemma 4 E2B Q6_K, Gemma 4 E4B Q5_K_M. Si Google publica una versión de Gemma 4 entrenada para cuantización (QAT), se suma. Total estimado: 12–14 GB.

## Prompt

Corto, general (no solo para código) y en inglés; la respuesta va en el idioma de la conversación. Cada regla de más le cuesta atención a un modelo chico, y cada palabra que escribe cuesta tiempo: escribe unas 20 veces más lento de lo que lee.

```
Extract the knowledge from this conversation between a user and an AI assistant: what was discussed, decided, proposed or left pending, briefly. Keep only the essentials; write names, commands, paths and key numbers exactly, in `backticks`.
Use one # per topic and one short line per idea, saying whether it was decided, proposed, done, discarded or left pending. Skip greetings, digressions and repetition. Use the language of the conversation.

# <topic>
- <idea>

End with: Tags: <general key words of the whole conversation>
If nothing is worth remembering, reply: nothing
```

- **Entrada:** cada mensaje como `user: …` o `ai: …`, sin ids ni fechas: el modelo necesita saber quién habló para reconocer una decisión (la IA propone, el usuario acepta). Las respuestas largas de la IA se acortan con `distill` (ver el spec).
- **Sin turnos en la salida:** cuando la salida llevaba `>` / `>>` o `user:` / `ai:`, el modelo atribuía mal o copiaba los turnos enteros. La salida dice el estado de cada idea, no quién la dijo.
- **Lectura sin LLM:**
  - `#` abre un tema, y Unicorn le agrega `## dd/mm/aa hh:mm` desde el historial.
  - Cada línea es una idea (`-` opcional).
  - `Tags:` / `Etiquetas:` son de todo el bloque.
  - `nothing` / `nada` significa que el bloque no deja nada.
  - Se descartan los ecos de la plantilla (`# <topic>`).
  - Lo que va entre comillas invertidas se controla contra la conversación.
- **Agrupación:** cada nota se suma al tema más parecido (70 % Blink, 30 % tags en común) o abre uno nuevo.

## Tareas

- [x] Lector mínimo de texto (Claude Code y Codex): turnos del usuario y respuestas finales de la IA, sin herramientas ni sugerencias de Unicorn, con censura de secretos. Base del paso 01.
- [x] Bloques: cortar las sesiones elegidas en bloques de hasta ~6.000 palabras.
- [x] Cliente compatible con OpenAI contra `llama-server`, con y sin razonamiento.
- [x] Calibración de modelos y builds (ver abajo).
- [x] Primera versión con operaciones en JSON y citas literales; queda como `--format json` para comparar y se borra cuando cierre la puerta.
- [x] Memoria en Markdown (`extract.rs`, `notes.rs`), con agrupación por tema con Blink y tags.
- [x] Probar marcas de turno en la salida (`>` / `>>`, `user:` / `ai:`): descartadas.
- [x] Líneas con el estado de cada idea, sin marcas de turno.
- [x] Respuestas largas de la IA acortadas con `distill` por defecto (comienzo y cierre siempre); `--no-distill` para comparar.
- Planilla de calificación (`grading.csv`): **reemplazada** (2026-12-06, decisión del usuario) por la revisión de las 15 notas que hizo el agente con el código final, en `bench/dev/sesiones.md`.
- [x] Elegir modelo y cuantización (Q5_K_M; Q4 descartado).

## Datos

Sesiones reales del usuario (unas 10, elegidas con él), que incluyan: varios temas en una sesión, cambios de rumbo, decisiones revertidas, propuestas descartadas, charla sin aportes. Los reportes y la planilla quedan fuera de git (carpeta de salida); en el spec solo se anotan números.

## Calibración (PC del usuario: i7-1355U, 40 GB, Intel Iris Xe)

Con bloques de ~6.000 palabras (~1,9 tokens por palabra en español), llama.cpp b12999.

| Modelo | Build | Resultado |
|---|---|---|
| Qwen3.5-2B Q6_K | CPU y Vulkan | rápido, mala calidad |
| Qwen3.5-4B Q5_K_M | CPU | escribe ~3 tokens/s; 6,3 GB |
| Gemma 4 E4B Q5_K_M | CPU | 8–18 min por bloque |
| **Gemma 4 E2B Q6_K** | **CPU** | lee ~110 y escribe ~5 tokens/s; 2,5–3 GB |
| cualquiera | Vulkan (Iris Xe), lote por defecto (512) | `ErrorDeviceLost` |

**`llama-bench` (2026-12-05), entrada de 4.096 tokens:**

| Modelo | Build | Lee (tokens/s) | Escribe (tokens/s) |
|---|---|---|---|
| Gemma 4 E2B Q6_K | CPU, 4–12 hilos, con o sin `-fa` | 150–197 | 6–9 |
| Gemma 4 E2B Q6_K | Vulkan `-ngl 99 -ub 256` | **500** | 6,5 |
| Gemma 4 E4B Q5_K_M | CPU, 6 hilos | 46 | 4,3 |
| Gemma 4 E4B Q5_K_M | Vulkan `-ngl 99 -ub 256` | 137 | 2,8 |

- En esta PC, la cantidad de hilos casi no cambia nada: la memoria y la temperatura limitan antes que el procesador.
- Vulkan anda estable con lotes chicos (`-ub 256`) y lee unas 3 veces más rápido. Escribir sigue igual o peor.
- `-fa` en Vulkan lee más lento.
- Adaptar el uso de la PC se hace con la prioridad baja del proceso y la placa de video, no con más hilos.

Gemma 4 E2B en CPU, sobre las mismas sesiones:

| Formato | Seg. por bloque (p50 / máx.) | Reducción | Temas | Problemas |
|---|---|---|---|---|
| JSON con operaciones y citas | 119–287 | 68,8× | – | prompt largo y orientado a código; 19 de 22 operaciones aceptadas |
| Markdown con citas `>` | 333 / 588 | 9,3× | 13 | copia mensajes enteros como cita; bloques cortados por el tope de tokens |
| Markdown con `>` / `>>` | 143 / 258 | 31× | 7 | usa `>` como viñeta: 14 líneas de usuario contra 78 de IA; confunde propuesta con decisión |
| `user:` / `ai:` + `distill` (cortada a los 3 bloques) | 86–253 | – | – | `distill` baja la entrada 30–50 %; el modelo copia los turnos enteros en vez de resumir |
| **Líneas con estado, sin turnos + `distill`** | **122 / 189** | **24,5×** | **10** | entrada −36 %; 1 fragmento sin respaldo de 162; a veces marca como «decidido» lo que solo se propuso |
| Igual, con **Qwen3.5-2B** | 123 / 257 | 17,6× | 32 | 3,5 GB; mezcla idiomas y formato (`Propuesto:**`); 2 bloques en `nothing` (uno con contenido); un bloque cortado por el tope; decisiones erradas |
| Igual, con **Gemma 4 E4B Q5_K_M en Vulkan** (`-ngl 99 -ub 64 -fa off -np 1`) | 210 / 330 | 22,6× | 9 | **mejor calidad**: marca decidido, hecho y pendiente, y guarda el porqué; 0 fragmentos sin respaldo de 182; 8,2 GB de RAM (la placa integrada usa la RAM del sistema); escribe en inglés cuando la IA habló en inglés |

**Elección (2026-12-05): Gemma 4 E4B Q5_K_M**, único modelo. Sin Q4, sin Gemma 4 E2B y sin Qwen. E4B excede la puerta en tiempo (3,5 min contra 3) y en RAM (8,2 GB en Vulkan contra 5); se acepta porque corre en segundo plano y solo con lo nuevo. Lo que cambia después de un bloque («propuesto» que luego se decide distinto) lo resuelve el paso 04: una nota nueva del mismo tema reemplaza a la vieja.

## Puerta (con el modelo ganador)

| Criterio | Umbral |
|---|---|
| Decisiones vigentes conservadas | ≥ 90 % |
| Decisión y propuesta bien distinguidas | ≥ 90 % |
| Decisiones reemplazadas reconocibles en el tema | ≥ 80 % |
| Fragmentos entre comillas invertidas que no están en la conversación | ≤ 5 % |
| Bloques sin aporte resueltos con `nothing` | ≥ 80 % |
| Notas asignadas al tema correcto (o tema nuevo cuando corresponde) | ≥ 80 % |
| Respuestas legibles (tras un reintento) | 100 % |
| Reducción de palabras (entrada / guardado) | ≥ 20× |
| Continuidad: un agente nuevo, solo con el `recall` del tema, responde 5 preguntas sobre su estado | ≥ 4 de 5 |
| Tiempo por bloque en la PC del usuario | ≤ 3 min |
| RAM máxima de `llama-server` | ≤ 5 GB |

**Aceptación.** Un modelo local pasa todos los umbrales y queda elegido (nombre, cuantización, build, con o sin razonamiento), con los números anotados acá. Si ninguno pasa: se anota por qué y el usuario decide entre ajustar el diseño, probar otro modelo o frenar el cambio.

## Uso

Una variante por corrida (Blink solo funciona con el binario instalado en `~/.unicorn/bin`):

```
unicorn admin sessions-eval --server <llama-server> --model <archivo.gguf> (--sessions ID,ID | --project . --last 10) [--no-distill] [--format json] [--think]
```

Salida en `~/.unicorn/tmp/sessions-eval/<variante>/`: `report.md`, `notes.md`, `grading.csv`, `notes.json`, `blocks.jsonl` y `llama-server.log`.
