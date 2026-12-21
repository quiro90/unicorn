# Relación de archivos

Unicorn aprende qué archivos se usan o cambian juntos y cuáles se abren tras una búsqueda, por proyecto, en `~/.unicorn/memory/`. Una búsqueda puede sugerir rutas en `-- often used with:`. En el Manager es la página **Relación de archivos**.

Siempre activa: no se apaga, se vacía (o se excluye un proyecto) desde el Manager. No usa LLM ni guarda texto de conversaciones: solo rutas relativas, pesos, contadores y huellas de palabras (hashes, como `stats.json`).

## Dónde y qué

`~/.unicorn/memory/` (`unicorn-core/src/memory/`):

| Archivo | Qué es | Quién escribe |
|---|---|---|
| `relations.db` | SQLite (WAL, `auto_vacuum = INCREMENTAL`, `user_version` 1; otra versión se descarta). La apertura, la versión y las transacciones están en `db.rs` (`Store`); el esquema y las consultas, en `store.rs` | exploración e integración |
| `events.jsonl` | registro de eventos (`search`, `open`, `edit`), una línea por evento, solo agregar, tope 8 MB | Unicorn y el hook, en caliente |
| `explore.json`, `explore.lock` | avance y PID de la exploración | exploración |

Tablas (`store.rs`): `projects` (raíz con la regla de `stats::project_root`, excluido, fecha de exploración, último commit), `files` (ruta relativa con `/`), `pairs` (par no ordenado: `git`, `used`, `ignored`, `seen`, `shown`, `last_use`), `terms` (hash de palabra de una búsqueda → archivo en que terminó) y `sources` (offset y hash de los primeros 4 KB de cada historial).

**Puntaje** `git + 2·used − ignored`. Un commit suma `1/(n−1)` a cada par de sus archivos (más de 50 archivos: se ignora). Un turno o período de trabajo suma 1 a cada par de archivos tocados (más de 20: se ignora).

**Olvido por uso, no por fecha.** Al integrar, los pares no usados de un proyecto **con actividad** se multiplican por 0,98 y los que quedan bajo 0,05 se borran; un proyecto quieto no pierde nada. Tope `[memory] relations_mb` (300 por defecto, entre 300 y 1024): al pasar el 90 % se borran los pares de menor puntaje hasta el 75 % y se devuelve el espacio.

## Exploración (`unicorn memory explore`, desde el Manager)

Proceso aparte, uno a la vez, con prioridad baja (lo lanza el Manager desprendido). Fases: integrar eventos; **agentes** (`history.rs`, desde la carpeta personal `index::os_home`: Claude Code en `~/.claude*/projects/*/*.jsonl`, todos los perfiles; Codex en `~/.codex*/sessions/`, todos los perfiles (`history::discover_for_files`; otros agentes no se leen); por turno, solo rutas de archivos que existen y la huella de la búsqueda previa; las copias `api-request-blob` se saltean); **proyectos**; **Git** (`git log --name-only --no-merges` desde el último commit visto, la primera vez hasta 5.000); **limpieza** (archivos y raíces que ya no existen se borran con sus relaciones; proyectos vacíos también); **guardado** (tope). Guarda en lotes cortos (cada historial o 500 commits): si se corta, lo guardado queda bien y la próxima retoma desde los offsets y commits anotados. Explorar dos veces no suma dos veces.

**Límite:** no mira `$CODEX_HOME` fuera de `~/.codex*`.

## En caliente

- **Eventos:** después de responder, el CLI anota los archivos que mostró una búsqueda (con su huella y lo sugerido) y los que leyó una lectura (`cat`, `head`, `sed -n`…), con la misma interpretación de archivos, opciones y atajos (`split_target`) que usa la ejecución. El hook de Claude Code anota `Edit`, `Write`, `MultiEdit` y `NotebookEdit` sin cambiar nada; `Read` no, porque el proceso del hook cuesta ~85 ms por llamada en Windows (las lecturas se aprenden de la exploración y de `unicorn cat`). Nunca se abre la base.
- **Integración** (`events.rs`): la hace el daemon `unicorn engine` al cerrarse por inactividad (si no hay exploración) y la exploración al empezar. La mecánica de lotes está en `batch.rs`: el registro se renombra a `<registro>.<pid>-<hora>.jsonl`, el lote se aplica en una transacción que anota su nombre en la tabla `batches` y el archivo se borra después del `commit`. Si el proceso se corta, el lote queda en disco y se retoma; si ya se había guardado, no se vuelve a contar; uno ilegible no se borra. Eventos del mismo proyecto a menos de 10 minutos son un período: los archivos abiertos o editados se relacionan; una búsqueda termina en lo que mostró y después se abrió (o en lo primero que se abrió); una sugerencia no seguida suma `ignored`.
- **Línea** (`suggest.rs`, solo búsquedas `rg`/`grep`/`Select-String` con resultado bueno, después de `-- related:`): candidatos de búsquedas parecidas (usadas 2 veces o más) y vecinos de los 3 primeros archivos mostrados (vistos en 2 commits o turnos y puntaje ≥ 1). Se descartan los que no existen, ya están en la salida o en `-- related:`, o ya se le sugirieron a ese agente dentro de la ventana de la [memoria corta](#memoria-corta-memoryrecentrs-agentrs). **Verificación:** el candidato tiene que compartir `--words`/`--weight` (o, sin ellas, una palabra del patrón de 3 letras o más) en su ruta o en sus primeros 4 KB (primero la ruta); se comprueban como mucho 6. Hasta 3 archivos. La base se abre **solo lectura** (una conexión de escritura crea y borra el WAL en cada consulta) con espera de 20 ms; en WAL la lectura no espera a quien escribe. Si algo falla, no hay línea. Lo sugerido se anota (memoria corta y evento de búsqueda) solo si el anexo entró en la página: `page::lines` lo devuelve en `LinesPage.suggested` y `Paging::lines` lo anota una vez, junto con los archivos de la etapa alta.

## Memoria corta (`memory/recent.rs`, `agent.rs`)

Qué rutas recibió cada agente en cada proyecto durante `[memory] recent_secs` (120 s por defecto, de 30 a 900; Avanzado › Archivos y búsqueda). Si el agente vuelve a buscar dentro de la ventana, casi siempre es porque no le alcanzó: ve primero lo que no vio.

- **Clave:** raíz del proyecto + identidad del agente; las rutas se guardan relativas a la raíz, así una búsqueda desde una subcarpeta reconoce lo entregado desde otra. Sin identidad, solo el proyecto.
- **Identidad** (`agent::identity`): `CLAUDE_CODE_SESSION_ID` si existe; si no, el primer ancestro que no es shell, envoltorio ni `unicorn` (`proc:nombre:pid:inicio`; la hora de inicio evita confundir un PID reutilizado). Cada comando corre en un shell nuevo, pero el agente vive toda la sesión. En Windows sale de una foto de procesos (~10 ms, solo sin la variable); en Linux de `/proc/<pid>/stat`; en macOS de `proc_pidinfo`. Solo hace falta la hora de inicio del agente: un shell intermedio que no deja leerla (uno elevado en Windows) se saltea igual. Si la identidad no sale (sin variable, árbol ilegible o más de 16 saltos), la clave queda solo con el proyecto: nada se bloquea, solo deja de distinguir agentes.
- **Qué guarda** (`tmp/recent.json`, hasta 2.000 entradas): `kind` `shown` (lo que quedó a la vista en una página) o `suggested` (lo de `-- often used with:`, solo si la línea entró en la página), la ruta y la hora. Nunca texto.
- **Búsquedas** (`run::demote`, `rg`/`find`/`ls`/… con salida de archivos, coincidencias o conteos; las lecturas no): lo ya visto baja al final en su orden y la página empieza con `-- N files already shown 40 s ago, now last: a, b, c (+N)`. Si no hay nada nuevo: `-- no other results than those shown …; change the pattern, the folder or --words` y la página de siempre.
- **`post-tool`** ([hook.md](hook.md)): lo ya visto sale de la salida antes de paginarla.
- **Sugerencias:** una ruta ya sugerida a ese agente no se repite dentro de la ventana; la sugerencia solo lee, y la búsqueda anota lo mostrado y lo sugerido en una sola escritura.
- En los tests del núcleo cada búsqueda es otro agente y el archivo es temporal; los de la CLI usan `UNICORN_HOME` y fijan la sesión con `CLAUDE_CODE_SESSION_ID`.

## Manager

El Manager no abre la base: usa `unicorn memory status|list|forget|exclude` (JSON, `cli/src/memory.rs`). `forget` y `exclude` aceptan varios `--project` y los cambian en una transacción; borrar un proyecto excluido también le quita la exclusión. Vaciar es `memory::forget_all`: la base y los eventos pendientes, también los ya renombrados por una integración. La pantalla está en [instalador.md](instalador.md).

## Medición

`unicorn admin memory-eval [--days N]` (`memory::eval::evaluate` y `render`): aprende de los historiales anteriores al corte y, en cada turno posterior con 2 archivos o más, mira si lo que sugeriría a partir del primero incluye alguno de los siguientes (sin la verificación por contenido). Hay [resultados antiguos](benchmarks.md#resultados-antiguos).
