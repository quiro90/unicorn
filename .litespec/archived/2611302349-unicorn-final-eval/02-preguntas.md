# 02 Preguntas y respuestas fijadas

**Resultado:** `bench/questions.json` tiene unas 14 preguntas sobre llama.cpp, con sus respuestas verificadas en el commit fijo, más 2 web marcadas como no reproducibles.

## Contrato

Cada pregunta: `{id, category, reproducible, question, facts[], traps[], partial_if, evidence[{path, lines}]}`.

- `question`: en español. El prompt aclara que el código y los nombres están en inglés.
- `facts`: lo que una respuesta correcta tiene que decir, en frases cortas con los valores exactos. El corrector busca valores y nombres, no frases.
- `traps`: respuestas plausibles pero equivocadas (un doc viejo, un valor parecido).

| Categoría | Cant. | Qué mide |
|---|---|---|
| `definition` | 2 | dónde está definido un nombre exacto (función, struct) |
| `value` | 2 | un valor o constante concreta |
| `flow` | 2 | un recorrido entre archivos o lenguajes (Python convert → GGUF → carga en C++; CLI → backend) |
| `concept` | 2 | una pregunta en lenguaje natural sin el nombre (cómo se decide X) |
| `docs-vs-code` | 1 | lo que dicen los docs frente a lo que hace el código |
| `build` | 1 | una opción de CMake o de compilación |
| `no-evidence` | 1 | algo que no está: la respuesta correcta es "no hay evidencia" |
| `files` | 2 | encontrar archivos por nombre o tipo (shaders Metal, un script) |
| `big-file` | 1 | un dato dentro de un archivo enorme (`ggml.c` o similar), donde leer de más cuesta |
| `web` | 2 | `reproducible: false`; algo que se responde con docs o issues en línea (por ejemplo una flag nueva documentada en el repo remoto) |

- Las respuestas se buscan con herramientas nativas (lectura y grep), **sin Unicorn**, para no sesgar. Cada una se verifica con su `archivo:línea`.
- Las preguntas no se ajustan después de ver cómo responde Unicorn. Si una resulta ambigua en el piloto, se corrige y se anota el cambio.

## Tareas

- [x] Redactar las preguntas y fijar sus respuestas.
- [x] Revisión con el usuario de la lista (preguntas y categorías) antes de usarla.

## Aceptación

- Cada `evidence` existe en el commit fijo, con esas líneas.
- Ninguna pregunta nombra el archivo de la respuesta, salvo las de `definition` y `files`.

## Hecho (2026-11-30)

- `bench/questions.json`: 14 preguntas de código con la distribución de la tabla, más 3 web (`w01`–`w03`).
- Las respuestas se fijaron con grep y lectura sobre el commit fijo, sin Unicorn.
- Campos extra (ajuste técnico dentro del contrato):
  - `facts[].match`: alternativas, con `re:` para expresiones regulares;
  - `min_ok`: hechos necesarios para `ok`;
  - `traps[].match`;
  - `consensus` en las web: el dato clave que se compara entre variantes.
- Revisión del usuario (2026-11-30): la lista quedó aprobada ("si están bien"). Pidió sumar `w03` (último commit y su autor) y preguntó si era público. Se le respondió que sí y se sumó sin nombre: se fija solo el sha y la fecha de referencia (`779b413a673d`, 2026-11-30 18:22 UTC) y el autor se confirma a mano.
- Calificación flexible de las web (usuario, 2026-11-30): "si coinciden OK, sino se deja … y se evalúe manualmente … se puede dejar un esperado pero ante un cambio no es falla, se evalúa". Se implementa en `grade.py` (paso 04): consenso entre variantes → `ok~`; si no hay consenso → `review`. En código, una discrepancia entre variantes se marca para revisarla a mano.

**Checks:**
- Script de verificación: cada `evidence` existe y sus líneas están dentro del archivo en el commit fijo. Se revisó la primera línea de cada rango.
- Solo las preguntas `definition` (`q01`, `q02`) y `files` (`q12`, `q13`) nombran lo que buscan.

Docs: benchmarks.md — 14 preguntas de código y 3 web; las web se califican por consenso entre variantes, con la referencia fechada.
