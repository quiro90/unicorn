# Benchmark de agentes con Unicorn

Mide qué cambia cuando un agente de código tiene Unicorn: respuestas correctas, tokens, costo, tiempo y llamadas. Cualquiera puede correrlo con cualquier agente y modelo, en Windows, macOS o Linux.

- **Corpus:** [llama.cpp](https://github.com/ggml-org/llama.cpp) v1.1.0, commit fijo `1715275` ([`corpus.json`](corpus.json)).
- **Preguntas:** [`questions.json`](questions.json). Son 14 sobre el código, con la respuesta fijada antes de medir (`archivo:línea`, buscada sin Unicorn), y 3 web, que no son reproducibles y se informan aparte.
- **Variantes:** cada agente corre con el mismo modelo en tres variantes. Solo cambian las herramientas:

| Variante | Herramientas |
|---|---|
| `native` | Las del agente. Unicorn no está en el PATH. |
| `mixed` | Las del agente más Unicorn: la guía [`SKILL.md`](../skills/unicorn/SKILL.md) va en el prompt. Es el uso real. |
| `unicorn` | Solo Unicorn para buscar y leer. |

Cada fila se compara con la variante nativa del mismo agente y modelo. No es una carrera entre agentes. Se publica todo, también donde Unicorn empata o pierde.

## Requisitos

- `git` y Python 3.9 o posterior (solo biblioteca estándar).
- `unicorn` en el PATH, o la ruta con `--unicorn`.
- El CLI del agente, con sesión iniciada.

Todas las rutas son relativas a `bench/`. Los comandos se corren desde la raíz del repo.

## Pasos

```sh
python bench/fetch.py                                   # 1. corpus: ~195 MB, 4741 archivos, en bench/llama.cpp (fuera de git)
python bench/run.py --list-agents                       # 2. qué agentes responden
python bench/run.py --agent claude --model sonnet       # 3. 17 preguntas x 3 variantes x 3 corridas; califica e informa solo
python bench/grade.py bench/results/<archivo>.csv --review   # 4. cuando quieras: decidir a mano las dudosas
python bench/report.py bench/results/*.csv --per-question    # 5. tablas
python bench/report.py "bench/results/2*.csv" --csv bench/results/summary.csv   # tabla central
```

La tabla central (`summary.csv`) tiene una fila por agente, modelo, tipo de pregunta y variante. Se regenera con todos los CSV de `bench/results/`. Cada CSV identifica el agente, su versión, el modelo, la versión de Unicorn y la máquina.

Opciones útiles de `run.py`:
- `--question q01,q05` para correr algunas preguntas;
- `--variant native,unicorn` para elegir variantes;
- `--runs 1` para una corrida;
- `--no-web` para saltear las preguntas web;
- `--bin <ruta>` si el CLI no está en el PATH;
- `--timeout 600` en segundos;
- `--dry-run` muestra el plan y el primer comando sin correr.

Para un piloto: `--runs 1`. Si la cuota de un agente no alcanza para 3 corridas, se corre 1 y se anota.

### Qué hace `run.py`

1. Comprueba que `bench/llama.cpp` esté en el commit fijado.
2. Crea el índice de Unicorn una vez por commit en `bench/work/index/`, fuera del corpus, para que las búsquedas nativas no lo vean. Su tiempo queda en `bench-index.json` y no entra en las corridas.
3. Corre cada combinación en serie, con sesión nueva, y rota el orden de las variantes para que la hora del servicio no favorezca a ninguna.
4. Guarda todo en `bench/work/<id>/`: `prompt.md`, `command.json`, `output.raw` (transcript del CLI), `answer.md` y `unicorn.log`.
5. Al terminar, califica (`grade.py`) y deja el informe en un `.md` al lado del CSV. Si una corrida vuelve sin respuesta o sin métricas, la repite hasta 3 intentos (`--attempts`). Si fallan 3 preguntas seguidas (`--max-errors`), corta y dice dónde mirar. Lo que no se pudo medir no se anota: el mismo comando sigue desde donde quedó.
6. Agrega una fila a `bench/results/<fecha>-<agente>-<modelo>-<máquina>.csv`. La máquina es anónima (sistema más un hash del nombre del equipo) salvo que se pase `--machine`. Los archivos de distintas personas se suman sin pisarse.

Unicorn se da por un wrapper (`bench/bin/unicorn` y `unicorn.cmd`). Registra cada llamada en `unicorn.log` y ejecuta el binario real. Así se cuentan las llamadas con cualquier agente. En `native`, el runner saca Unicorn del PATH.

### Columnas

- Identificación: `date, machine, os, cpu, runner, agent, agent_version, model, unicorn_version, corpus_commit, question, category, reproducible, variant, run`.
- Métricas:
  - `tokens_in`, `tokens_out` y `tokens_cache` (lectura más escritura de caché);
  - `cost_usd` y `turns`;
  - `tool_calls`, todas las llamadas a herramientas;
  - `unicorn_calls` y `unicorn_chars`, del log del wrapper;
  - `duration_s`, medido por el runner;
  - `exit_code`.
- Nota: `ok`, `grade` y `grade_note`, que llena `grade.py`.

Las métricas salen del CLI del agente, no de lo que el agente dice. Lo que un CLI no informa queda vacío; no se estima. `tokens_in` es la entrada sin caché: Claude Code y Codex informan la caché aparte.

### Calificación

`grade.py` busca en la respuesta los valores y nombres de cada hecho (`facts[].match`). Ignora mayúsculas y normaliza los separadores. También busca una cita `archivo:línea` cerca de la evidencia (±10 líneas).

| Nota | Cuándo |
|---|---|
| `ok` | Tiene los hechos necesarios y la cita. |
| `partial` | Tiene la mitad de los hechos, o todos pero sin cita. |
| `fail` | Tiene menos de la mitad de los hechos. |
| `ok~` | Pregunta web con consenso: las variantes de la misma corrida coinciden en el dato clave. |
| `review` | Aparece una trampa, la respuesta está vacía o una pregunta web no tiene consenso. |

Las preguntas web cambian con el tiempo. Lo fijado en `questions.json` es una referencia con fecha. Si el dato cambió, no cuenta como falla: se compara entre variantes y, si no coinciden, se decide a mano.

En las preguntas de código el corpus está fijo, así que la respuesta no cambia. Igual, si una variante da `ok` y otra no, la otra queda marcada con `discrepancia` para confirmarla a mano. Eso protege de errores del corrector.

`--review` muestra las filas en `review` y las discrepancias. Lo que se decide a mano queda marcado con `*`. `python bench/grade.py --test` prueba el corrector.

## Agentes

[`agents.json`](agents.json) tiene una entrada por agente: el comando sin intervención, cómo recibe el prompt, los argumentos por variante y el lector de métricas.

| Agente | Estado (2026-11-30, Windows) |
|---|---|
| `claude` | Verificado: `claude -p --output-format stream-json`. Las herramientas se limitan por variante con `--tools` y `--allowedTools`, en modo `dontAsk`. |
| `codex` | `codex exec --json` con sandbox `read-only`. En Windows el sandbox puede fallar con el error `CreateProcessWithLogonW 1058` y el agente no puede correr comandos: quien corre elige otro modo de sandbox y lo anota. La regla de `unicorn` va en el prompt. |
| `opencode` | Verificado con `opencode/big-pickle` (gratis) en las 3 variantes: `opencode run --format json`. La app de escritorio trae el CLI en `resources/opencode-cli.exe`; se pasa con `--bin`. |
| `minimax` | MiniMax Code sin modo sin intervención verificado: se usa el modo manual. |
| `minimax-cli` | Verificado: `mcode exec --input - --output-format stream-json` (CLI oficial de npm, `@minimax-ai/code`). Corre sin TUI, con sesión nueva por corrida, y da `usage` real. El modelo va como `provider/model` (`minimax/MiniMax-M3.1-Flash`). Reusa el login de `~/.minimax`. El CLI no informa costo: `cost_usd` queda vacío. |
| `generic` | Plantilla para cualquier comando que reciba el prompt y escriba la respuesta. Las métricas del CLI quedan vacías. |

Para sumar un agente, copiá `generic` con otro nombre y ajustá `bin`, `run`, `prompt` y `model_args`. Si el CLI emite JSON, se puede agregar su lector en `PARSERS` de `run.py`.

Notas para leer los resultados:
- Los agentes cargan las instrucciones del corpus (`CLAUDE.md`, `AGENTS.md` de llama.cpp) y las globales de quien corre. Son iguales en las tres variantes.
- En `unicorn`, Claude Code solo puede ejecutar `unicorn`. En los demás agentes la regla está en el prompt y se revisa en `output.raw`.
- En Windows, `minimax-cli` no tiene allowlist de comandos: la herramienta `bash` es PowerShell. En la variante `unicorn` la restricción es del juego de herramientas (solo `bash`), no de los comandos, así que se revisa en `output.raw`, igual que con `codex` y `opencode`.
- En Windows los shims de npm (`codex`, `mcode`) son `.cmd`. El runner los invoca directamente, sin envolverlos con `cmd /c`: cmd.exe parte la línea de comandos en el primer espacio cuando la ruta tiene espacios (`"C:\Users\Juan" no se reconoce como un comando`).
- Las tres variantes no intercambian el mismo volumen de contexto: Unicorn devuelve resultados ordenados con su código (hasta ~1.100 tokens por llamada) mientras que `grep` nativo devuelve solo las líneas que matchean. Por eso `tokens_cache` y `tokens_out` pueden subir mucho aunque la respuesta sea igual. Para comparar, mirar `unicorn_chars` contra el texto que el agente recibió.
- En Windows la herramienta `bash` es PowerShell: un `|` dentro de un regex lo toma como pipe y la llamada falla antes de llegar a Unicorn (queda contada en `tool_calls` pero no en `unicorn_calls`).

## Modo manual

Sirve para agentes sin modo sin intervención (apps de escritorio, interfaces web):

1. `python bench/run.py --write-prompts` deja los prompts en `bench/prompts/<variante>/<id>.md`. Ya vienen armados.
2. Por cada corrida, abrí una sesión nueva con el directorio de trabajo en `bench/llama.cpp`. En `native`, sin Unicorn. En `mixed` y `unicorn`, con `bench/bin` primero en el PATH, `UNICORN_BIN` apuntando al unicorn real, `UNICORN_BENCH_LOG` a un archivo de log y `UNICORN_INDEX_DIR` a `bench/work/index/<commit>`. Pegá el prompt.
3. Guardá la respuesta en un archivo y registrala con `python bench/record.py --agent <agente> --model <modelo> --question <id> --variant <variante> --answer <archivo> --duration <s>`. Sumá los números que muestre la interfaz (`--tokens-in`, `--cost`, ...) y `--unicorn-log` si usaste el wrapper. Lo que la interfaz no muestre queda vacío. [`manual-template.csv`](manual-template.csv) tiene las columnas por si preferís llenar el CSV a mano.
4. Después, `grade.py` y `report.py` como en el modo automático.

## Coordinar con un agente

[`RUN.md`](RUN.md) trae un prompt para pegarle al agente que querés medir. El agente se identifica (agente y modelo), lanza su propio CLI con `run.py`, califica y resume. Cada uno suma sus filas a `bench/results/`, y la tabla central se regenera con todos. Las mediciones no se contaminan: cada agente medido corre como un proceso aparte, con sesión nueva.

## Archivos

| Ruta | Qué es |
|---|---|
| `corpus.json`, `fetch.py` | Corpus fijado y su descarga. |
| `questions.json` | Preguntas, hechos, trampas y evidencia. |
| `prompts/template.md`, `prompts/variants/` | Plantilla del prompt y bloque de cada variante. |
| `prompts/<variante>/<id>.md` | Prompts armados para el modo manual. |
| `agents.json` | Cómo se corre cada agente. |
| `bin/` | Wrapper de Unicorn que registra las llamadas. |
| `run.py`, `grade.py`, `report.py` | Runner, corrector e informe con la tabla central. |
| `record.py` | Registro de corridas del modo manual. |
| `results/` | CSV de las corridas, uno por agente, modelo y máquina. |
| `v0.1.2/` | Corridas de desarrollo con Unicorn 0.1.2. No son resultados definitivos ([resumen](../.litespec/docs/bench-dev/v0.1.2.md)). |
| `v0.1.3/` | Prueba básica de `unicorn-lean-output` (Sonnet, 1 corrida). No es definitiva ([resumen](../.litespec/docs/bench-dev/v0.1.3.md)). |
| `work/`, `llama.cpp/` | Temporales y corpus, fuera de git. |

El bench de desarrollo anterior, sobre un repo privado, está archivado en [`.litespec/docs/bench-dev/`](../.litespec/docs/bench-dev/BENCHMARKS.md).
