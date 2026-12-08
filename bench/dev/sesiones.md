# Memoria de sesiones: mediciones (paso 07)

PC de prueba: Intel Iris Xe (Vulkan), Windows 11. Gemma 4 E4B Q5_K_M, `llama-server` b12999, binario `unicorn 0.5.2` (release).

## `recall`

Copia de una base real (30 temas, 75 notas, 348 líneas), con Blink cargado por el daemon. El tiempo incluye el arranque del proceso `unicorn`.

| Consulta | ms |
|---|---|
| primera (levanta el daemon) | 2.758 |
| «cómo quedó el prompt» | 122 |
| «prompt de extracción» | 78 |
| «qué modelo elegimos» | 89 |
| «Gemma E2B» | 80 |
| «calibración vulkan» | 95 |
| «kubernetes» (sin resultado) | 110 |

Mediana ~92 ms: dentro del objetivo (< 100 ms con Blink cargado), con dos consultas apenas por encima.

## Calibración (instalación limpia, 2026-12-05)

Las cuatro configuraciones terminaron; la elegida es `-ngl 99 -ub 256 -fa off` (lee 176 t/s, escribe 3,3 t/s). En la prueba anterior, `-ub 256` se cayó en uso (`ErrorDeviceLost`) y quedó `-ub 128`: la corrida ahora baja de escalón sola si pasa.

## `sessions-eval` (2026-12-05, `final-e4b-vulkan`)

`unicorn admin sessions-eval --sessions bff85810,e9c477e2,1dfa9729,fc324500,d2e0ef25 --server-arg=-ngl --server-arg=99 --server-arg=-ub --server-arg=256 --server-arg=-fa --server-arg=off`. Son 5 sesiones en español de este proyecto. No son las del paso 00: esa salida se perdió al reinstalar.

| Criterio de la puerta | Umbral | Resultado |
|---|---|---|
| Fragmentos entre comillas invertidas que no están en la conversación | ≤ 5 % | 1 / 120 (0,8 %) ✓ |
| Respuestas legibles | 100 % | 5 / 5, sin reintentos ✓ |
| Reducción de palabras (entrada / guardado) | ≥ 20× | 13.436 / 1.178 = 11,4× ✗ (sesiones cortas: ~2.700 palabras por bloque, contra ~4.400 del paso 00) |
| Tiempo por bloque | ≤ 3 min | p50 173 s ✓, p95 266 s |
| RAM máxima de `llama-server` | ≤ 5 GB | 7,1 GB ✗ (aceptado en el paso 00: segundo plano; la placa integrada usa la RAM del sistema) |
| Decisiones, propuestas, temas correctos, continuidad | ver `grading.csv` | pendiente de calificar |

**Idioma:** 73 de 73 líneas en español (antes había líneas en inglés en charlas en español). Queda validado `extract::prompt` + descartar el resumen de compactación.

**Unión de temas:** puntajes por nota en `blocks.jsonl`. Las uniones correctas (notas de la misma conversación) dieron 0,60–0,77. Las de conversaciones distintas dieron 0,53 (captar herramientas → orden del código) y 0,57 (sección Avanzado → el mismo tema). Con `JOIN` 0,5 armaban un tema «cajón de sastre». `JOIN` sube a **0,6**. La muestra es chica y el margen justo: se revisa con la semana de uso.

### Revisión de las 15 notas (hecha por el agente, sin confirmar por el usuario)

Cada nota se comparó con la entrada del modelo en `blocks.jsonl`. Son 73 líneas: unas 60 correctas, ~7 con el estado mal puesto, ~5 de ruido, 1 al revés y algunas decisiones faltantes.

| Sesión | Notas | Veredicto | Detalle |
|---|---|---|---|
| `d2e0ef25` orden del código | 3 | ok, con estados mal puestos | Marca «(Decidido)» en cosas que solo se verificaron o se notaron («se notó que `instalador.md` superó el tope»). Lista los 6 pasos del plan (ruido) |
| `fc324500` captar herramientas | 1 | ok, con decisiones faltantes | Faltan «la lectura nativa no se niega» y «`wc` queda afuera». Unido a un tema ajeno (0,53) |
| `bff85810` sección Avanzado | 1 | 1 línea mal | «Se solicitó al asistente revisar los rangos»: fue al revés, el asistente le pidió al usuario. Falta «se mantienen los valores de hoy por defecto». Unido a un tema ajeno (0,57) |
| `1dfa9729` marcadores por palabra | 6 | ok, salvo 2 | Una nota explica cómo funciona la memoria (ruido: explicación genérica). «Se decidió que el agente decide cuándo correr `recall`» es una explicación, no una decisión. Guarda bien el pendiente (umbral de reemplazo) |
| `e9c477e2` documentación v0.5.2 | 4 | ok, salvo 1 | «Se decidió que ChatGPT resolvió…» es una observación, no una decisión. `git commit -m ...` es ruido |

Estimado contra la puerta:

| Criterio | Umbral | Estimado |
|---|---|---|
| Decisiones vigentes conservadas | ≥ 90 % | ~85–90 % (en el límite) |
| Decisión y propuesta bien distinguidas | ≥ 90 % | ~90 % (en el límite) |
| Tema correcto | ≥ 80 % | 13/15 = 87 % con `JOIN` 0,5; con 0,6 serían 15/15 |
| Decisiones reemplazadas reconocibles | ≥ 80 % | sin datos (sesiones de un solo bloque) |
| Bloques sin aporte en `nothing` | ≥ 80 % | sin datos (los 5 tenían contenido) |
| Continuidad (5 preguntas con `recall`) | ≥ 4/5 | sin medir |

Errores que se repiten: el modelo llama «decidido» a lo que es una explicación o una observación, e invierte quién pidió qué. El fragmento «sin respaldo» (`AGENTS README`) no es inventado: son dos nombres reales dentro de las mismas comillas.

## Prompt de hechos concretos (2026-12-05, `final2-prompt-hechos`)

Cambios: el prompt pide «one short line per central idea, saying whether it was decided, done, discarded or left pending. Only concrete facts: skip opinions, greetings, digressions, repetition and irrelevant details», sin «proposed» ni la lista repetida en la primera línea. Además, `JOIN` 0,6 y bloques de ~5.000 palabras. Mismas 5 sesiones; `bff85810` creció desde la corrida anterior (2 bloques).

| | Antes (`final-e4b-vulkan`) | Ahora |
|---|---|---|
| Bloques / fallidos | 5 / 0 | 6 / 0 |
| Palabras entrada / guardadas | 13.436 / 1.178 (11,4×) | 16.852 / 1.251 (13,5×) |
| Temas / notas / líneas | 3 / 15 / 73 | 6 / 23 / 91 |
| Uniones a un tema ajeno | 2 (0,53 y 0,57) | 0 (todas las uniones ≥ 0,63 son de la misma conversación) |
| Fragmentos sin respaldo | 1 / 120 | 0 / 129 |
| Líneas en español | 73 / 73 | 90 / 91 (la otra es una cita textual de la skill) |
| Segundos por bloque p50 / p95 | 173 / 266 | 176 / 223 |
| RAM máxima | 7,1 GB | 7,4 GB |

Lo que mejoró:
- Las explicaciones ya no salen como decisiones. Antes: «Se decidió que el agente decide cuándo correr `recall`». Ahora: «El agente decide cuándo correr `recall` basándose en el contexto».
- Las observaciones tampoco: «ChatGPT modificó los `README`…» en vez de «Se decidió que ChatGPT resolvió…».
- No hay atribuciones invertidas («se solicitó al asistente…»).
- «Propuesto» casi desaparece (2 líneas, en lenguaje natural).

Lo que queda:
- El modelo usa «Decidido:» como prefijo de cosas hechas («Decidido: se agregó `fd`… al motor»). Es una confusión entre dos estados firmes, menos dañina que la anterior.
- Una opinión («el análisis inicial… se consideró aceptable»).
- Algo de ruido: listas de pasos de un spec y comandos `git`.

## Corrida real tras los ajustes (2026-12-05)

`unicorn memory sessions` con `max_blocks = 2` provisorio: 2 bloques, 8 notas, 0 fallidos, 469 s (incluye levantar `llama-server`). Pedidos de 4.959 y 1.895 tokens, ningún rechazo por contexto: la red de seguridad (`pipeline::fit`) no llegó a usarse en real y queda cubierta por su test. Quedan 430 bloques pendientes, que procesa la tarea programada.

## Ritmo y ausencia (2026-12-08, `dev-pace`, P3)

Equipo del usuario: Windows 11, Vulkan sobre GPU integrada. Calibración: `-ngl 99 -ub 256 -fa off` elegido; leer 94 tok/s y escribir 3,3 tok/s (128: 72 y 2,9; 64: 69 y 2,8; CPU: 61 y 2,2). Carpeta aislada (`UNICORN_HOME`, memoria vacía, `max_minutes = 5`, `while_away = true`), con el atraso real: **529 bloques** listos en 362 historiales.

- 00:12:56 → 01:01:04, 48 min: **17 bloques**, 49 notas, 0 fallidos, **un solo arranque** (7,6 s). Inferencia: 2.856 s de 2.888 (99 %).
- Tanda base: 2 bloques hasta los 5 min. Después, una tanda extra de 15 bloques sin hueco entre bloques, con 54–70 min sin uso.
- Bloque: mediana 149 s, rango 53–430 s. Con la PC inactiva, unos **24 bloques/h**.
- **Regreso:** el bloque en curso (empezado 00:58:49) terminó y se guardó a las 01:01:04. En esa verificación `idle` = 2 s, así que no empezó otro, terminó la corrida (`paced`) y cerró `llama-server` enseguida. La espera fue la parte del bloque que faltaba, menos de un bloque.
- **Comparación con hoy** (tarea cada 15 min con `IgnoreNew` y tanda de 30 min): unos 30 min de trabajo cada 45, ~16 bloques/h. El cambio da **~1,5×** con la PC inactiva. Con el `PT10M` del XML sin commitear habría sido ~8/h.
- El atraso de la primera carga es grande: 512 bloques pendientes ≈ 21 h de cómputo. Las tandas extra hacen que una noche con la PC prendida rinda.
- Hallazgo: quedaba un `llama-server` huérfano del 7/12 (antes del `tether`), sin corrida que lo usara. Se cerró a mano.

## Pendiente

- Corrida sin cambios (< 1 s): se ve en `sessions-status` (`last_run.started`/`finished`) cuando ya no queden bloques pendientes.
- Ajuste del resto de los umbrales (reemplazo 0,85, piso y vida media del interés, `recall` 0,35, tamaño de lote): necesita `grading.csv` calificado y la semana de uso. La segmentación (6.000 palabras) no se tocó: ningún bloque de esta prueba llegó al tope.
- Una semana de uso real.
