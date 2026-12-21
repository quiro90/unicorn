# Unicorn · Memoria de sesiones (conocimiento destilado)

Estado del cambio: **done** (cerrado el 2026-12-06). Iniciado el 2026-12-04. Diseño acordado en la charla del 2026-12-04 (reescritura completa del borrador anterior, a pedido del usuario); implementación autorizada («aplica el spec»), empezando por el prototipo del paso 00; el paso 00 es una **puerta**: si ningún modelo local la pasa, el cambio se replantea. Es independiente de la [memoria de archivos](../../archived/2612041420-unicorn-memoria-archivos/spec.md) (sin LLM, `relations.db`): comparte carpeta, lectores de historiales y patrones, no la base.

## Resultado

Un agente nuevo, u otro agente en el mismo proyecto, retoma lo que se habló en sesiones anteriores **sin revivirlas**: el estado vigente de cada tema (decisiones, pendientes, descubrimientos, restricciones, ideas abiertas), con fecha y fuente verificable. No se resumen conversaciones: se **destila el conocimiento** que dejaron. Una charla de dos horas puede terminar en tres líneas, o en ninguna.

Qué se conserva, por prioridad. El modelo escribe una **memoria breve en Markdown**: un `#` por tema y una línea corta por idea que dice en qué estado quedó (decidido, propuesto, hecho, descartado o pendiente). No importa quién lo dijo: importa en qué quedó. Unicorn pone la fecha y la hora, y después agrupa por tema:

| Información | Prioridad | Cómo queda |
|---|---|---|
| Decisiones tomadas y vigentes | Muy alta | «se eligió `egui`» (una propuesta no es decisión hasta que el usuario la acepta) |
| Tareas pendientes y compromisos | Alta | una línea que dice qué quedó pendiente |
| Descubrimientos técnicos relevantes | Alta | una línea; nombres, comandos, rutas y números exactos entre comillas invertidas |
| Motivos y restricciones de una decisión | Media-alta | en la misma línea de la decisión |
| Ideas todavía no resueltas | Media | una línea |
| Alternativas descartadas y motivos | Media-baja | «se propuso X; se descartó por …» |
| Explicaciones técnicas genéricas | Baja | no se guardan |
| Divagaciones, saludos, repeticiones | Descartable | no se guardan |

**Cambio de diseño (2026-12-05).** El borrador pedía operaciones en JSON con esquema, tipos, estados y una cita literal por ítem. En la calibración, ese prompt largo y estricto resultó lento y orientado a código, así que se reemplazó por la memoria en Markdown. Los pasos 01–05 ya describen el diseño en Markdown.

**Calidad aceptada para la primera versión (2026-12-06, usuario).** Con el prompt de hechos concretos, el ruido que queda (algún «Decidido:» en cosas hechas, listas de pasos, comandos) se acepta: la memoria tiene que ser útil, no perfecta. Las mejoras de extracción quedan para versiones siguientes; la revisión de notas del agente en `bench/dev/sesiones.md` reemplaza la calificación a mano de `grading.csv`.

## Principios

- **LLM solo en segundo plano.** Nunca en el camino de una búsqueda ni de `recall`. La memoria puede llegar con retraso; no hay consistencia inmediata.
- **El LLM escribe, Unicorn ordena.** El modelo devuelve Markdown libre con una estructura mínima. Unicorn lo lee, pone fecha, sesión y agente desde el historial, agrupa por tema con Blink (sin LLM) y es el único que escribe la base.
- **Nada inventado.** Lo exacto (nombres, comandos, rutas, números) va entre comillas invertidas, y Unicorn controla que esté en la conversación; lo que no aparece queda marcado.
- **Entrada reducida, con el mismo extractor que la web.** Los mensajes del usuario van completos. Las respuestas largas de la IA se acortan con `distill`, el mismo motor que reduce páginas web: conserva el comienzo y el cierre, y elige lo relevante del medio según el mensaje del usuario. Entrega texto original, no un resumen. Así el modelo lee menos y lo que dijo el usuario pesa más.
- **Idioma original.** Enunciados y citas en el idioma de la conversación, sin traducir. Lo que Unicorn agrega alrededor (etiquetas, formato de `recall`) va en inglés, como toda su salida.
- **Tres criterios separados:** **importancia** (qué merece guardarse: tipo y estado), **relevancia** (qué sirve para una consulta: motor de Unicorn en caliente) e **interés** (cuánto merece quedarse: eventos con peso, paso 04). Recuperar algo nunca le sube el interés por sí solo.
- **Opcional y a prueba de faltantes.** Se activa desde el Manager. Antes de lanzar cualquier proceso se verifica que existan `llama-server` y el modelo; si falta alguno, la memoria de sesiones se **desactiva sola** (sin borrar datos) y el Manager vuelve a ofrecer la descarga.
- **Privacidad.** Solo texto del usuario y respuestas finales de la IA; nunca resultados de herramientas, páginas web ni lo que inyectó Unicorn. Secretos censurados antes de cualquier modelo. Todo corre en la PC; los proveedores remotos quedan fuera de este cambio.
- **Sin retrocompatibilidad.** Esquema nuevo; otra versión de la base se descarta.
- Se actualiza "Sin LLM propios" en `AGENTS.md` y en los docs (paso 07): Unicorn sigue sin LLM en caliente.

## Flujo

```
 Manager (al iniciar sesión del SO y cada N min)
   └─ unicorn memory sessions            ← proceso corto, prioridad baja
        1. verificar llama-server + modelo  → si falta: desactivar y salir
        2. exploración liviana (tamaño, fecha, offset)  → nada nuevo: salir   [ms]
        3. bloques listos (contenido nuevo + 10 min quieto | ~5.000 palabras | ≥ 4 h)
        4. por bloque: limpiar → acortar respuestas largas de la IA (distill)
        5. si hay bloques: levantar llama-server, procesar en lote (recientes primero)
        6. LLM → memoria en Markdown → leer, controlar `…`, agrupar por tema (Blink + tags)
           → guardar (1 transacción por bloque)
        7. cerrar llama-server (la RAM vuelve al sistema) y salir
```

En caliente, sin LLM: `unicorn recall "tema"` y, como mucho, una línea al iniciar sesión con los títulos de temas que tienen pendientes abiertos.

## Almacenamiento

`~/.unicorn/memory/sessions.db` (con `UNICORN_HOME` en los tests): SQLite, WAL, `auto_vacuum = INCREMENTAL`, `user_version` propio. Por proyecto, con la raíz de `stats::project_root`. Nombres orientativos; el paso 02 los fija.

| Tabla | Qué guarda |
|---|---|
| `projects` | raíz, excluido, bloques procesados |
| `sources` | historial: ruta, agente, sesión, proyecto, `head_hash`, `offset`, tamaño, fecha |
| `seen` | hash de cada mensaje ya procesado (evita reprocesar si un historial se reescribe) |
| `topics` | título, vector promedio (Blink), tags, interés, piso, fechas |
| `notes` | tema, título, líneas, tags, fragmentos sin respaldo, fuente (agente, sesión, offset, fecha y hora) |
| `lines` | nota, tema, texto, vector, reemplazada por |
| `events` | tema, tipo de evento, sesión, bloque del proyecto (alimenta el interés) |
| `state` | estado de la última corrida y motivo de desactivación |

**Presupuesto:** `[sessions] budget_mb`, entre **300 y 3072**, **500** por defecto. Al pasar el 90 % se borra hasta el 75 % (orden en el paso 04) y se hace `incremental_vacuum`. Borrado manual desde el Manager: una nota, un tema, un proyecto o todo.

## Modelo e inferencia

- **Motor:** `llama-server` (llama.cpp) como **proceso aparte**, lanzado solo cuando hay bloques y cerrado al terminar. Misma velocidad que integrarlo, sin compilar C++ en Unicorn, y cerrar el proceso garantiza que la RAM vuelve. Escucha en `127.0.0.1` con puerto libre. El cliente es compatible con OpenAI.
- **Instalación:** el Manager busca primero un `llama-server` instalado (PATH, winget, brew) con versión suficiente; si no hay, propone la build según placa y procesador (Vulkan si hay controlador, CPU si no, Metal en macOS; CUDA y MLX descartados por ahora: Vulkan cubre NVIDIA, CUDA pesa 230–600 MB más y macOS ya usa Metal) y la descarga con revisión fija y sha256. Siempre se puede elegir otra a mano. **Detectar el controlador no alcanza:** en la calibración, Vulkan sobre una Intel Iris Xe cayó con `ErrorDeviceLost` usando el lote por defecto, y con `-ub 256` anduvo estable y leyendo 3 veces más rápido. Por eso el Manager **calibra** al instalar (paso 06): prueba configuraciones con una entrada del tamaño real y se queda con la más rápida que no se cae. Esos valores quedan por defecto y se pueden cambiar a mano. Si el servidor se cae en uso, la corrida baja un escalón y lo guarda.
- **Candidatos** (licencias Apache 2.0, sin condiciones de uso): **Qwen3.5-2B**, **Qwen3.5-4B**, **Gemma 4 E2B**, **Gemma 4 E4B**, en GGUF Q6_K los chicos y Q5_K_M los grandes; cada uno con y sin razonamiento. LFM3 queda afuera por licencia (gratis solo bajo USD 10M de facturación); Phi-4-mini por rendimiento. **Elegido (2026-12-05): Gemma 4 E4B Q5_K_M, único modelo.** Distingue lo decidido de lo propuesto y guarda el porqué. En la PC de prueba tarda ~3,5 min por bloque en Vulkan. Quedan descartados Q4, Gemma 4 E2B (se equivoca demasiado) y Qwen3.5 (rinde peor con el mismo prompt); números en el paso 00.
- **Recursos:** un modelo a la vez, prioridad baja, la mitad de los núcleos, contexto de ~16K, tope de RAM adaptable a la PC (E4B usa ~6–8 GB; con placa integrada, la RAM del sistema) y nada con batería baja.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 00 | [Prototipo y puerta: elegir modelo con historiales reales](00-prototipo-puerta.md) | — | done (calificación a mano reemplazada por la revisión del agente) |
| 01 | [Lectura de historiales en texto](01-lectura.md) | 00 | done |
| 02 | [Base `sessions.db`, segmentación y coincidencia con Blink](02-base-temas.md) | 01 | done |
| 03 | [Ciclo del proceso: exploración, bloques, lotes y modelo](03-ciclo.md) | 02 | done |
| 04 | [Notas, validación, interés y limpieza](04-operaciones-interes.md) | 02, 03 | done |
| 05 | [`recall`, línea de inicio y skill](05-recall.md) | 04 | done |
| 06 | [Manager: activar, `llama-server`, modelos y programación](06-manager.md) | 03 | done (CUDA y MLX descartados por ahora) |
| 07 | [Medición y documentación](07-medicion-docs.md) | 01–06 | done (semana de uso real fuera de este cambio) |

**Aceptación global:** con la memoria activada sobre historiales reales del usuario, `recall` de un tema trabajado en varias sesiones devuelve su estado vigente (decisiones confirmadas, pendientes abiertos, ideas abiertas) sin decisiones reemplazadas ni contenido inventado, y un agente nuevo responde con eso al menos 4 de 5 preguntas sobre el estado del tema. Ninguna búsqueda de Unicorn cambia ni tarda más por esta memoria. Con la memoria apagada o sin `llama-server`, la salida es idéntica byte a byte a la actual.

## Fuera de este cambio

- Lectores de Cursor, Antigravity, Gemini CLI y opencode (después de confirmar formato y retención). Este cambio lee **Claude Code y Codex**.
- Guardar copias de los historiales originales antes de que el agente los borre: solo se guardan las notas.
- LFM3 y otros modelos con licencia restringida, salvo pedido explícito del usuario.
- Integrar llama.cpp dentro del binario (`llama-cpp-2`): solo si el proceso aparte demuestra un problema real.
- Mejoras de código ya encontradas en `memory/sessions/` y en el lector de `history.rs`, para aplicar cuando se estabilice: [orden del código](../../archived/2612050259-unicorn-orden-codigo/spec.md#para-el-spec-de-sesiones-no-se-hace-acá).

## Cierre (2026-12-06)

- **Autorización de archivo:** «archivemos con posibilidad de mejora y anotado» (usuario, 2026-12-06), con las mejoras anotadas en la documentación viva y no solo acá.
- **Resultado:** memoria de sesiones con Gemma 4 E4B Q5_K_M y `llama-server` (Vulkan, calibrado) en segundo plano, notas por tema en `sessions.db` y `unicorn recall` sin LLM. Calidad aceptada para la primera versión (ver arriba).
- **Verificación (2026-12-05, después del último cambio de código):** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (411 + 22 + 17 + 8 ok); `gofmt -l .`, `go vet ./...`, `go test ./...` ok. `sessions-eval` con el código final y una corrida real de 2 bloques sin fallos (`bench/dev/sesiones.md`).
- **Docs:** `.litespec/docs/memoria.md` (corrida, bloques de ~5.000 palabras, `pipeline::fit`, prompt, unión 0,6, reemplazo por fecha, `recall` por línea; «Mejoras posibles» y «Sin verificar»), `.litespec/docs/index.md` (pendientes), `.litespec/docs/instalador.md` (escalón en uso; CUDA y MLX descartados), `bench/dev/sesiones.md`.
- **Fuera de este cambio:** la semana de uso real y la calificación a mano de `grading.csv` (reemplazada). La red de seguridad de contexto no se ejercitó con un bloque real (cubierta por test).
