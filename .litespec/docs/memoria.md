# Memorias

Unicorn guarda las dos memorias por proyecto en `~/.unicorn/memory/`.

| Memoria | Qué aprende | Cuándo se actualiza | Cómo la usa el agente |
|---|---|---|---|
| Archivos (siempre activa) | Qué archivos se usan o cambian juntos y cuáles se abren tras una búsqueda | Al integrar eventos de uso y al explorar historiales y commits, sin LLM | Una búsqueda puede sugerir rutas en `-- often used with:`. |
| Sesiones (opcional) | Decisiones, propuestas, tareas y pendientes de conversaciones de Claude Code y Codex | Una tarea en segundo plano procesa bloques de conversación y guarda notas por tema | `unicorn recall "tema"` recupera notas. Al iniciar una sesión, el hook puede señalar temas pendientes. |

# Memoria de archivos

Siempre activa: no se apaga, se vacía (o se excluye un proyecto) desde el Manager. No usa LLM ni guarda texto de conversaciones: solo rutas relativas, pesos, contadores y huellas de palabras (hashes, como `stats.json`).

## Dónde y qué

`~/.unicorn/memory/` (`unicorn-core/src/memory/`):

| Archivo | Qué es | Quién escribe |
|---|---|---|
| `relations.db` | SQLite (WAL, `auto_vacuum = INCREMENTAL`, `user_version` 1; otra versión se descarta). La apertura, la versión y las transacciones son comunes con `sessions.db` (`db.rs`, `Db<S>`); cada base declara su esquema | exploración e integración |
| `events.jsonl` | registro de eventos (`search`, `open`, `edit`), una línea por evento, solo agregar, tope 8 MB | Unicorn y el hook, en caliente |
| `explore.json`, `explore.lock` | avance y PID de la exploración | exploración |

Tablas (`store.rs`): `projects` (raíz con la regla de `stats::project_root`, excluido, fecha de exploración, último commit), `files` (ruta relativa con `/`), `pairs` (par no ordenado: `git`, `used`, `ignored`, `seen`, `shown`, `last_use`), `terms` (hash de palabra de una búsqueda → archivo en que terminó) y `sources` (offset y hash de los primeros 4 KB de cada historial).

**Puntaje** `git + 2·used − ignored`. Un commit suma `1/(n−1)` a cada par de sus archivos (más de 50 archivos: se ignora). Un turno o período de trabajo suma 1 a cada par de archivos tocados (más de 20: se ignora).

**Olvido por uso, no por fecha.** Al integrar, los pares no usados de un proyecto **con actividad** se multiplican por 0,98 y los que quedan bajo 0,05 se borran; un proyecto quieto no pierde nada. Tope `[memory] relations_mb` (300 por defecto, entre 300 y 1024): al pasar el 90 % se borran los pares de menor puntaje hasta el 75 % y se devuelve el espacio.

## Exploración (`unicorn memory explore`, desde el Manager)

Proceso aparte, uno a la vez, con prioridad baja (lo lanza el Manager desprendido). Fases: integrar eventos; **agentes** (`history.rs`, desde la carpeta personal `index::os_home`: Claude Code en `~/.claude*/projects/*/*.jsonl`, todos los perfiles; Codex en `~/.codex*/sessions/`, todos los perfiles (`history::discover_for_files`; los demás agentes los lee solo la memoria de sesiones); por turno, solo rutas de archivos que existen y la huella de la búsqueda previa; las copias `api-request-blob` se saltean); **proyectos**; **Git** (`git log --name-only --no-merges` desde el último commit visto, la primera vez hasta 5.000); **limpieza** (archivos y raíces que ya no existen se borran con sus relaciones; proyectos vacíos también); **guardado** (tope). Guarda en lotes cortos (cada historial o 500 commits): si se corta, lo guardado queda bien y la próxima retoma desde los offsets y commits anotados. Explorar dos veces no suma dos veces.

**Excepción:** la memoria de archivos no mira `$CODEX_HOME` fuera de `~/.codex*` (la de sesiones sí).

## En caliente

- **Eventos:** después de responder, el CLI anota los archivos que mostró una búsqueda (con su huella y lo sugerido) y los que leyó una lectura (`cat`, `head`, `sed -n`…), con la misma interpretación de archivos, opciones y atajos (`split_target`) que usa la ejecución. El hook de Claude Code anota `Edit`, `Write`, `MultiEdit` y `NotebookEdit` sin cambiar nada; `Read` no, porque el proceso del hook cuesta ~85 ms por llamada en Windows (las lecturas se aprenden de la exploración y de `unicorn cat`). Nunca se abre la base.
- **Integración** (`events.rs`): la hace el daemon `unicorn engine` al cerrarse por inactividad (si no hay exploración) y la exploración al empezar. La mecánica de lotes es común a las dos memorias (`batch.rs`): el registro se renombra a `<registro>.<pid>-<hora>.jsonl`, el lote se aplica en una transacción que anota su nombre en la tabla `batches` y el archivo se borra después del `commit`. Si el proceso se corta, el lote queda en disco y se retoma; si ya se había guardado, no se vuelve a contar; uno ilegible no se borra. Eventos del mismo proyecto a menos de 10 minutos son un período: los archivos abiertos o editados se relacionan; una búsqueda termina en lo que mostró y después se abrió (o en lo primero que se abrió); una sugerencia no seguida suma `ignored`.
- **Línea** (`suggest.rs`, solo búsquedas `rg`/`grep`/`Select-String` con resultado bueno, después de `-- related:`): candidatos de búsquedas parecidas (usadas 2 veces o más) y vecinos de los 3 primeros archivos mostrados (vistos en 2 commits o turnos y puntaje ≥ 1). Se descartan los que no existen, ya están en la salida o en `-- related:`, o ya se le sugirieron a ese agente dentro de la ventana de la [memoria corta](#memoria-corta-memoryrecentrs-agentrs). **Verificación:** el candidato tiene que compartir `--words`/`--weight` (o, sin ellas, una palabra del patrón de 3 letras o más) en su ruta o en sus primeros 4 KB (primero la ruta); se comprueban como mucho 6. Hasta 3 archivos. La base se abre **solo lectura** (una conexión de escritura crea y borra el WAL en cada consulta) con espera de 20 ms; en WAL la lectura no espera a quien escribe. Si algo falla, no hay línea. Lo sugerido se anota (memoria corta y evento de búsqueda) solo si el anexo entró en la página: `page::lines` lo devuelve en `LinesPage.suggested` y `Paging::lines` lo anota una vez, junto con los archivos de la etapa alta.

## Memoria corta (`memory/recent.rs`, `agent.rs`)

Qué rutas recibió cada agente en cada proyecto durante `[memory] recent_secs` (120 s por defecto, de 30 a 900; Avanzado › Memoria). Si el agente vuelve a buscar dentro de la ventana, casi siempre es porque no le alcanzó: ve primero lo que no vio.

- **Clave:** raíz del proyecto + identidad del agente; las rutas se guardan relativas a la raíz, así una búsqueda desde una subcarpeta reconoce lo entregado desde otra. Sin identidad, solo el proyecto.
- **Identidad** (`agent::identity`): `CLAUDE_CODE_SESSION_ID` si existe; si no, el primer ancestro que no es shell, envoltorio ni `unicorn` (`proc:nombre:pid:inicio`; la hora de inicio evita confundir un PID reutilizado). Cada comando corre en un shell nuevo, pero el agente vive toda la sesión. En Windows sale de una foto de procesos (~10 ms, solo sin la variable); en Linux de `/proc/<pid>/stat`; en macOS de `proc_pidinfo`. Solo hace falta la hora de inicio del agente: un shell intermedio que no deja leerla (uno elevado en Windows) se saltea igual. Si la identidad no sale (sin variable, árbol ilegible o más de 16 saltos), la clave queda solo con el proyecto: nada se bloquea, solo deja de distinguir agentes.
- **Qué guarda** (`tmp/recent.json`, hasta 2.000 entradas): `kind` `shown` (lo que quedó a la vista en una página) o `suggested` (lo de `-- often used with:`, solo si la línea entró en la página), la ruta y la hora. Nunca texto.
- **Búsquedas** (`run::demote`, `rg`/`find`/`ls`/… con salida de archivos, coincidencias o conteos; las lecturas no): lo ya visto baja al final en su orden y la página empieza con `-- N files already shown 40 s ago, now last: a, b, c (+N)`. Si no hay nada nuevo: `-- no other results than those shown …; change the pattern, the folder or --words` y la página de siempre.
- **`post-tool`** ([hook.md](hook.md)): lo ya visto sale de la salida antes de paginarla.
- **Sugerencias:** una ruta ya sugerida a ese agente no se repite dentro de la ventana; la sugerencia solo lee, y la búsqueda anota lo mostrado y lo sugerido en una sola escritura.
- En los tests del núcleo cada búsqueda es otro agente y el archivo es temporal; los de la CLI usan `UNICORN_HOME` y fijan la sesión con `CLAUDE_CODE_SESSION_ID`.

## Manager

El Manager no abre la base: usa `unicorn memory status|list|forget|exclude` (JSON, `cli/src/memory.rs`). Vaciar es `memory::forget_all`: la base y los eventos pendientes, también los ya renombrados por una integración. La pantalla está en [instalador.md](instalador.md).

## Medición

`unicorn admin memory-eval [--days N]` (`memory::eval::evaluate` y `render`): aprende de los historiales anteriores al corte y, en cada turno posterior con 2 archivos o más, mira si lo que sugeriría a partir del primero incluye alguno de los siguientes (sin la verificación por contenido). Resultados históricos en `bench/archive/dev/memoria.md` (`a5e8afe`).

# Memoria de sesiones

El Manager activa `[sessions] enabled` en la configuración del usuario. **Gemma 4 E4B** (`Q5_K_M`) se ejecuta localmente con `llama-server` (llama.cpp) y redacta notas en Markdown a partir de bloques de conversación. Unicorn agrupa las notas por tema con Blink y etiquetas, y guarda su fecha y sesión de origen. `unicorn recall "tema"` busca en esa base sin ejecutar Gemma. Todo queda en el equipo: `llama-server` escucha solo en 127.0.0.1, en un puerto libre.

## Agentes (`history::discover`, `sessions/agents.rs`, `sessions/opencode.rs`)

Solo lectura, desde la carpeta personal; cada agente respeta su variable de entorno. Un agente que no está no aporta nada y un historial que no se reconoce o no tiene carpeta de proyecto se saltea, sin cortar la corrida. La nota guarda el nombre del agente.

| Agente | Dónde (variable) | Carpeta del proyecto |
|---|---|---|
| Claude Code | `~/.claude*/projects/*/*.jsonl` | `cwd` por línea |
| Codex | `~/.codex*/sessions/` y `$CODEX_HOME/sessions` | `session_meta`/`turn_context` |
| Qoder CLI | `~/.qoder/projects/*/*.jsonl` (`QODER_CONFIG_DIR`), formato de Claude Code | `cwd` por línea |
| Qwen Code | `~/.qwen/projects/*/chats/*.jsonl` (`QWEN_HOME`) | `cwd` por línea o el nombre del proyecto |
| Copilot CLI | `~/.copilot/session-state/<id>/events.jsonl` (`COPILOT_HOME`) | `workspace.yaml` |
| MiniMax Code | `~/.minimax/v2/sessions/AAAA/MM/DD/<sesión>/messages.jsonl` (`MINIMAX_DATA_DIR`); del usuario, solo `canonicalTextRange` | `v2/sqlite/runtime-state.sqlite` |
| Gemini CLI | `<GEMINI_CLI_HOME o ~>/.gemini/tmp/*/chats/session-*.jsonl` | `.project_root` o `projects.json` |
| Cursor | `~/.cursor/projects/*/agent-transcripts/*.jsonl` | nombre del proyecto, reconstruido contra el disco |
| Antigravity | `~/.gemini/antigravity/brain/*/.system_generated/logs/transcript.jsonl` | solo si la línea la trae |
| OpenCode | `opencode.db` en `$XDG_DATA_HOME/opencode`, `~/.local/share/opencode` o `%LOCALAPPDATA%\opencode`; esquema v2 | `session_v2.directory` |

OpenCode es una base SQLite: cada sesión raíz es un historial con ruta virtual `<opencode.db>#<id>` y su avance es el próximo `seq`, no bytes. MiniMax, OpenCode, Claude Code y Codex se probaron con datos reales (2026-12-07); el resto, con ejemplos armados según su documentación.

## Corrida (`unicorn memory sessions`, la lanza la tarea programada)

`sessions/run/`, que coordina; cada parte está en su módulo:

- `ready.rs`: qué hay listo (pasos 1 y 2);
- `plan.rs`: el lote (paso 3);
- `model.rs`: el modelo y la escalera;
- `round.rs`: una tanda y el guardado (pasos 4 y 5);
- `pace.rs`: si empieza otro bloque.

Con `dev-log`, cada corrida deja sus pasos en `logs/dev.jsonl` (área `sessions`: `start`, `loaded`, `check`, `block`, `round`, `stop`; [benchmarks.md](benchmarks.md#features-de-compilación-para-medir)).

Hay una corrida a la vez (`sessions.lock` con PID; el Manager lo lee de `sessions-status` para Cancelar y Desinstalar, y termina la corrida junto con su `llama-server`). Sale enseguida si está apagada, si faltan `server` o `model` (`disabled`), con batería < 30 % (`system::power`) o RAM libre < modelo + 1 GB (`skipped`), o si no hay nada listo (`idle`, < 1 s).

**Tandas** (`run::rounds`; cada una es `round::process` y decide `pace::may_start`). El modelo se levanta una vez por corrida (`model::Model`) y procesa:

- **La tanda base:** el lote de abajo, hasta `max_blocks` o `max_minutes`.
- **Tandas extra:** si `[sessions] while_away` está activo (por defecto) y la persona no está, vuelve a explorar y sigue con otro lote **sin cerrar el modelo**. Lo que más demora la primera carga es el tiempo muerto entre corridas (esperar el próximo disparo y recargar 5,5 GB), no cada bloque.
- **Persona ausente** (`pace::away`): 10 min sin teclado ni mouse en su sesión (`AWAY_AFTER`) **y** la PC enchufada. Lo desconocido cuenta como presente.
- **Señales** (`system::idle_seconds`, `system::power`; un archivo por sistema en `system/`):
  - Windows: `GetLastInputInfo` y `GetSystemPowerStatus`.
  - Linux: `IdleHint` de logind (`loginctl`; lo publica el escritorio) y `/sys/class/power_supply` (sin batería es un escritorio).
  - macOS: `HIDIdleTime` de `ioreg` y `pmset -g batt`.
- **Se decide entre bloques, nunca durante uno** (`pace::may_start`). Al volver la persona, el bloque en curso termina y se guarda, no empieza otro y la corrida cierra `llama-server`. Cortarlo perdería el bloque, y un `llama-server` muerto parecería una caída de la GPU que baja la calibración.
- **Fin de las tandas extra:**
  - vuelve la persona;
  - no queda nada listo;
  - falla un bloque (lo reintenta la próxima corrida);
  - pasan 2 h desde el inicio (`AWAY_BUDGET`; la tarea de Windows corta a las 3 h).

  `last_run` deja `status` (`off`, `disabled`, `idle`, `skipped` o `done`), `extra_rounds`, `load_ms` y `blocks_ms`; con `started` y `finished` separan carga, inferencia y espera. Medido en una GPU integrada (histórico: `bench/archive/dev/sesiones.md` en `a5e8afe`): ~24 bloques/h con la PC inactiva, contra ~16 con solo la tarea programada. Al volver la persona, la corrida termina con el bloque en curso. Decisiones en el [spec archivado](../archived/2612072245-sesiones-inactividad/spec.md).

La prioridad no cambia: Below Normal en Windows; en Linux, `nice` 19 efectivo (`Nice=10` del servicio más `nice -n 10`), que sin privilegios no se puede volver a subir. **`llama-server` muere con su corrida** aunque esta termine de golpe (`server.rs` `tether`): en Windows, un job object con `KILL_ON_JOB_CLOSE`; en Linux, `PR_SET_PDEATHSIG`. En macOS no hay equivalente simple: queda solo el cierre normal y el del Manager.

1. **Explorar** (`history::discover`, `transcript.rs`): por historial, tamaño, fecha y hash del comienzo; se lee desde el offset guardado. Los mensajes ya vistos (hash de rol, fecha y texto) se saltean: los historiales se releen al reanudar. Se quitan herramientas, razonamiento, bloques `<system-reminder>` y similares, y el resumen de compactación de Claude Code (`isCompactSummary`: repite en inglés lo que sigue en el historial). **Secretos** (`redact.rs`): antes de armar bloques, cada mensaje nuevo pasa por `redact`, que reemplaza por `[secret]` claves privadas, prefijos de claves conocidas (`sk-`, `ghp_`, `github_pat_`, `glpat-`, `xox?-`, `AKIA`, `AIza`, `hf_`), `Bearer …` y asignaciones a algo llamado `key`, `token`, `secret` o `password`. Prefiere tapar de más: ni el modelo ni la base ven el secreto.
2. **Bloques** (`block.rs`): unas 5.000 palabras, cortadas entre intercambios (un mensaje del usuario con sus respuestas no se parte), así que el tamaño es aproximado. Un bloque está listo si la sesión lleva 10 min quieta, si junta 5.000 palabras (solo bloques completos) o si lo pendiente tiene más de 4 h.
3. **Lote** (`plan::plan`, uno por tanda): hasta `max_blocks` (20) bloques; en la tanda base, también hasta `max_minutes` (30). Los historiales tocados en las últimas 48 h van primero, del más nuevo, con hasta tres cuartos del cupo (15): es lo que se retoma. El resto es atraso y va del **más viejo**, con un cuarto reservado (5), porque los agentes borran sus historiales (Claude Code y Gemini CLI a los 30 días por defecto). Lo que un grupo no usa pasa al otro; dentro de un historial, siempre en orden. `llama-server` se levanta una vez por corrida (sirve a todas sus tandas) con prioridad baja (`server.rs`: `BELOW_NORMAL` en Windows, `nice` en Unix), `-c 16384`, `-np 1` y los `args` calibrados.
4. **Extraer** (`pipeline.rs`, `extract.rs`): las respuestas largas de la IA (> 300 palabras) se acortan con `distill` (el mismo extractor que la web): comienzo y cierre enteros y, del medio, lo relevante al mensaje del usuario. El texto del usuario no se acorta. El prompt nombra el idioma de las notas (`extract::prompt`): español o inglés según las palabras frecuentes de los mensajes del usuario; si no lo reconoce, pide el de los mensajes del usuario. El modelo responde `# tema`, `- idea` (una línea por idea central con su estado: decidida, hecha, descartada o pendiente; solo hechos concretos) y `Tags:`, o `nothing`; los bloques de código de la respuesta no cuentan como ideas. Los fragmentos entre backticks se comprueban contra la entrada: los que no aparecen quedan marcados `unverified`. Un reintento si el pedido falla. Si `llama-server` responde que el pedido no entra en el contexto (`-c 16384`; pasa con bloques de mucho código), cada mensaje se achica en la proporción que falta, con margen, conservando su comienzo (`pipeline::fit`, hasta 2 veces): un bloque así no traba el resto de su historial. Si `llama-server` se cayó (el proceso terminó), la corrida baja al siguiente escalón de la calibración (`calibrate::below`: `-ub 256 → 128 → 64 → CPU`), lo guarda en `[sessions] args` del usuario y en el estado `stepped_down` (también `stepped_down` en la última corrida) y reintenta el bloque; unos flags elegidos a mano no se tocan. Sin escalón más bajo, o con dos bloques fallidos seguidos, lo que queda espera a la próxima corrida.
5. **Guardar** (`round::commit_block` y `topics.rs`, una transacción por bloque): la nota se une al tema del proyecto con puntaje 0,7·coseno Blink + 0,3·tags compartidos ≥ 0,6 (medido: las uniones correctas dan 0,60–0,77, las de conversaciones distintas 0,53–0,57); si no, tema nuevo. Entre dos líneas del mismo tema con coseno ≥ 0,85 vale la de la conversación más nueva (fecha de la nota, no orden de proceso: el lote mezcla recientes y atrasados); la otra queda marcada `replaced`. Se avanza el offset solo con el bloque guardado.

## Base (`memory/sessions.db`, `store.rs`)

SQLite como la de archivos, con la misma apertura (`memory/db.rs`). Tablas `projects`, `sources` (offset y hash por historial), `seen` (hashes de mensajes), `topics` (título, tags, vector), `notes` (agente, sesión, fecha, fragmentos sin respaldo), `lines` (texto, vector, `replaced`), `events` (interés), `state` (reloj del proyecto, última corrida, pendientes) y `batches` (lotes integrados). `sessions-events.jsonl`: los temas que mostró `recall`, que la corrida integra como `retrieved` o `used` con los mismos lotes que la memoria de archivos.

**Interés** por tema: trabajado 3, ampliado 2, usado 1,5, mostrado 0,3 (tope 1), uno por tipo y sesión, con vida media de 200 bloques del reloj del proyecto. Piso 1 si una línea vigente dice decidido o pendiente (`topics::mentions`: alguna palabra empieza con una marca como `decid`, `pendient` o `falt`; por palabra, no por subcadena, para que «búsqueda» no cuente como «queda»). **Tope** `[sessions] budget_mb` (500, entre 300 y 3072): al pasar el 90 % se borran primero las líneas reemplazadas y después los temas de menor interés (los sin piso primero) hasta el 75 %.

**Correcciones** (`edit.rs`, `unicorn memory sessions-edit --topic ID --title T` o `--note ID --lines '[{"id","text"}]'`; como el borrado, no con una corrida en curso): el título de un tema y el texto de las líneas vigentes de una nota, con los topes de la corrida (`topics::cut`). Un texto vacío borra la línea; una nota no puede quedar sin líneas, y una línea reemplazada o de otra nota no se toca. Lo corregido vuelve a pasar por Blink (`pipeline::with_vectors`, vectores de las líneas y de la nota; `topics::refresh_vector`, el del tema), así `recall` lo busca por significado; sin Blink solo las líneas corregidas quedan sin vector y el resto de la nota y el tema conservan los suyos. Si el tema o la nota ya no existen, responde `{"edited": false}` y el Manager lo muestra como error. No marca reemplazos ni cambia fechas. El título de un tema lo pone la corrida solo al crearlo, así que una corrida posterior no pisa uno corregido.

## En caliente

- `unicorn recall ["tema"] [--since DÍA] [--until DÍA] [--project R] [--history]`: `recall.rs` elige y arma la salida; `relevance.rs` puntúa cada línea vigente.
  - **Proyectos:** busca en todos. Los temas del proyecto actual (el de la carpeta, o `--project R`) van primero, sin importar el puntaje. Los de otro proyecto van después, en el mismo orden, y llevan `· project: RAÍZ` en el encabezado y en el índice. Así la IA encuentra lo de otro proyecto en el mismo turno.
  - **Puntaje:** 0,7 · coseno Blink + 0,3 · parte de las palabras de la consulta que están en la línea (las que solo están en los tags valen la mitad), más 0,2 si la consulta nombra el título del tema. Sin Blink (consulta o línea sin vector), solo palabras y bono.
  - **Palabras:** coinciden enteras, en singular o plural (`lote`/`lotes`, con 3 letras o más) o por sus 5 primeras letras. Las de pregunta o comparación (`cómo`, `quedó`, `what`, `vs`: `tokenize::is_filler`) no cuentan.
  - **Título:** las palabras que nombran el título del tema se apartan y no diluyen a las demás. Si la consulta es solo el título, el tema responde entero, con sus líneas más nuevas, y se ordena por su puntaje sin mínimo: no gana por eso a una línea que responde.
  - **Mínimo:** 0,39 con Blink y 0,5 sin Blink. Un tema vale su mejor línea; hasta `[recall] topics` (3) temas.
  - **Líneas:** un tema de hasta 5 líneas sale entero. Uno más grande muestra las 5 mejores, de la más nueva a la más vieja, con `… N more lines in this topic (unicorn recall "<título>" shows its newest)`. Cada línea lleva fecha y hora y las marcas `(replaced)` y `(unverified)`.
  - **Sin resultado:** `no session memory for this` y `-- topics here: A · B (unicorn recall "<title>")`, con los temas del proyecto actual (del período, si lo hay) del más reciente al más viejo, hasta 80 tokens.
  - **Medido** el 2026-12-10 ([spec archivado](../archived/2612101358-recall-y-web/spec.md)): fixture del bench (15 consultas con respuesta) y una copia local de una memoria real (201 temas de un proyecto; 14 consultas con tema y 11 ajenas). Con vectores, el fixture pasó de 9 a 14 aciertos; sin vectores, de 9 a 12. En la memoria real se mantuvieron 12 primeros y 2 en otro lugar, y los ajenos que salían bajaron de 2 a 0. El peor ajeno da 0,388 y el acierto más bajo 0,402: margen chico, con una muestra chica.
  - Tope `[recall] tokens` (600), repartido para que entren varios temas. Los demás temas que coinciden van después, uno por línea (`-- N more topics (unicorn recall "<title>" for one):` con título, fecha y notas), mientras entren. Aunque los temas mostrados hayan consumido el tope, el índice tiene al menos 80 tokens para nombrar algunos. Si todo lo que coincide suma mucho (una pregunta amplia), el techo sube con `[output] massive_trigger` y `massive_factor` (hasta 1500 por defecto) y el espacio extra va a ese índice, no a más detalle. Es una pista de conversaciones pasadas: si el código cambió después, vale el código (la skill lo dice: `code wins`).
- **Período** (`--since`, `--until`): días enteros en UTC, los dos incluidos; la CLI los lee con `calendar::parse_day` (`AAAA-MM-DD`, o `Nd`/`Nw` hacia atrás, `0d` es hoy) y el núcleo recibe días. Sin precisión de hora: dentro de esos días se busca el contenido. Filtra las **líneas** por el día de su nota en el SQL (`notes.at` empieza con la fecha UTC): un tema entra solo con líneas en el período y su puntaje sale de ellas; las notas sin fecha quedan afuera. Sin tema (`by_date`), lista los temas del período del más reciente al más viejo, con sus líneas más nuevas, en el mismo formato y presupuesto. Si no hay nada: `no session notes between <desde> and <hasta>`. Decisiones en el [spec archivado](../archived/2612081700-recall-fechas/spec.md).
- **Línea de inicio** (hook, `SessionStart`): si está activada y alguno de los 50 temas más recientes del proyecto tiene algo **pendiente** (no basta lo decidido), hasta 3 títulos: `-- session memory: open items in "X"; run unicorn recall "<topic>"`.

## Manager y medición

El Manager usa `unicorn memory sessions-status|sessions-list|sessions-topic|sessions-edit|sessions-forget|sessions-exclude|sessions-calibrate` (JSON); activación, calibración y tarea programada en [instalador.md](instalador.md). `unicorn admin sessions-eval` corre el mismo `pipeline.rs` sobre sesiones reales y deja `notes.md`, `grading.csv`, `blocks.jsonl` y `report.md` en `tmp/sessions-eval/<label>/`.

## Mejoras posibles

La calidad está aceptada para la primera versión: útil, no perfecta. Mediciones históricas en `bench/archive/dev/sesiones.md` (`a5e8afe`); diseño y decisiones en el [spec archivado](../archived/2612060229-unicorn-memoria-sesiones/spec.md).

- **Extracción:** Gemma usa «Decidido:» en cosas hechas, guarda algo de ruido (listas de pasos de un spec, comandos `git`) y a veces una opinión. Se ajusta el prompt (`extract::PROMPT`) y se valida con `sessions-eval`.
- **Unión de temas:** `JOIN` 0,6 sale de una muestra chica (uniones correctas 0,60–0,77, ajenas 0,53–0,57). Un tema que crece se compara contra su promedio, que se vuelve genérico: con el uso puede volver un tema «cajón de sastre».
- **Contradicciones entre temas:** el reemplazo por fecha solo actúa dentro de un tema y con coseno ≥ 0,85. Si la decisión nueva quedó en otro tema o con otras palabras, ambas líneas siguen vigentes y el agente las ordena por la fecha y la hora que muestra `recall`.
- **Umbrales sin medir con datos:** reemplazo 0,85 (cierra pocos pendientes), pesos y vida media del interés y tamaño de lote.
- **Mínimo de `recall` (0,39):** medido con una muestra chica (25 consultas sobre un proyecto real más el fixture del bench) y con poco margen. Conviene ampliar la muestra con otras memorias. Una consulta en otro idioma que la nota (`batch size` contra «lotes») sigue sin salir: la similitud multilingüe da 0,18.
- **Recursos:** `llama-server` usa ~7,4 GB de RAM en una Iris Xe (la placa integrada toma la RAM del sistema). La reducción es de 11–14× en sesiones cortas.
- **Motores:** CUDA y MLX descartados por ahora (Vulkan cubre NVIDIA, CUDA pesa 230–600 MB más, macOS usa Metal). Otros proveedores o modelos, en [index.md](index.md#pendientes-abiertos).
- **Agentes:** Cline, Zed, Devin Local y ADE guardan dentro del editor, sin formato legible estable; no se leen. Hermes Agent y OpenClaw todavía no se leen (pendiente de un spec propio, ver [index.md](index.md#pendientes-abiertos)). Tampoco los `.pb` cifrados de Antigravity ni los `store.db` (protobuf) de Cursor.

## Sin verificar

- Una semana de uso real: temas creados, rechazos por cita, tamaño de la base, cuántas veces sale la línea de inicio y la corrida sin cambios (< 1 s, en `sessions-status`).
- `pipeline::fit` con un bloque real que no entra en el contexto (cubierto por test).
- La tarea programada completa en Linux y macOS.
- Las señales de inactividad de Linux (qué escritorios publican `IdleHint`) y de macOS (`ioreg`, `pmset` desde el LaunchAgent), y `PR_SET_PDEATHSIG` con `llama-server` real: escritas según la documentación y probadas con texto de ejemplo.
- Los lectores de Qoder, Qwen, Copilot CLI, Gemini CLI, Cursor y Antigravity, escritos según su documentación (2026-12) y probados con ejemplos armados: sin una sesión real no está confirmado que generen notas.
