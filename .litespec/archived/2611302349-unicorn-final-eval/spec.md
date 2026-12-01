# unicorn-final-eval

**Estado:** done (2026-11-30). Archivado con autorización del usuario: "se hizo el unicorn-final-eval… no lo archivamos… ya se hicieron pruebas, ya estoy en otro spec".

**Implementación autorizada** (2026-11-30): pasos 00 a 04, pedidos por la sesión coordinadora del usuario. Incluye una corrida de humo; no incluye el piloto ni las corridas completas (05–06) ni commits. Hubo una ampliación a 05–07 por la sesión coordinadora. El lanzamiento del piloto lo frenó el control de permisos, porque gasta la cuota del usuario, y se le preguntó.

**Alcance final** (usuario, 2026-11-30): "la publicación de resultados en verdad es independiente a cada modelo y agente, no es algo del spec… acá era solo hacer las pruebas y preparar todo". El usuario lanza cada agente con el prompt de `bench/RUN.md` y "cada uno suma sus registros… a una tabla central marcando qué modelo mide, qué agente se usa".
- Se sacaron del spec el piloto, las corridas y la publicación (antes pasos 05–07).
- En su lugar, la preparación suma el prompt para pegar (`RUN.md`), `record.py` para el modo manual y la tabla central (`report.py --csv`).

## Objetivo

Un kit de medición en `bench/` que cualquier agente con cualquier modelo pueda ejecutar. Mide qué cambia cuando el agente tiene Unicorn: respuestas correctas, tokens, costo, tiempo y llamadas. Los resultados se publican, también los casos donde Unicorn no gana. El objetivo del usuario es mostrar a Unicorn de buena forma sin desmerecer a nadie.

Fuera de alcance:
- cambios a Unicorn (si la medición muestra algo para mejorar, va en otro cambio);
- el corpus personal pixan_art (`unicorn-bench-dev` sigue privado, fuera del repo);
- sugerencias en la salida (`TRY:` de flags, idea anotada en `index.md`).

## Acuerdo (usuario, 2026-11-30)

- Pedido: "creemos el spec, veamos qué pruebas podemos hacer, diseñemos prompts… las instrucciones deberían ser suficientemente claras… para definir las pruebas, preguntas y desde cualquier agente con modelo poder ejecutar esas instrucciones y que mida".
- **Agentes** a probar: Claude Code, Codex, opencode (modelo gratuito u Ollama Cloud) y MiniMax Code. GLM ya no está disponible. Interesan sobre todo los agentes sin búsqueda indexada propia.
- **Ubicación:**
  - el kit nuevo va en la raíz de `bench/`, sin subcarpeta `eval/`;
  - solo lo específico va en subcarpeta, como el proyecto descargado `bench/<proyecto>`, que queda fuera de git;
  - las pruebas y sus resultados se suben.
- **Bench de desarrollo:** se mueve a `.litespec/docs/bench-dev/` (archivado, público, "no es lo principal"). `bench/fixtures-basic.json` pasa a `tests/fixtures/basic-queries.json`.
- **Corpus:** llama.cpp, descargado en un commit fijo a `bench/llama.cpp/`. pixan_art no se usa: es un proyecto personal.
- **Variantes:** las tres, en cada agente:
  1. **nativo**: solo las herramientas del agente;
  2. **nativo+Unicorn**: sus herramientas más Unicorn, que es el uso real;
  3. **solo Unicorn**: búsqueda solo con Unicorn.
- **Web:** las preguntas web se mezclan con las de código en el mismo archivo, separadas y marcadas como no reproducibles (dependen de la red y de la información del momento).
- **Ejecución:** un runner lanza cada agente sin intervención y toma las métricas del propio CLI. Para los agentes que no se pueden automatizar hay un modo manual documentado. Motivo: el agente que coordina contaminaría el contexto, y los agentes informan mal sus propios tokens.
- **LiteSpec:** spec corto más el kit ("me convenciste").

## Hallazgos

- `bench/` versionado hoy:
  - `BENCHMARKS.md`, `fixtures-basic.json`, `prompt-agente.md`, `prompt-contexto.md`, `visible.py`;
  - `results/agentes.csv`, `results/contexto-A.csv`, `results/contexto-B.csv`, `results/contexto-base.csv`, `results/eval-lexico.csv`.
- `bench/fixtures-basic.json` lo usan el test `crates/unicorn-cli/tests/search.rs` (`../../bench/fixtures-basic.json`) y el texto de ayuda de `EvalArgs` (`main.rs`, "ver `bench/`"). `.gitignore` tiene `bench/*.local.*`.
- `.litespec/docs/benchmarks.md` y `README*.md` enlazan a `bench/`.
- CLIs en esta máquina (2026-11-30): `claude` 2.1.332 y `codex-cli` 0.172.0 en el PATH. opencode, Ollama y MiniMax Code están instalados según el usuario, pero no aparecen en el PATH de Git Bash: hay que verificarlo en el paso 03.
- El protocolo de desarrollo (`unicorn-bench-dev`: wrapper que registra cada llamada, prompt con reglas, calificación por datos fijados) se reutiliza como base.

## Portabilidad (usuario, 2026-11-30)

"Hay que pensar como en otro agente, en otro entorno, con otro modelo… si alguien corre las pruebas en X entorno, X pruebas, X PC, debería poder."

- **Nada de esta máquina en el kit.** No se escriben rutas absolutas ni nombres de usuario. El kit no depende de `unicorn-bench-dev` ni de esta sesión. Todas las rutas son relativas a `bench/` o salen de la configuración.
- **Multiplataforma:** Windows, macOS y Linux, con Python 3 de biblioteca estándar y sin dependencias. La descarga del corpus usa `git`. Unicorn se toma del PATH o de `--unicorn <ruta>`.
- **Agentes como configuración:** `bench/agents.json` trae un ejemplo por agente con su comando sin intervención, cómo se le da Unicorn (MCP o skill en el prompt) y cómo se leen sus métricas. Sumar un agente nuevo es agregar una entrada; con un adaptador genérico ("comando que recibe el prompt y devuelve texto"), las métricas que no informe quedan vacías.
- **Registro del entorno:** cada corrida guarda el sistema operativo, la CPU, la versión de Unicorn, la versión del agente, el modelo, el commit del corpus, la fecha y quién corrió (opcional). Los resultados de distintas personas se suman sin pisarse: `bench/results/<fecha>-<agente>-<modelo>-<máquina>.csv`.
- **Cualquier agente puede coordinar:** `bench/RUN.md` es una consigna corta para pegarle a un agente ("prepará el corpus, corré `run.py` con tal agente y modelo, corregí, resumí"). Las mediciones las hace igual el runner, porque cada agente medido corre como un proceso aparte, así que quien coordina no contamina nada.
- **Modo manual:** los prompts quedan escritos tal cual en `bench/prompts/` para pegarlos en cualquier interfaz, con una planilla CSV para anotar los números a mano.

## Decisiones compartidas

- **Mismo modelo dentro de cada agente.** Las variantes de un agente solo cambian las herramientas. No se compara un agente contra otro como si fuera una carrera: cada fila se compara con su propia variante nativa.
- **Respuestas fijadas antes de medir:** se buscan con herramientas nativas (lectura del código en el commit fijo), antes de cualquier corrida con Unicorn, y se registran con `archivo:línea`.
- **Métricas del CLI, no del agente:** tokens de entrada, salida y caché, costo si el CLI lo informa, tiempo, turnos y uso de herramientas. Las llamadas a Unicorn salen del log de su wrapper. Lo que un CLI no informe queda vacío; no se estima a ojo.
- **Corrida limpia:** sesión nueva por corrida, sin memoria ni índice compartido entre variantes. El índice de Unicorn está construido antes y su tiempo se informa aparte.
- **Publicar todo:** tablas por agente con cada pregunta y las medianas, incluso donde Unicorn empata o pierde, con una nota de lectura honesta.
- **Corridas (las hace el usuario, fuera de este spec):** 3 por pregunta, variante y agente. Si la cuota de un agente no alcanza, se corre 1 y se anota.

## Continuidad

- `new`: el kit en `bench/` (README, preguntas, prompts, agentes, runner, corrector, resultados). `replace`: el contenido actual de `bench/` pasa a `.litespec/docs/bench-dev/` sin cambios de contenido, más una nota de "desarrollo" que ya tiene.
- Compatibilidad `required`: `unicorn eval` y el test que usa `fixtures-basic.json` siguen andando con la ruta nueva; los enlaces de docs y README se reparan.

## Aceptación global

- Portabilidad: en una carpeta limpia del repo, sin nada de esta máquina, `python bench/fetch.py` y `python bench/run.py --agent claude ...` funcionan con solo `git`, Python 3, `unicorn` y el CLI del agente. Se comprueba con `grep` de rutas absolutas o nombres de usuario en `bench/`: cero resultados.
- `bench/README.md` alcanza para que otra persona o agente corra la medición: preparar el corpus, correr un agente, corregir y leer los resultados. También explica el modo manual.
- `python bench/run.py --agent claude --variant native --question <id> --runs 1` produce una fila con métricas del CLI y la respuesta guardada; `bench/grade.py` la califica.
- Cada agente suma sus filas a `bench/results/` (por CLI con `run.py` o a mano con `record.py`), y `report.py --csv` arma la tabla central por agente, modelo y variante.
- fmt, clippy (también `--no-default-features`), `cargo test --workspace` en verde tras mover `fixtures-basic.json`.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Bench de desarrollo archivado](00-bench-dev.md) | none | done |
| [01 Corpus llama.cpp fijado](01-corpus.md) | 00 | done |
| [02 Preguntas y respuestas fijadas](02-preguntas.md) | 01 | done |
| [03 Prompts, variantes y agentes](03-prompts-agentes.md) | 02 | done |
| [04 Runner y corrector](04-runner.md) | 03 | done |

## Verificación global

Resultado (2026-11-30, pasos 00–04):
- `cargo fmt --check` en verde (se formateó una línea de `search.rs`).
- `cargo clippy --workspace --all-targets -D warnings` y lo mismo con `--no-default-features`: sin avisos.
- `cargo test --workspace` en verde.
- `python -I bench/run.py --help`, `grade.py --test` (12/12) y la corrida de humo con Claude Code (ver paso 04).
- Enlaces relativos: 0 rotos.
- Rutas de esta máquina en el kit: 0.

Plan original:

fmt, clippy (también `--no-default-features`), `cargo test --workspace` después del paso 00. Desde el 04: `python -I bench/run.py --help` y una corrida de prueba del corrector sobre una respuesta conocida.

## Ajuste posterior al paso 04 (usuario, 2026-11-30)

Los agentes se frenaban a pedir OK ("yo quiero que ejecuten todo de un tirón… sin yo tener que intervenir tanto") y a veces volvían sin costo ni métricas ("que reintenten… si falla 1 o 2 veces"). Cambios, en el commit `1302a36`:
- `run.py` corre sin preguntar. Si una corrida vuelve sin respuesta o sin métricas, reintenta hasta 3 veces (`--attempts`); un timeout cuenta como medición. Lo que no se pudo medir no se anota y el mismo comando retoma desde donde quedó. Corta tras 3 preguntas seguidas sin medición (`--max-errors`). Al terminar califica y deja el informe `.md` junto al CSV.
- `RUN.md` arranca por la terminal, sin agente coordinador. El prompt para agentes ya no tiene pausas y pide lanzar `run.py` en segundo plano.
- Se probó con Claude Haiku (corrida, calificación, informe y reanudación) y con un CLI roto (3 intentos por pregunta y corte con código 2).

## Cierre (2026-11-30)

- Verificación: la global de arriba más el ajuste posterior. Los pasos 00–04 están en `done`; las corridas por agente quedaron fuera del alcance, por decisión del usuario.
- Docs: `.litespec/docs/benchmarks.md` (kit, flujo y enlace a este spec archivado) y `.litespec/docs/index.md` (ítem 7 hecho). El detalle de uso vive en `bench/README.md` y `bench/RUN.md`.
- Limitaciones:
  - el sandbox de Codex en Windows lo decide quien corre;
  - MiniMax Code va por CLI (`minimax-cli`) o en modo manual;
  - en agentes con Unicorn por MCP global, revisar `unicorn_calls` en `native`.
