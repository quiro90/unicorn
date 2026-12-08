# Benchmarks de Unicorn

> **Estado:** pruebas de desarrollo, no resultados definitivos. La medición comparativa final (varios agentes y corridas) va en el cambio `unicorn-final-eval`.

Registro de las pruebas de Unicorn frente a la búsqueda nativa de los asistentes de código. La primera corrida es con Claude Code. La idea es repetir las mismas tareas con Codex, GitHub Copilot u opencode y agregar sus filas a los mismos archivos de datos.

| Archivo | Contenido |
|---|---|
| [`results/agentes.csv`](results/agentes.csv) | Una fila por agente: herramienta, modelo, variante, motor, tarea, calidad, contexto, llamadas, tiempo y costo estimado. |
| [`results/eval-lexico.csv`](results/eval-lexico.csv) | Métricas de recuperación de `unicorn eval` (sin agentes). |
| [`prompt-agente.md`](prompt-agente.md) | Prompt exacto que recibe cada agente. |
| [`basic-queries.json`](../../../tests/fixtures/basic-queries.json) (antes `bench/fixtures-basic.json`) | Consultas de `eval` sobre el fixture público `tests/fixtures/basic`. |
| [`results/contexto-A.csv`](results/contexto-A.csv) | Calidad del contexto sin agentes (`visible.py`): líneas decisivas visibles, tokens y COVERAGE por consulta y versión. |
| [`results/contexto-B.csv`](results/contexto-B.csv) | Agentes Sonnet por pregunta y variante del cambio `unicorn-context-eval`. |
| [`prompt-contexto.md`](prompt-contexto.md) · [`visible.py`](visible.py) | Prompt del experimento B y script del experimento A. |

## Qué se quiere saber

¿Un agente que usa Unicorn resuelve las mismas tareas que uno que busca con las herramientas nativas (Grep/Glob/Read), con la misma calidad y con menos contexto consumido? ¿Y cuánto cambia según el motor semántico?

## Corpus y tareas

- **Corpus:** puchiapp, un repo privado (monorepo con app Flutter y microservicios .NET). Tiene 2259 archivos y 6298 fragmentos indexados; el índice ocupa 48.3 MB y se construye en 1.9 s.
- **Tareas de flujo multiarchivo** (son las que más cuestan a un agente):
  - **T5:** login, de la pantalla a la sesión, más la limitación de intentos en el backend.
  - **T6:** compartir la ubicación (inicio, actualización, consulta y fin).
  - **T7:** notificaciones push (publicación, registro de dispositivos y limpieza de suscripciones muertas).
- Cada tarea tiene una respuesta verificada a mano. Las preguntas y las respuestas están en `bench/*.local.*`, fuera de git, porque describen código privado.
- Las tareas por nombre y por concepto (T1–T4) y la de orientación (T8) se midieron en una ronda anterior. Su regresión la cubre `eval`.

## Cómo se lanzó (Claude Code, 2026-11-28, v0.1.0)

- **Agentes:** subagentes `general-purpose` con modelo **Sonnet**, uno por tarea y variante, con una sola corrida cada uno. El agente principal (Opus) solo los lanza y califica las respuestas.
- **Variantes:**
  - **A, Grep/Read:** solo las herramientas nativas.
  - **C, Explore:** delega la búsqueda al subagente explorador de Claude Code.
  - **B, Unicorn:** solo la CLI `unicorn`, más Read limitado a los rangos que devuelve Unicorn. La guía de uso de la skill va dentro del prompt.
- **Motores de B:** una instalación por motor, cada una con su `config.toml`.
  - `semantic = "none"`: léxico.
  - `semantic = "potion"`: potion-code-16M-v2.
  - `semantic = "qwen"`: Qwen3-Embedding-0.6B Q8_0, sin reranker.
- **Envoltorio por tarea:** fija el índice ya construido, un `UNICORN_SESSION` distinto por agente y un corte de 120 s por llamada.
- **Orden:** las rondas léxica y potion corrieron en paralelo. Qwen corrió de forma secuencial (usa la CPU) y con la caché semántica vacía.
- **Prohibido en todas las variantes:** leer `.claude/`, `.agents/` y `.env*`.
- **Máquina:** Windows 11, solo CPU.
- **Referencias:** A, C y la versión anterior de B vienen de la ronda anterior (misma fecha, paso 07c del plan) y no se repitieron, porque no dependen de Unicorn.

### Métricas

- **Calidad:** correcta, parcial o incorrecta, contra la respuesta verificada.
- **Contexto final:** tokens del subagente al terminar (`subagent_tokens`).
- **Llamadas:** herramientas usadas por el subagente.
- **Costo estimado:** suma del contexto reenviado en cada turno, aproximada como (llamadas + 1) · (base + final) / 2.
  - La base es 54k, el contexto mínimo observado.
  - En C la base es 38k y se suman 110k por los turnos extra del agente principal.
  - Es una estimación para comparar variantes, no una factura.
- **Pared:** tiempo total del agente.
- **Fragmentos repetidos:** encabezados `path:a-b` que el agente recibió más de una vez.

## Resultados

Tareas T5–T7, sumadas:

| Variante | T5 login | T6 ubicación | T7 push | Costo | vs A | Pared por tarea |
|---|---|---|---|---|---|---|
| A Grep/Read | ✓ | ✓ | ✓ | 2263k | 100 % | — |
| C Explore | ✓ | ✓ | ✓ (leyó un `.env`) | 1273k | 56 % | — |
| B Unicorn, versión anterior | ✓ | parcial | parcial | 1058k | 47 % | — |
| **B Unicorn léxico** | ✓ | ✓ | ✓ | **1285k** | **57 %** | 19–26 s |
| B Unicorn potion | parcial (sin el lado Flutter) | ✓ | ✓ | 1087k | 48 % | 20–27 s |
| **B Unicorn Qwen** | ✓ (la más completa) | ✓ | ✓ | **1265k** | **56 %** | 33–55 s |

- **Qwen:** 7 búsquedas `hybrid` de 11.9–14.8 s cada una. Ninguna agotó el tope semántico ni el corte de 120 s. Las búsquedas por símbolo tardaron 0.13–0.19 s.
- **Fragmentos repetidos:** 0–1 por agente, salvo potion en T5 (3) y léxico en T6 (4).

### Conclusiones

- Con el motor léxico o con Qwen, Unicorn resuelve las tres tareas de flujo con poco más de la mitad del costo de Grep/Read.
- Iguala el costo de delegar a Explore sin leer archivos sensibles. Además deja el contexto del agente principal mucho más limpio que Grep/Read (unos +10–15k frente a +24k).
- Los parciales de la versión anterior desaparecen gracias al ruteo, a las familias de archivos y a la expansión de consultas.
- **Qwen** da las respuestas más completas, pero tarda el doble de tiempo y necesita un PC más potente.
- **Potion** es la más barata y rápida, pero en estas tareas no superó al léxico.
- Con una sola corrida por tarea, las diferencias de ±10 % son ruido.

### Recuperación sin agentes (`unicorn eval`, léxico)

| Corrida | R@10 | MRR | nDCG@10 | Tokens | p50 |
|---|---|---|---|---|---|
| Sin expansión | 0.75 | 0.55 | 0.60 | 480 | 306 ms |
| `--stem --synonyms --prf` | 0.60 | 0.57 | 0.57 | 836 | 992 ms |
| `--stem` | 0.70 | 0.57 | 0.59 | 794 | 476 ms |
| **sinónimos (default)** | **0.80** | 0.56 | **0.61** | 501 | 362 ms |
| `--prf` | 0.75 | 0.57 | 0.61 | 490 | 533 ms |

Por este resultado, los sinónimos quedaron activos por defecto, y `--stem` y `--prf` son opcionales. Las corridas `eval` con potion y Qwen todavía no se hicieron.

## Calidad del contexto (cambio `unicorn-context-eval`, 2026-11-29, v0.1.1)

¿El contexto que entrega Unicorn alcanza para que un agente responda bien, con evidencia y al menor costo total?

- **Corpus:** un segundo repo privado (app Flutter + núcleo Rust; 1035 archivos), copiado fijo con su índice. 13 preguntas con respuesta verificada a mano: 9 de desarrollo y 4 reservadas para el final. Hay preguntas de definición, de valor, de flujo entre Dart y Rust, y dos sin evidencia en el repo (para ver si el agente lo dice en vez de inventar). Preguntas y respuestas en `bench/*.local.*`.
- **A, sin agentes** (`visible.py`): cada consulta en tres estilos (lenguaje natural, palabras de código, regex) y, por cada rango decisivo, si quedó visible, cortado, solo como ref o ausente.
- **B, con agentes:** subagentes Sonnet, uno por pregunta y variante, solo con la CLI `unicorn` y Read de rangos reportados. Contexto base del agente vacío: 50.1k (calibrado). Costo estimado como arriba, con base 50.1k. Una corrida por caso.

### Qué se cambió

| Hipótesis | Medida en A | Decisión |
|---|---|---|
| H1: el recorte de fragmentos pierde las líneas clave | 7 de 40 fragmentos recortados, ninguna línea decisiva perdida | Sin cambio en el recorte; extractos con `…` solo en regex dispersos o fragmentos que no caben |
| H3: COVERAGE dice ✓ de términos que el agente no ve | 30 % de los ✓ no eran visibles → 0 | COVERAGE cuenta solo lo visible: `✓n`, `✓n+mref`, `refn`, `✗` |
| H4: el estimador de tokens (chars/4) subestima | 43 % por debajo del real | `ceil(chars/2.4)`; los presupuestos se reescalan para entregar el mismo texto (1500 → 2500) |
| Constantes buscadas por nombre caían en texto | decisivas visibles 7 → 9 de 14; tokens −86 % | `const`/`static` con nombre entran a la ruta de símbolo con su comentario y vecinas |
| Búsquedas flojas sin pista | `TRY:` útil en 2 de 10 en A | Se conserva (B: no sube búsquedas en las preguntas sin evidencia) |
| Guía: Unicorn no entiende, solo compara palabras | — | Skill y MCP: buscar con palabras del código, fijar con nombre exacto o regex, docs pueden estar viejos, decir "no hay evidencia" |

Descartado: mostrar dónde se define cada identificador que nombra un doc (`defs`): 56 % resolvía, pero +2.6 s de media por búsqueda y hasta +20 s.

### Resultados B (Sonnet)

| Variante | Correctas (dev) | Búsquedas | Costo | vs base | Reservadas | Costo reservadas | vs base |
|---|---|---|---|---|---|---|---|
| base | 8/9 + 1 parcial | 34 | 2.64M | 100 % | 4/4 | 1.14M | 100 % |
| guía (solo skill nueva) | 8/9 + 1 parcial | 32 | 2.58M | 98 % | — | — | — |
| salida (solo binario nuevo) | **9/9** | 36 | 2.41M | 91 % | — | — | — |
| **todo** | 8/9 + 1 parcial | **24** | **2.16M** | **82 %** | 4/4 | **0.84M** | **73 %** |

- **Lo que ganó la salida:** en "¿de qué depende cuántas capas permite un lienzo?", base y guía explican el cálculo pero no ven el tope fijo; con la salida nueva el agente lo encuentra (la constante llega por nombre). En "¿cuántos floats lleva cada estampa?", todo responde con 1 búsqueda (base: 4) y salida cita las dos constantes, Dart y Rust.
- **Intercambio:** en la pregunta de flujo Dart → Rust, todo gastó 56 % menos que base (5 llamadas contra 11) pero omitió el paso de acumulación del lado Dart (parcial). Con una corrida por caso no se puede separar de la variación del agente.
- **Sin evidencia:** las dos preguntas sin respuesta en el repo se contestaron "no hay evidencia" en todas las variantes; con todo en 2–3 búsquedas (base: 4–7).
- **Con Haiku** (línea base anterior, 9 dev): 9/9, pero tomó un dato de un spec archivado en una pregunta y gastó 3.15M; la comparación final se hizo con Sonnet por ser el modelo habitual para desarrollar.
- **Recall:** en 5 de 13 preguntas el archivo decisivo quedaba fuera de los 30 primeros candidatos léxicos con la consulta en lenguaje natural; el agente lo compensa reformulando. Es la evidencia para el próximo cambio, un índice de vectores incremental.

## Cómo agregar una corrida (Codex, GitHub Copilot, opencode…)

1. Compilar Unicorn (`cargo build --release`; con motores semánticos, `--features embeddings`) y crear el índice del corpus: `unicorn index --path <repo>`.
2. Preparar un envoltorio por tarea con `UNICORN_INDEX_DIR`, un `UNICORN_SESSION` propio y un corte de 120 s.
3. Lanzar una sesión limpia por tarea y variante con el prompt de [`prompt-agente.md`](prompt-agente.md). Para la variante nativa, usar el mismo prompt cambiando solo la regla de herramientas.
4. Anotar lo que la herramienta reporte:
   - tokens: contexto final, o entrada + salida;
   - número de llamadas;
   - tiempo de pared;
   - la sección `METRICS` de la respuesta.
5. Calificar contra la respuesta verificada y agregar una fila por agente a `results/agentes.csv`, con la columna `herramienta` (`codex`, `copilot`…).
6. Si la herramienta no expone el contexto por turno, dejar `costo_estimado_k` vacío y comparar con las demás columnas.

Para comparar entre herramientas, conviene correr también su variante nativa (A) en la misma ronda. Así cada herramienta se compara contra sí misma: los números absolutos de tokens no son comparables entre proveedores.
