# Memorias

Dos memorias locales en `~/.unicorn/memory/`: la **de archivos** (siempre activa, sin LLM) y la **de sesiones** (opcional, con un LLM local en segundo plano).

# Memoria de archivos

Unicorn recuerda qué archivos **se usan juntos** y en qué archivo **terminan las búsquedas**. Cuando una búsqueda tiene que ver, agrega una línea al pie: `-- often used with: a.rs, b.ts`. Siempre activa: no se apaga, se vacía. No usa LLM ni guarda texto de conversaciones, solo rutas relativas, pesos, contadores y huellas de palabras (hashes, como `stats.json`). La memoria de sesiones va [más abajo](#memoria-de-sesiones).

## Dónde y qué

`~/.unicorn/memory/` (`unicorn-core/src/memory/`):

| Archivo | Qué es | Quién escribe |
|---|---|---|
| `relations.db` | SQLite (WAL, `auto_vacuum = INCREMENTAL`, `user_version` 1; otra versión se descarta) | exploración e integración |
| `events.jsonl` | registro de eventos (`search`, `open`, `edit`), una línea por evento, solo agregar, tope 8 MB | Unicorn y el hook, en caliente |
| `explore.json`, `explore.lock` | avance y PID de la exploración | exploración |

Tablas (`store.rs`): `projects` (raíz con la regla de `stats::project_root`, excluido, fecha de exploración, último commit), `files` (ruta relativa con `/`), `pairs` (par no ordenado: `git`, `used`, `ignored`, `seen`, `shown`, `last_use`), `terms` (hash de palabra de una búsqueda → archivo en que terminó) y `sources` (offset y hash de los primeros 4 KB de cada historial).

**Puntaje** `git + 2·used − ignored`. Un commit suma `1/(n−1)` a cada par de sus archivos (más de 50 archivos: se ignora). Un turno o período de trabajo suma 1 a cada par de archivos tocados (más de 20: se ignora).

**Olvido por uso, no por fecha.** Al integrar, los pares no usados de un proyecto **con actividad** se multiplican por 0,98 y los que quedan bajo 0,05 se borran; un proyecto quieto no pierde nada. Tope `[memory] relations_mb` (300 por defecto, entre 300 y 1024): al pasar el 90 % se borran los pares de menor puntaje hasta el 75 % y se devuelve el espacio.

## Exploración (`unicorn memory explore`, desde el Manager)

Proceso aparte, uno a la vez, con prioridad baja (lo lanza el Manager desprendido). Fases: integrar eventos; **agentes** (`history.rs`, desde la carpeta personal `index::os_home`: Claude Code en `~/.claude*/projects/*/*.jsonl`, todos los perfiles; Codex en `~/.codex/sessions/`; por turno, solo rutas de archivos que existen y la huella de la búsqueda previa; las copias `api-request-blob` se saltean); **proyectos**; **Git** (`git log --name-only --no-merges` desde el último commit visto, la primera vez hasta 5.000); **limpieza** (archivos y raíces que ya no existen se borran con sus relaciones; proyectos vacíos también); **guardado** (tope). Guarda en lotes cortos (cada historial o 500 commits): si se corta, lo guardado queda bien y la próxima retoma desde los offsets y commits anotados. Explorar dos veces no suma dos veces.

**Excepción:** de Codex se lee solo `~/.codex/sessions/` (`history.rs`), aunque el Manager instala en `$CODEX_HOME` y en todos los perfiles `~/.codex*`; de Claude Code, todos los perfiles.

## En caliente

- **Eventos:** después de responder, el CLI anota los archivos que mostró una búsqueda (con su huella y lo sugerido) y los que leyó una lectura (`cat`, `head`, `sed -n`…). El hook de Claude Code anota `Edit`, `Write`, `MultiEdit` y `NotebookEdit` sin cambiar nada; `Read` no, porque el proceso del hook cuesta ~85 ms por llamada en Windows (las lecturas se aprenden de la exploración y de `unicorn cat`). Nunca se abre la base.
- **Integración** (`events.rs`): la hace el daemon `unicorn engine` al cerrarse por inactividad (si no hay exploración) y la exploración al empezar. Renombra el registro antes de leerlo y lo borra después de guardar. Eventos del mismo proyecto a menos de 10 minutos son un período: los archivos abiertos o editados se relacionan; una búsqueda termina en lo que mostró y después se abrió (o en lo primero que se abrió); una sugerencia no seguida suma `ignored`.
- **Línea** (`suggest.rs`, solo búsquedas `rg`/`grep`/`Select-String` con resultado bueno, después de `-- related:`): candidatos de búsquedas parecidas (usadas 2 veces o más) y vecinos de los 3 primeros archivos mostrados (vistos en 2 commits o turnos y puntaje ≥ 1). Se descartan los que no existen, ya están en la salida o en `-- related:`, o se sugirieron en el proyecto en los últimos 10 minutos (`tmp/memory-shown.json`). **Verificación:** el candidato tiene que compartir `--words`/`--weight` (o, sin ellas, una palabra del patrón de 3 letras o más) en su ruta o en sus primeros 4 KB (primero la ruta); se comprueban como mucho 6. Hasta 3 archivos. La base se abre **solo lectura** (una conexión de escritura creaba y borraba el WAL en cada consulta) con espera de 20 ms; en WAL la lectura no espera a quien escribe. Si algo falla, no hay línea.

## Manager

El Manager no abre la base: usa `unicorn memory status|list|forget|exclude` (JSON, `cli/src/memory.rs`). Vaciar es `memory::forget_all`: la base y los eventos pendientes, también los ya renombrados por una integración. La pantalla está en [instalador.md](instalador.md).

## Medición

`unicorn admin memory-eval [--days N]` (`memory::eval::evaluate` y `render`): aprende de los historiales anteriores al corte y, en cada turno posterior con 2 archivos o más, mira si lo que sugeriría a partir del primero incluye alguno de los siguientes (sin la verificación por contenido). Resultados en [bench/dev/memoria.md](../../bench/dev/memoria.md).

# Memoria de sesiones

Opcional (`[sessions] enabled`, la activa el Manager). Un LLM local, **Gemma 4 E4B Q5_K_M** con `llama-server` (llama.cpp), lee en segundo plano los historiales de Claude Code y Codex y escribe lo que se decidió, propuso, hizo, descartó o quedó pendiente, en Markdown por tema. En caliente no hay LLM: `unicorn recall "tema"` lee lo guardado. Diseño y mediciones en el [spec](../specs/2612041421-unicorn-memoria-sesiones/spec.md) (paso 00).

## Corrida (`unicorn memory sessions`, la lanza la tarea programada)

`sessions/run.rs`: una a la vez (`sessions.lock` con PID). Sale enseguida si está apagada, si faltan `server` o `model` (`disabled`), con batería < 30 % o RAM libre < modelo + 1 GB (`skipped`), o si no hay nada listo (`idle`, < 1 s).

1. **Explorar** (`history.rs read_lines`, `transcript.rs`): por historial, tamaño, fecha y hash del comienzo; se lee desde el offset guardado. Los mensajes ya vistos (hash de rol, fecha y texto) se saltean: los historiales se releen al reanudar. Se quitan herramientas, razonamiento y bloques `<system-reminder>` y similares.
2. **Bloques** (`block.rs`): hasta 6.000 palabras. Un bloque está listo si la sesión lleva 10 min quieta, si junta 6.000 palabras (solo bloques completos) o si lo pendiente tiene más de 4 h.
3. **Lote:** hasta 20 bloques o 30 min, del historial más reciente al más viejo y en orden dentro de cada uno. `llama-server` se levanta una vez por corrida con prioridad baja (`server.rs`: `BELOW_NORMAL` en Windows, `nice` en Unix), `-c 16384`, `-np 1` y los `args` calibrados.
4. **Extraer** (`pipeline.rs`, `extract.rs`): las respuestas largas de la IA (> 300 palabras) se acortan con `distill` (el mismo extractor que la web): comienzo y cierre enteros y, del medio, lo relevante al mensaje del usuario. El texto del usuario no se toca. El modelo responde `# tema`, `- idea` (una línea por idea, con su estado) y `Tags:`, o `nothing`. Los fragmentos entre backticks se comprueban contra la entrada: los que no aparecen quedan marcados `unverified`. Un reintento si el pedido falla; dos bloques fallidos seguidos cortan la corrida.
5. **Guardar** (`topics.rs`, una transacción por bloque): la nota se une al tema del proyecto con puntaje 0,7·coseno Blink + 0,3·tags compartidos ≥ 0,5; si no, tema nuevo. Una línea nueva reemplaza a una vieja del mismo tema con coseno ≥ 0,85 (la vieja queda marcada `replaced`). Se avanza el offset solo con el bloque guardado.

## Base (`memory/sessions.db`, `store.rs`)

SQLite como la de archivos. Tablas `projects`, `sources` (offset y hash por historial), `seen` (hashes de mensajes), `topics` (título, tags, vector), `notes` (agente, sesión, fecha, fragmentos sin respaldo), `lines` (texto, vector, `replaced`), `events` (interés) y `state` (reloj del proyecto, última corrida, pendientes). `sessions-events.jsonl`: los temas que mostró `recall`, que la corrida integra como `retrieved` o `used`.

**Interés** por tema: trabajado 3, ampliado 2, usado 1,5, mostrado 0,3 (tope 1), uno por tipo y sesión, con vida media de 200 bloques del reloj del proyecto. Piso 1 si una línea vigente dice decidido o pendiente. **Tope** `[sessions] budget_mb` (500, entre 300 y 3072): al pasar el 90 % se borran primero las líneas reemplazadas y después los temas de menor interés (los sin piso primero) hasta el 75 %.

## En caliente

- `unicorn recall "tema" [--project R | --all] [--history]` (`recall.rs`): hasta 3 temas con puntaje ≥ 0,35 (léxico ≥ 0,5 sin Blink), tope 600 tokens; cada línea con fecha y marcas `(replaced)` y `(unverified)`. Es una pista: el agente verifica en el código.
- **Línea de inicio** (hook, `SessionStart`): si está activada y el proyecto tiene temas con algo decidido o pendiente, `-- session memory: open items in "X"; run unicorn recall "<topic>"`.

## Manager y medición

El Manager usa `unicorn memory sessions-status|sessions-list|sessions-topic|sessions-forget|sessions-exclude|sessions-calibrate` (JSON); activación, calibración y tarea programada en [instalador.md](instalador.md). `unicorn admin sessions-eval` corre el mismo `pipeline.rs` sobre sesiones reales y deja `notes.md`, `grading.csv`, `blocks.jsonl` y `report.md` en `tmp/sessions-eval/<label>/`.

## Sin verificar

- La corrida completa con la tarea programada en Linux y macOS, y una semana de uso real (paso 07 del spec).
- MLX con `mlx-lm` en macOS: no está; macOS usa la build Metal de llama.cpp.
