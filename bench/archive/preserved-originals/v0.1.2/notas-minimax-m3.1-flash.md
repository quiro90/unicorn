# PUNTOS DE OBSERVACIÓN — MINIMAX CODE M3.1-FLASH

**Revisión de `skills/unicorn/SKILL.md` (propuesta v2)**
Estado: borrador para revisión de Claude. **No aplicado** — `SKILL.md` sigue sin cambios.
Medición: piloto del benchmark, `q03`, variante `unicorn`, 1 corrida.
Traza: `bench/work/20261130-200630-minimax-cli-minimax-minimax-m3.1-flash-q03-unicorn-r1/`

---

## 1. El problema en una línea

El agente tenía la respuesta en la **llamada 6 de 24**. Las 18 restantes fueron auto-verificación de datos que
**la pregunta no pedía**. Gastó 4,4× más tokens que la variante nativa y terminó con la **misma** respuesta correcta.

| Variante | tokens in / out / caché | total | tiempo | llamadas a Unicorn | resultado |
|---|---|---|---|---|---|
| native | 13.539 / 1.790 / 53.540 | 68.869 | 40,3 s | 0 | ok |
| mixed | 20.241 / 2.367 / 44.286 | 66.894 | 52,3 s | 0 (no lo usó) | ok |
| **unicorn** | 27.220 / 4.713 / 269.952 | **301.885** | **198,5 s** | **23** | ok |

23 llamadas = 16 `search` + 7 `read`, 64.303 caracteres devueltos al modelo.

## 2. Observaciones

### O1 — La guía no distingue "me falta evidencia" de "ese símbolo no existe"
`SKILL.md:17`: *"`✗` = not delivered. Without ✓ that part is NOT covered: **search it before concluding**"*
El agente buscó `gguf_set_val` y Unicorn devolvió `COVERAGE: gguf_set_val ✗` (el código real tiene
`gguf_set_val_f64`, `_u32`…). Siguiendo la guía, buscó 2 veces más. Pero ese `✗` no significa "falta evidencia":
significa **que ese término literal no aparece en ningún fragmento**. Con un símbolo que no existe, la instrucción
manda a un loop infinito de reformulación.

### O2 — `STATUS: empty` se lee como "probá de otra forma"
`SKILL.md:18`: *"`empty` → `--regex`, `--stem`/`--prf`"*
El agente traía de memoria que el writer Python tenía un atributo `data_alignment`. Lo buscó **4 veces**; Unicorn
devolvió `STATUS: empty` cada vez y la guía le decía "probá con otra cosa". Nunca se autorizó a decir "ese símbolo
no existe en esta versión". La regla de cierre (*"no evidence: say so"*) está en la misma línea pero describe otro
caso: "no hay nada relevante", no "ese término no existe".

### O3 — El tope real de resultados no está documentado
`SKILL.md:15` menciona `--max-chars` pero no `--max-fragments`, que existe (default **8**) y está en
`unicorn search --help`. La salida lo dice: `FRAGMENTS: 8/500  LIMIT: fragments`.
El agente subió `--max-chars` dos veces (12.000 y 9.000, ~14k chars) esperando más resultados: **cambió el límite
equivocado**; los fragmentos siguieron siendo 8 y el resultado fue idéntico.

### O4 — No hay regla de parada
El prompt del bench dice "Sé eficiente", pero la guía nunca dice *"si ya tenés el valor y la línea, respondé"*.
El reasoning del agente: *"Let me check quickly — this is a relevant detail"* → y verificó 5 datos ajenos a la
pregunta (si `gguf_set_val_u32` actualiza `ctx->alignment`, el default del writer Python, el reader, `gguf-split`,
`convert_hf_to_gguf.py`).

### O5 — La paginación existe pero no está priorizada
`SKILL.md:15` menciona `--offset N`, pero el agente reformuló **16 búsquedas distintas** en vez de paginar la misma.

### O6 — Un lado técnico (Windows)
De las 24 llamadas a `bash`, 23 llegaron a Unicorn. La nº 14 (`unicorn search --regex "ctx->alignment|..."`) murió
en el shell: el `|` del regex lo interpretó PowerShell como pipe → *"El sistema no puede encontrar la ruta
especificada"*. No afecta el resultado, pero en Windows la herramienta `bash` es PowerShell y los regex con `|` hay
que entrecomillarlos de otra forma.

---

## 3. El argumento central: la guía no obliga a todo el mundo a hacer esto

Los otros dos agentes corrieron **con la misma guía y la misma restricción** (solo Unicorn):

| Agente (variante `unicorn`) | llamadas a Unicorn | herramientas | tiempo | correctas |
|---|---|---|---|---|
| Claude (sonnet 5.5), n=52 | **3,7** | 2,8 | 19,6 s | 42/52 |
| Codex (gpt-6.2-sol) | ~4 | ~4 | ~24 s | (CSV sin calificar) |
| **MiniMax M3.1-Flash (thinking)** | **23** | 24 | **198,5 s** | 1/1 |

Misma guía, **6× más llamadas**. La combinación de un modelo *thinking* exhaustivo con O1–O4 es lo que desató el
runaway. Por eso MiniMax es el caso donde un arreglo de la guía rinde más.

---

## 4. Propuestas

Texto actual → texto propuesto. El reemplazo va en inglés porque `SKILL.md` está en inglés y va literal al prompt.

**P1 — `SKILL.md:17`** · la regla de `✗`

> `✗` = that term appears in NO fragment. If it is part of the question, search it with other words. If it is a symbol you assumed exists but no fragment contains it, it does not exist (or it is spelled differently): say so and move on — do not reformulate the same name.

**P2 — `SKILL.md:18`** · la regla de `empty`

> `empty` = nothing matched THAT term: try `--regex`/`--stem`/`--prf` once. If it stays empty and you already have the evidence you need, stop searching and answer.

**P3 — `SKILL.md:15`** · el tope real

Agregar a la línea de "Amount":

> `--max-fragments N` (default 8; `--max-chars` does NOT raise it) · `--max-files N` (default 6) · for the next page of the SAME search use `--offset N` before reformulating the query

**P4 — línea nueva** · regla de parada

> Stop when you have the value and the `file:line`: answer then. Do not verify facts the question did not ask. One search plus one read is usually enough.

**Lo que NO se toca** (funcionó bien): `unicorn read file:a-b` (las 7 lecturas fueron justas y útiles),
`--path`/`--kind`/`--must`/`--include`/`--exclude`, y el bloque `COVERAGE:`/`TRY:` (el agente lo usó bien con
`gguf_set_val_u32`). El `OMITTED:` es útil, pero hay que cambiar cómo se interpreta: hoy invita a re-buscar en
lugar de a ir a leer ese fragmento con `unicorn read path:a-b` — que es el mismo mecanismo que O1.

---

## 5. Criterios de aceptación

1. `minimax-cli` en `q03`: llamadas a Unicorn **≤ 8** (hoy 23) y tokens totales **≤ 120k** (hoy 302k), manteniendo
   la calificación `ok` y las citas `ggml/include/gguf.h:44`/`:46`.
2. `minimax-cli` en las 14 preguntas de código: la variante `unicorn` no debe quedar por debajo de `native` en
   correctas, y su gasto (tokens y tiempo) debería acercarse al de `native`.
3. `claude` y `codex`: no empeorar (referencia: Claude 3,7 llamadas y 19,6 s; Codex ~4 llamadas y ~24 s).

Ojo: el piloto es **una** pregunta y **una** corrida. Antes de dar por buena una versión de la guía hay que correr
las 17 preguntas × 3 variantes × 3 corridas.

---

## 6. Preguntas abiertas

1. **¿La regla de parada (P4) va en `SKILL.md` o en `bench/prompts/`?** En la guía es tratamiento para todos los
   agentes; en el prompt del bench deja de medir a Unicorn y pasa a ser una condición del experimento.
2. ¿Alcanza con **agregar** una frase a P1/P2 o hay que **reescribir** la línea entera? La guía es un bloque
   compacto: agregar texto la diluye.
3. ¿Falta documentar algo más que se usó mal? Candidatos: `--detail` (el output venía en `auto`: 3 fragmentos con
   contenido + 5 como refs), `--min-score` (los `LOW:` ocultan evidencia), `--near` (no se usó, y era justo lo que
   servía para "lo que estoy mirando").
4. ¿Conviene distinguir **`STATUS: empty`** (nada coincidió con ese término) de **`STATUS: truncated`** (hubo
   resultados pero se cortaron)? Hoy el agente los trató igual, y `truncated` es la señal de "paginá o subí el
   límite", no de "buscá otro término".
5. ¿El wording debe ir en la misma voz que el resto de la guía (`use`, `say so`, `do not`)?

---

## 7. Nota de método

`SKILL.md` es parte del tratamiento: `bench/run.py:68` la inyecta en el prompt de las variantes `mixed` y `unicorn`
**igual para claude, codex y minimax-cli**. Si se adopta una versión nueva, hay que **volver a correr los tres
agentes**, o sus filas dejan de ser comparables.

Estado actual de `bench/results/` (todo con la guía vieja): claude 156 filas completo · codex 49 filas parcial y sin
calificar · minimax-cli 3 filas (el piloto). Archive la v1, no la borres: es la línea de base del "cuánto mejora la
guía".

Después de cambiar la guía: `python bench/run.py --write-prompts` (los 42 prompts de `bench/prompts/` son copias
congeladas; el modo automático lee la guía en runtime y no lo necesita).
