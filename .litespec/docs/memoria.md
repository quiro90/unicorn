# Memoria de archivos

Unicorn recuerda qué archivos **se usan juntos** y en qué archivo **terminan las búsquedas**. Cuando una búsqueda tiene que ver, agrega una línea al pie: `-- often used with: a.rs, b.ts`. Siempre activa: no se apaga, se vacía. No usa LLM ni guarda texto de conversaciones, solo rutas relativas, pesos, contadores y huellas de palabras (hashes, como `stats.json`). Spec: [unicorn-memoria-archivos](../archived/2612041420-unicorn-memoria-archivos/spec.md) (v0.4.3). La memoria de sesiones (con LLM) es otro cambio, en [borrador](../specs/2612041421-unicorn-memoria-sesiones/spec.md).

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

Proceso aparte, uno a la vez, con prioridad baja (lo lanza el Manager desprendido). Fases: integrar eventos; **agentes** (`history.rs`: Claude Code en `~/.claude*/projects/*/*.jsonl`, todos los perfiles; Codex en `~/.codex/sessions/`; por turno, solo rutas de archivos que existen y la huella de la búsqueda previa; las copias `api-request-blob` se saltean); **proyectos**; **Git** (`git log --name-only --no-merges` desde el último commit visto, la primera vez hasta 5.000); **limpieza** (archivos y raíces que ya no existen se borran con sus relaciones; proyectos vacíos también); **guardado** (tope). Guarda en lotes cortos (cada historial o 500 commits): si se corta, lo guardado queda bien y la próxima retoma desde los offsets y commits anotados. Explorar dos veces no suma dos veces.

## En caliente

- **Eventos:** después de responder, el CLI anota los archivos que mostró una búsqueda (con su huella y lo sugerido) y los que leyó una lectura (`cat`, `head`, `sed -n`…). El hook de Claude Code anota `Edit`, `Write`, `MultiEdit` y `NotebookEdit` sin cambiar nada; `Read` no, porque el proceso del hook cuesta ~85 ms por llamada en Windows (las lecturas se aprenden de la exploración y de `unicorn cat`). Nunca se abre la base.
- **Integración** (`events.rs`): la hace el daemon `unicorn engine` al cerrarse por inactividad (si no hay exploración) y la exploración al empezar. Renombra el registro antes de leerlo y lo borra después de guardar. Eventos del mismo proyecto a menos de 10 minutos son un período: los archivos abiertos o editados se relacionan; una búsqueda termina en lo que mostró y después se abrió (o en lo primero que se abrió); una sugerencia no seguida suma `ignored`.
- **Línea** (`suggest.rs`, solo búsquedas `rg`/`grep`/`Select-String` con resultado bueno, después de `-- related:`): candidatos de búsquedas parecidas (usadas 2 veces o más) y vecinos de los 3 primeros archivos mostrados (vistos en 2 commits o turnos y puntaje ≥ 1). Se descartan los que no existen, ya están en la salida o en `-- related:`, o se sugirieron en el proyecto en los últimos 10 minutos (`tmp/memory-shown.json`). **Verificación:** el candidato tiene que compartir `--words`/`--weight` (o, sin ellas, una palabra del patrón de 3 letras o más) en su ruta o en sus primeros 4 KB (primero la ruta); se comprueban como mucho 6. Hasta 3 archivos. La base se abre **solo lectura** (una conexión de escritura creaba y borraba el WAL en cada consulta) con espera de 20 ms; en WAL la lectura no espera a quien escribe. Si algo falla, no hay línea. La verificación con Blink quedó para después.

## Manager

Pestaña **Memorias** con dos subpestañas: **Relaciones de archivos** (métricas, explorar con avance por fase y cancelar, tope, vaciar memoria, proyectos con Controlar/Excluir/Borrar) y **Sesiones** (en diseño). **Controlar:** búsqueda por ruta, páginas de 25, cada archivo con sus relaciones (Git, uso o ambos, puntaje, veces, último uso); borrar un archivo borra sus relaciones, borrar una relación borra solo el par. El Manager no abre la base: usa `unicorn memory status|list|forget|exclude` (JSON). Detalle en [instalador.md](instalador.md).

## Medición

`unicorn admin memory-eval [--days N]`: aprende de los historiales anteriores al corte y, en cada turno posterior con 2 archivos o más, mira si lo que sugeriría a partir del primero incluye alguno de los siguientes (sin la verificación por contenido). Resultados en [bench-dev/memoria.md](bench-dev/memoria.md).
