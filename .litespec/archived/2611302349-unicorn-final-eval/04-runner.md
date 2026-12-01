# 04 Runner y corrector

**Resultado:** `bench/run.py` corre agentes × preguntas × variantes × corridas y deja resultados comparables. `bench/grade.py` califica. `bench/README.md` y `bench/RUN.md` explican todo.

## Contrato

- `python bench/run.py --agent <name> [--model M] [--variant native,mixed,unicorn] [--question ids] [--runs 3] [--timeout 600] [--unicorn <ruta>]`.
  - Por corrida: carpeta `bench/work/<id>/` con el prompt, la salida cruda, el transcript si el CLI lo da y `unicorn.log`.
  - Una fila en `bench/results/<fecha>-<agente>-<modelo>-<máquina>.csv`.
  - Antes de empezar: comprueba que `bench/llama.cpp` está en el sha fijado y que existe el índice de Unicorn (lo crea con `unicorn index` y anota el tiempo).
  - Corre las corridas en serie y alterna el orden de las variantes, para que la hora del servicio no favorezca a una.
- Columnas:
  - identificación: `date, machine, os, cpu, agent, agent_version, model, unicorn_version, corpus_commit, question, category, reproducible, variant, run`;
  - métricas: `ok, grade, tokens_in, tokens_out, tokens_cache, cost_usd, duration_s, turns, tool_calls, unicorn_calls, unicorn_chars, answer_file`.

  `grade` lo llena `grade.py`; lo que el CLI no informa queda vacío.
- `python bench/grade.py <csv>`:
  - por cada fila busca en la respuesta los valores y nombres de `facts` (sin distinguir mayúsculas y normalizando separadores) y las citas `archivo:línea` cerca de `evidence`;
  - marca `ok`, `partial` o `fail`, y `review` cuando aparece una `trap` o el resultado es dudoso;
  - `--review` muestra pregunta, hechos y respuesta para decidir a mano y guarda la decisión.
- `python bench/report.py <csv...>`: tabla por agente y variante con medianas de tokens, costo, tiempo y llamadas, y correctas sobre total. Las web van aparte en el mismo informe.
- `bench/README.md`: qué se mide y por qué; requisitos; pasos (fetch → run → grade → report); modo manual (prompts de `bench/prompts/` más la planilla `bench/manual-template.csv`); cómo sumar un agente; cómo leer los resultados.
- `bench/RUN.md`: consigna corta para que cualquier agente coordine una corrida, sin que su contexto entre en la medición.

## Tareas

- [x] `run.py`, `grade.py`, `report.py` (stdlib).
- [x] Parsers de métricas: `claude-json`, `codex-json`, `opencode-json` (según lo verificado en 03) y `none`.
- [x] `README.md`, `RUN.md`, `manual-template.csv`.
- [x] Tests rápidos de `grade.py` con respuestas de ejemplo (ok, partial, trap, no-evidence).

## Aceptación

- Corrida de humo: 1 pregunta × 3 variantes × 1 corrida con Claude Code produce 3 filas completas, y `grade.py` las califica igual que una revisión a mano.
- La búsqueda de rutas absolutas o nombres de usuario en `bench/` da cero resultados.

## Hecho (2026-11-30)

- `run.py`:
  - comprueba el corpus;
  - crea el índice una vez por commit en `bench/work/index/<sha12>/` con `UNICORN_INDEX_DIR`, fuera del corpus, para que grep y glob nativos no lo vean (41 s en esta máquina, guardado en `bench-index.json`);
  - rota el orden de las variantes y guarda `prompt.md`, `command.json`, `output.raw`, `answer.md` y `unicorn.log` por corrida;
  - escribe en el CSV `<fecha>-<agente>-<modelo>-<máquina>.csv`. La máquina es anónima: `windows-<hash6>`, o lo que diga `--machine`.
  - Opciones extra: `--bin`, `--questions`, `--no-web`, `--dry-run`, `--list-agents` y `--write-prompts`.
  - Columnas extra: `runner`, `exit_code` y `grade_note`.
- Parsers: `claude-json` (stream-json, evento `result` más los `tool_use`), `codex-json`, `opencode-json` y `none`.
- `grade.py`:
  - por respuesta: hechos, citas a ±10 líneas de la evidencia y trampas;
  - por grupo (misma pregunta y corrida): consenso en las web (`ok~` o `review`) y discrepancias en código, que `--review` muestra para confirmarlas;
  - `--test`.
- `report.py`: tabla por agente y modelo con una fila por variante (medianas), código y web aparte, y `--per-question`.
- `README.md`, `RUN.md` y `manual-template.csv`.

**Checks:**
- `python bench/grade.py --test`: 12/12 casos (ok, partial sin cita, partial, fail, trampa, vacía, no-evidence ok, trampa y fail, consenso web, sin consenso, discrepancia).
- Corrida de humo: `run.py --agent claude --model haiku --question q03 --runs 1` dio 3 filas completas. Resultado en `bench/work/smoke/`, fuera de git: no es un resultado publicable.

| Variante | Nota | Costo | Tiempo | Herramientas | Unicorn |
|---|---|---|---|---|---|
| native | ok | 0.0020 USD | 12.9 s | 1 (Grep) | 0 |
| mixed | ok | 0.0018 USD | 11.8 s | 1 | 0 (el agente eligió Grep) |
| unicorn | ok | 0.0035 USD | 15.2 s | 3 | 4 llamadas, 11 297 chars |

  `grade.py` las califica `ok`, igual que la revisión a mano de las tres respuestas: 32, `general.alignment` y citas en `gguf.h:44-46`.
- Búsqueda de rutas absolutas, nombre de usuario y hash de máquina en `bench/` (sin `llama.cpp/` ni `work/`): 0 en archivos del kit. Solo aparecen en los `*.local.*` privados preexistentes, ignorados por git.

**Agregado por el alcance final (2026-11-30):**
- `RUN.md` es un prompt para pegar: el agente se identifica (agente y modelo), lanza su propio CLI con `run.py`, pide OK con el costo estimado tras la prueba de una pregunta, califica y resume.
- `record.py` registra corridas del modo manual con los mismos datos de entorno.
- `report.py --csv` escribe la tabla central, con una fila por agente, modelo, tipo y variante.
- Probado con un CSV de copia: `record.py` agregó la fila (`minimax`, `exit_code=manual`), `grade.py` la calificó `ok` y la tabla central salió con 4 filas.

**Nota para quien publique:** las respuestas (`answer.md`) quedan en `bench/work/`, fuera de git. Si se publican los CSV con su evidencia, conviene copiar esas respuestas junto a `results/`.

Docs: benchmarks.md — flujo fetch → run → grade → report; métricas del CLI (`tokens_in` es la entrada sin caché); índice fuera del corpus; calificación con consenso para las web.
