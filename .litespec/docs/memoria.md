# Memorias

Unicorn guarda las dos memorias por proyecto en `~/.unicorn/memory/`.

| Memoria | Qué aprende | Cuándo se actualiza | Cómo la usa el agente |
|---|---|---|---|
| Archivos (siempre activa) | Qué archivos se usan o cambian juntos y cuáles se abren tras una búsqueda | Al integrar eventos de uso y al explorar historiales y commits, sin LLM | Una búsqueda puede sugerir rutas en `-- often used with:`. |
| Sesiones (opcional) | Decisiones, propuestas, tareas y pendientes de conversaciones de los [agentes que se leen](#agentes) | Una tarea en segundo plano procesa bloques de conversación y guarda notas por tema | `unicorn recall "tema"` recupera notas. Al iniciar una sesión, el hook puede señalar temas pendientes. |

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
- **Qué guarda** (`tmp/recent.json`, hasta 2.000 entradas): `kind` `shown` (lo que quedó a la vista en una página) o `suggested` (lo de `-- often used with:`, solo si la línea entró en la página), la ruta y la hora; o `recalled`, con el id de un punto que `recall` mostró completo. Nunca texto.
- **Búsquedas** (`run::demote`, `rg`/`find`/`ls`/… con salida de archivos, coincidencias o conteos; las lecturas no): lo ya visto baja al final en su orden y la página empieza con `-- N files already shown 40 s ago, now last: a, b, c (+N)`. Si no hay nada nuevo: `-- no other results than those shown …; change the pattern, the folder or --words` y la página de siempre.
- **`post-tool`** ([hook.md](hook.md)): lo ya visto sale de la salida antes de paginarla.
- **`recall`:** un punto que el agente ya recibió completo no se repite en la ventana, aunque pregunte con otras palabras: entra el siguiente que responde ([En caliente](#en-caliente)).
- **Sugerencias:** una ruta ya sugerida a ese agente no se repite dentro de la ventana; la sugerencia solo lee, y la búsqueda anota lo mostrado y lo sugerido en una sola escritura.
- En los tests del núcleo cada búsqueda es otro agente y el archivo es temporal; los de la CLI usan `UNICORN_HOME` y fijan la sesión con `CLAUDE_CODE_SESSION_ID`.

## Manager

El Manager no abre la base: usa `unicorn memory status|list|forget|exclude` (JSON, `cli/src/memory.rs`). `forget` y `exclude` aceptan varios `--project` y los cambian en una transacción; borrar un proyecto excluido también le quita la exclusión. Vaciar es `memory::forget_all`: la base y los eventos pendientes, también los ya renombrados por una integración. La pantalla está en [instalador.md](instalador.md).

## Medición

`unicorn admin memory-eval [--days N]` (`memory::eval::evaluate` y `render`): aprende de los historiales anteriores al corte y, en cada turno posterior con 2 archivos o más, mira si lo que sugeriría a partir del primero incluye alguno de los siguientes (sin la verificación por contenido). Hay [resultados antiguos](benchmarks.md#resultados-antiguos).

# Memoria de sesiones

El Manager activa `[sessions] enabled` en la configuración del usuario. Un modelo local, **Gemma 4 E4B** (`Q5_K_M`, el predeterminado) o **12B** (`q4_0` QAT), se ejecuta con `llama-server` (llama.cpp) y redacta notas en Markdown a partir de bloques de conversación. Unicorn agrupa las notas por tema con Blink y etiquetas, y guarda su fecha y sesión de origen. `unicorn recall "tema"` busca en esa base sin ejecutar Gemma. Por defecto todo queda en el equipo: `llama-server` escucha solo en 127.0.0.1, en un puerto libre. Si la persona activa [Sesiones Cloud](#sesiones-cloud-cloud), los bloques se envían antes a proveedores externos y el modelo local queda de última opción.

## Agentes

`sessions/readers/` los ubica (`discover`) y los lee (`read`, el único lugar que elige el lector), con un módulo por formato. `sessions/transcript.rs` define los mensajes y su limpieza, sin saber de dónde salen, y `history.rs` tiene lo común con la memoria de archivos. Que el Manager instale el hook en un cliente no implica que se lean sus sesiones, ni al revés.

Solo lectura de los archivos que cada cliente deja en el disco: no se le pide nada al cliente ni a su modelo. Se buscan desde la carpeta personal; cada agente respeta su variable de entorno. Un agente que no está no aporta nada y un historial que no se reconoce o no tiene carpeta de proyecto se saltea, sin cortar la corrida. La nota guarda el nombre del agente.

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
| Pi | `~/.pi/agent/sessions/*/*.jsonl` (`PI_CODING_AGENT_DIR`), versiones 2 y 3 | `cwd` de la cabecera |
| Cline | `~/.cline/data/sessions/<id>/<id>.messages.json` (`CLINE_SESSION_DATA_DIR`), versión 1; solo el agente principal (`lead`) | `cwd` de `<id>.json` |
| Hermes Agent | `state.db` en `HERMES_HOME`, `~/.hermes` o `%LOCALAPPDATA%\hermes`, y en `profiles/*/` con `config.yaml` | `sessions.cwd` |
| OpenClaw | `agents/*/agent/openclaw-agent.sqlite` en `OPENCLAW_STATE_DIR` o `~/.openclaw`, y en `~/.openclaw-*` con `openclaw.json` | `spawnedCwd` de la sesión o `cwd` de la cabecera |
| Copilot Chat de VS Code (`vscode`) | `Code/User/workspaceStorage/*/chatSessions/*.jsonl` en la carpeta de configuración de cada sistema, versión 3 | `workingDirectory` del chat o `workspace.json` |
| Cursor, otro almacén | `~/.cursor/chats/*/<id>/store.db` | `cwd` de `meta.json` |
| DAEX | `transcripts/chat/*.jsonl` en `.daex` o `.ade` de cada proyecto de `projects.json` (`ADE_HOME`, `~/.daex`, `~/.ade` y sus `-alpha`) | worktree de su carril (`ade.db`) o el proyecto |
| Zed | `threads/threads.db` en `%LOCALAPPDATA%\Zed`, `~/.local/share/zed` (`XDG_DATA_HOME`) o `~/Library/Application Support/Zed`, hilos 0.3.0 | `folder_paths` |

**Bases SQLite** (`history::Location`): cada sesión es un historial identificado por `<base>#<id>`. Una consulta lista las sesiones con su tamaño y su fecha, así que una pasada sin cambios no abre la base por cada sesión. En OpenCode el avance es el próximo `seq`, no bytes.

**Relectura completa** (Pi, Cline, Hermes Agent, OpenClaw, VS Code, DAEX, Zed y el `store.db` de Cursor): estos clientes guardan un árbol, reescriben el archivo o reparten un mensaje en eventos. Cuando cambian se releen enteros, su avance es el número de orden de cada intervención y la identidad aparta lo conocido. Un historial a medio escribir o de una versión desconocida no se anota y se reintenta; con `dev-log` deja el motivo (`sessions unreadable`). En DAEX también espera si no se puede leer su base o sus metadatos, en vez de suponer el proyecto.

**Ramas** (Pi y OpenClaw, `readers/tree.rs`): el tramo común queda en la primera rama y cada alternativa aporta solo lo suyo, en bloques aparte.

**Qué queda afuera:**

- Hermes Agent: todo origen que no sea `cli`, `tui`, `desktop` o `acp` (mensajería, tareas programadas), subagentes, lo que la persona deshizo y las sesiones sin carpeta, en la carpeta personal o en la de Hermes.
- OpenClaw: las sesiones que no creó la persona (`created_via` distinto de `operator`), las de canales de mensajería, las que no están en un proyecto registrado (incluidos los `workspace:` del agente) y los eventos que OpenClaw archivó.
- VS Code: ventanas sin carpeta, espacios con varias carpetas si el chat no dice la suya, carpetas remotas, el formato `.json` anterior (aún se usa si se desactiva `chat.useLogSessionStorage`), Insiders y derivados.
- Cursor (`store.db`): chats sin `meta.json` con carpeta, corridas del SDK (`agent-*`) y bases cifradas.
- DAEX: terminales, avisos, automatizaciones, mensajes en cola y los de subagentes. Las cuentas propias de DAEX (`provider-homes/`) no se agregan como raíces.
- Zed: subagentes (`parent_id`), hilos con varias carpetas o ninguna y los de más de 64 MB descomprimidos.

MiniMax, OpenCode, Claude Code y Codex se probaron con datos reales (2026-12-07); el resto, con ejemplos armados según su documentación o su código público. Los que se releen enteros se contrastaron con el código o la documentación de cada cliente a diciembre de 2026.

## Corrida (`unicorn memory sessions`, la lanza la tarea programada)

`sessions/run/`, que coordina; cada parte está en su módulo:

- `ready.rs`: qué hay listo (pasos 1 y 2);
- `plan.rs`: el lote (paso 3);
- `engine.rs`: quién procesa cada bloque, la nube o el modelo local;
- `model.rs`: el modelo y la escalera;
- `round.rs`: una tanda y el guardado (pasos 4 y 5);
- `pace.rs`: si empieza otro bloque.

Con `dev-log`, cada corrida deja sus pasos en `logs/dev.jsonl` (área `sessions`: `unreadable`, `start`, `loaded`, `check`, `block`, `round`, `stop`; [benchmarks.md](benchmarks.md#features-de-compilación-para-medir)).

Hay una corrida a la vez (`sessions.lock` con PID; el Manager lo lee de `sessions-status` para Cancelar y Desinstalar, y termina la corrida junto con su `llama-server`). Sale enseguida si está apagada, si faltan `server` o `model` (`disabled`, también con la nube activa: el modelo local es obligatorio), o si no hay nada listo (`idle`, < 1 s). La batería < 30 % (`system::power`) o la RAM libre < modelo + 1 GB frenan **solo al modelo local**, y se miran al momento de levantarlo: sin nube la corrida queda `skipped`; con la nube, lo que resolvió queda guardado.

**Tandas** (`run::rounds`; cada una es `round::process` y decide `pace::may_start`). El modelo se levanta cuando un bloque lo necesita, a lo sumo una vez por corrida (`engine::Engine`), y sirve a todas las tandas. Si no puede arrancar, el bloque espera a la próxima corrida sin contar como fallido, y `last_run.reason` dice por qué:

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

  `last_run` deja `status` (`off`, `disabled`, `idle`, `skipped` o `done`), `extra_rounds`, `engines` (bloques que resolvió cada proveedor y `local`), `load_ms` (0 si el modelo no se levantó) y `blocks_ms`; con `started` y `finished` separan carga, inferencia y espera. Medido en una GPU integrada ([resultados antiguos](benchmarks.md#resultados-antiguos)): ~24 bloques/h con la PC inactiva, contra ~16 con solo la tarea programada. Al volver la persona, la corrida termina con el bloque en curso. Decisiones en el [spec archivado](../archived/2612072245-sesiones-inactividad/spec.md).

La prioridad no cambia: Below Normal en Windows; en Linux, `nice` 19 efectivo (`Nice=10` del servicio más `nice -n 10`), que sin privilegios no se puede volver a subir. **`llama-server` muere con su corrida** aunque esta termine de golpe (`server.rs` `tether`): en Windows, un job object con `KILL_ON_JOB_CLOSE`; en Linux, `PR_SET_PDEATHSIG`. En macOS no hay equivalente simple: queda solo el cierre normal y el del Manager.

1. **Explorar** (`readers::discover`, `readers::read`): por historial, tamaño, fecha y hash del comienzo; se lee desde el offset guardado. Un historial reescrito se relee desde el comienzo, y sigue en relectura (`sources.reread`) hasta terminarlo; lo ya procesado se reconoce por la [identidad de cada mensaje](#identidad-de-los-mensajes-identityrs) y no vuelve al modelo. El proyecto se decide por intercambio: los que no tienen carpeta o son de un proyecto excluido se omiten y el resto de la fuente se procesa. Se quitan herramientas, razonamiento, bloques `<system-reminder>` y similares, y el resumen de compactación de Claude Code (`isCompactSummary`: repite en inglés lo que sigue en el historial). **Secretos** (`redact/`): antes de armar bloques, cada intervención pasa una sola vez en memoria por `redact`, que reemplaza por marcadores tipados (`<hidden pem>`, `<hidden key>`, `<hidden token>`, `<hidden password>`, `<hidden secret>`, `<hidden card>`, `<hidden data>`) bloques PEM/certificados, contraseñas en URLs y connection strings, API keys conocidas (`sk-`, `sk_live_`/`rk_live_`/`whsec_`, `ghp_`, `github_pat_`, `glpat-`, `xox?-`, `AKIA`/`ASIA`, `AIza`, `hf_`, `gsk_`, `nvapi-`, `SG.`, `npm_`, `pypi-`), JWT, `Bearer`/`Basic`, tarjetas de crédito/débito (Luhn + IIN, más vencimiento y CVV/PIN inmediatamente detrás y `cvv`/`cvc` explícito), CBU/CVU argentino e IBAN validados por checksum, asignaciones, frases y secretos largos sueltos ([qué cuenta como secreto](#qué-se-censura-redact)). Ni el modelo (local o cloud) ni `sessions.db` ven lo censurado. Es una protección *best-effort*, no infalible: un `.env` pegado con variables de nombre arbitrario o una contraseña en texto llano sin comillas ni formato reconocible puede pasar.
2. **Bloques** (`block.rs`): unas 5.000 palabras, de un solo proyecto, cortadas entre intercambios (un mensaje del usuario con sus respuestas no se parte), así que el tamaño es aproximado. Un bloque está listo si la sesión lleva 10 min quieta, si junta 5.000 palabras (solo bloques completos) o si lo pendiente tiene más de 4 h.
3. **Lote** (`plan::plan`, uno por tanda): hasta `max_blocks` (20) bloques; en la tanda base, también hasta `max_minutes` (30). Los historiales tocados en las últimas 48 h van primero, del más nuevo, con hasta tres cuartos del cupo (15): es lo que se retoma. El resto es atraso y va del **más viejo**, con un cuarto reservado (5), porque los agentes borran sus historiales (Claude Code y Gemini CLI a los 30 días por defecto). Lo que un grupo no usa pasa al otro; dentro de un historial, siempre en orden. `llama-server` corre con prioridad baja (`server.rs`: `BELOW_NORMAL` en Windows, `nice` en Unix), `-c 16384`, `-np 1` y los `args` calibrados.
4. **Extraer** (`pipeline.rs`, `extract.rs`): las respuestas largas de la IA (> 300 palabras) se acortan con `distill` (el mismo extractor que la web): comienzo y cierre enteros y, del medio, lo relevante al mensaje del usuario. El texto del usuario no se acorta. El prompt nombra el idioma de las notas (`extract::prompt`): español o inglés según las palabras frecuentes de los mensajes del usuario; si no lo reconoce, pide el de los mensajes del usuario. El modelo responde `# tema`, `- idea` (una línea por idea central con su estado: decidida, hecha, descartada o pendiente; solo hechos concretos) y `Tags:`, o `nothing`; los bloques de código de la respuesta no cuentan como ideas. Los fragmentos entre backticks se comprueban contra la entrada: los que no aparecen quedan marcados `unverified`. Un reintento si el pedido falla. Si `llama-server` responde que el pedido no entra en el contexto (`-c 16384`; pasa con bloques de mucho código), cada mensaje se achica en la proporción que falta, con margen, conservando su comienzo (`pipeline::fit`, hasta 2 veces): un bloque así no traba el resto de su historial. Si `llama-server` se cayó (el proceso terminó), la corrida baja al siguiente escalón de la calibración (`calibrate::below`: `-ub 256 → 128 → 64 → CPU`), lo guarda en `[sessions] args` del usuario y en el estado `stepped_down` (también `stepped_down` en la última corrida) y reintenta el bloque; unos flags elegidos a mano no se tocan. Sin escalón más bajo, o con dos bloques fallidos seguidos, lo que queda espera a la próxima corrida.
5. **Guardar** (`round::commit` y `topics.rs`, una transacción por bloque: mensajes, procedencias, notas y avance). La nota lleva la primera fecha conocida de su bloque; sin ninguna, queda desconocida. Se une al tema del proyecto con puntaje 0,7·coseno Blink + 0,3·tags compartidos ≥ 0,6 (medido: las uniones correctas dan 0,60–0,77, las de conversaciones distintas 0,53–0,57); si no, tema nuevo. Todas las líneas se conservan como historia consultable; ninguna se oculta ni se borra por similitud con otra. Se avanza el offset solo con el bloque guardado.

### Qué se censura (`redact/`)

Solo en la memoria de sesiones: lo que la IA lee o busca no se toca. El nombre dice qué puede ser; el valor decide (`value.rs`).

| Forma | Se tapa |
|---|---|
| `nombre = valor`, `nombre: valor`, también con texto antes (`usá esto: API_KEY=…`), en una URL (`?api_key=…`) o con tipo (`TOKEN: &str = "…"`) | Una contraseña de 6 letras o más, aunque sea una palabra (`password: perrito`). Un token, clave o secreto, si mezcla letras con números o símbolos; pegado con `=`, también una palabra de 8 letras o más |
| `password valor`, `--password valor`, `<password>valor</password>`, «la contraseña del server es valor» | Solo si el valor mezcla letras con números o símbolos |
| Entre comillas en una frase (`mi contraseña es "…"`) | Una contraseña, siempre; lo demás, como arriba |
| Suelto, sin nombre cerca | 32 letras o más con entropía alta y letras y números alternados. Cada pieza se juzga sola: `"a":"b"`, `x::y` y `[título](archivo.md)` no suman |

No se tapan tipos (`token: String`), llamadas, campos (`config.api_key`), variables (`$VAR`, `${VAR}`), rutas, URLs sin contraseña, versiones, fechas, UUIDs, hashes ni los datos sobre un secreto (`max_tokens`, `password_file`, `token_count`). `key` a secas pide más: 8 letras y dos números.

Límites conocidos: una contraseña dicha con palabras comunes («la contraseña es perrito»), una clave de AWS suelta con `/` (parece una ruta) y un número de 4 a 8 cifras detrás de «pin», que se tapa aunque sea otra cosa.

## Sesiones Cloud (`cloud/`)

Opcional y apagada por defecto. Solo trabaja con la memoria de sesiones activa; apagar la memoria conserva la configuración y las claves. Por cada bloque, `Chain::ask` prueba los proveedores activos en el orden elegido, de a uno y sin reintentos; si ninguno puede, procesa el modelo local. `pipeline::prepare` y `finish` son los mismos para los dos caminos: mismo bloque, mismo prompt y mismo control de las notas.

```toml
[sessions_cloud]                     # solo en el archivo del usuario: en un proyecto es un error
enabled = true
providers = ["cloudflare", "groq"]   # los activos, en orden de uso
response_secs = 10                   # 3 a 60
penalty_minutes = 60                 # 1 a 1440
quota_hours = 24                     # 1 a 168
cloudflare_account = "…"             # 32 hexadecimales; no es un secreto
cloudflare_model = "gpt-oss"         # ausente = el recomendado
```

| Proveedor | Modelo | Razonamiento | Entre pedidos | Tope por pedido |
|---|---|---|---|---|
| `cloudflare` | `@cf/google/gemma-4-26b-a4b-it`, o GPT-OSS 20B | apagado; GPT-OSS, bajo | — | — |
| `groq` | `openai/gpt-oss-20b` | bajo | 60 s | 8.000 tokens |
| `zai` | `glm-4.7-flash` | apagado | — | — |
| `google` | `gemma-4-26b-a4b-it` | mínimo | 30 s | 16.000 tokens |
| `openrouter` | `google/gemma-4-26b-a4b-it:free` | apagado | 3 s | — |
| `nvidia` | `nvidia/nemotron-3.5-lightning-30b-a3b` | apagado | 2 s | — |

- **Solo modelos gratuitos.** Unicorn no puede saber si la cuenta tiene facturación: con una paga, el proveedor podría cobrar. La ventana lo avisa.
- **Claves:** `UNICORN_KEY_SESSIONS_<PROVEEDOR>` en el almacén seguro, distintas de las de la web. Sin clave (o Cloudflare sin cuenta) el proveedor no participa.
- **Tiempos:** `response_secs` corre hasta que el proveedor empieza a responder; la respuesta entera tiene 120 s. Un servidor que manda las cabeceras antes de escribir solo queda limitado por los 120 s.
- **Descanso y pausa:** el intervalo entre pedidos y un límite de hasta 90 s no son fallos: el proveedor descansa y sigue el próximo. Si todos los que quedan descansan 90 s o menos, la corrida espera en vez de cargar el modelo local. Un fallo o una demora pausan `penalty_minutes`; quedarse sin cupo o una clave rechazada, `quota_hours` o hasta el vencimiento que informe el servidor. Un pedido que no entra pasa al siguiente sin castigo. La [clasificación](fuentes.md#prioridad-y-pausas-de-las-api) es la de la web, con pausas aparte (`sessions:<nombre>`).
- **Respuesta cortada, vacía o solo con razonamiento:** es un fallo. Guardarla avanzaría el historial y perdería el bloque.
- **Privacidad:** los fragmentos salen con los [secretos reconocidos](#corrida-unicorn-memory-sessions-la-lanza-la-tarea-programada) tapados, y nada garantiza que se reconozcan todos. No se guardan en `sources.db` (sin caché). Con `dev-log` solo queda proveedor, resultado, ms y tokens estimados. Los proyectos excluidos no se envían; no hay una exclusión solo para la nube.

`unicorn memory sessions-cloud` informa el estado; `sessions-cloud-test --provider N` hace un pedido con un texto fijo (nunca una conversación), levanta la pausa si anda y no castiga si falla; `sessions-cloud-resume --provider N` levanta la pausa.

## Base (`memory/sessions.db`, `store.rs`)

SQLite como la de archivos, con la misma apertura (`memory/db.rs`, `user_version` 3). Una base de otra versión no es tocada ni borrada por lecturas (`recall`, `sessions-status`, `sessions-list`, `sessions-topic`); la siguiente corrida o escritura explícita la descarta entera sin migración ni importación, vacía también `sessions-events.jsonl` y sus lotes para no trasladar interés a temas nuevos con el mismo ID, y empieza de cero (las conversaciones aún presentes en los clientes pueden volver a procesarse y las exclusiones de proyectos deben redefinirse; `relations.db` queda intacta). Tablas `projects`, `sources` (agente, sesión, offset y hash por historial), `messages` (sesión original, ID y huella de cada mensaje procesado; nunca su texto), `appearances` (en qué fuente, posición y fecha se vio), `session_links` (vínculos entre sesiones), `topics` (título, tags, vector), `notes` (agente, sesión, fecha, fragmentos sin respaldo y su bloque, identificado por el primer mensaje que se extrajo), `lines` (texto, vector), `line_origins` (fechas y orígenes que una línea recibió al combinarse con otras), `events` (interés), `state` (reloj del proyecto, última corrida, pendientes) y `batches` (lotes integrados). `sessions-events.jsonl`: los temas que mostró `recall`, que la corrida integra como `retrieved` o `used` con los mismos lotes que la memoria de archivos.

**Interés** por tema: ampliado 2, usado 1,5, mostrado 0,3 (tope 1), uno por tipo y sesión, con vida media de 200 bloques del reloj del proyecto. Piso 1 si alguna línea del tema menciona una decisión o un pendiente (`topics::mentions`: alguna palabra empieza con una marca como `decid`, `pendient` o `falt`; por palabra, no por subcadena, para que «búsqueda» no cuente como «queda»). **Tope** `[sessions] budget_mb` (500, entre 300 y 3072): cuando los temas pasan el 90 % se borran los de menor interés (los sin piso primero) hasta bajar al 75 %. El registro de lo ya leído (`sources`, `messages`, `appearances`, `session_links`) no cuenta para ese límite, porque borrar temas no lo achica: con muchísimas conversaciones el archivo puede pasar el tope.

### Identidad de los mensajes (`identity.rs`)

Decide antes del modelo si una intervención ya se procesó: dos extracciones del mismo mensaje rara vez dan el mismo texto, así que comparar notas no alcanza. Es una regla pura, sin vectores ni umbrales, sobre la intervención limpia y censurada, antes de unir respuestas y de recortar. `ready.rs` la aplica al explorar y `round.rs` otra vez antes de extraer, porque dos fuentes de una corrida pueden traer la misma copia. Un bloque donde todo es conocido registra su procedencia y el avance sin llamar al modelo.

| Evidencia, dentro de un proyecto | Resultado |
|---|---|
| Mismo agente, sesión original, ID y contenido | Copia |
| Mismo ID con otro contenido | Nuevo; las dos versiones quedan conocidas |
| Sin ID: misma fuente, rol, fecha, contenido y número de aparición | Relectura |
| Sesiones que el cliente vinculó: mismo ID o, si alguna no tiene uno comparable, igual rol, contenido y número de aparición | Copia |
| Igual texto sin nada de lo anterior (otro cliente, perfil o sesión) | Se conservan ambos |

Olvidar una nota o un proyecto no olvida sus mensajes: otra copia no la recrea.

| Agente | Sesión | ID de mensaje | Al bifurcar | Evidencia |
|---|---|---|---|---|
| Claude Code, Qoder | nombre del archivo; original, `sessionId` | `uuid` | `forkedFrom` trae la sesión y el `uuid` originales | [informes](https://github.com/get-bb/bb/issues/3185) de terceros y ejemplos armados; en Qoder, por usar el mismo formato |
| Codex | `session_meta.id`, solo la primera línea | no | `forked_from_id`: copia la historia con otras fechas. Con `history_base` no copia nada y no se vincula | [formato](https://github.com/daymade/claude-code-skills/blob/main/daymade-claude-code/read-codex-history/references/codex_rollout_format.md) de terceros y ejemplos armados |
| Qwen Code | `sessionId` | `uuid` | sin vínculo conocido: la copia se conserva | [informe](https://github.com/agentic-os-org/ANOLISA/issues/12079) de terceros |
| Copilot CLI | carpeta de la sesión | `id` del evento | sin vínculo conocido | [eventos](https://docs.github.com/en/copilot/how-tos/copilot-sdk/features/streaming-events) |
| MiniMax Code | `sessionId` de `manifest.json` | `message_id`, corto | sin vínculo conocido | ejemplos armados |
| Gemini CLI | `sessionId` de la primera línea | `id` | sin vínculo conocido | [informe](https://github.com/juliantanx/aiusage/issues/85) de terceros |
| Cursor | nombre del archivo; en `store.db`, `<id>/store` | no | los dos almacenes de un chat se vinculan por su ID | lector de [DAEX](https://github.com/arul28/DAEX/blob/main/docs/features/terminals-and-sessions/external-session-import.md) y ejemplos armados |
| Antigravity | carpeta bajo `brain/` | no | no | ejemplos armados |
| OpenCode | `session_v2.id` | `session_message.id` | `fork_session_id`: los mensajes copiados cambian de ID, así que se comparan por el vínculo | [informe](https://github.com/fangwangme/tokenpulse/issues/68) de terceros |
| Pi | `id` de la cabecera | `id` de la entrada, corto | `parentSession`: copia las entradas con su ID y su fecha | [código](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/src/core/session-manager.ts) y [formato](https://docs.pi.dev/latest/session-format) |
| Cline | nombre de la carpeta | `id` | sin vínculo conocido | [contrato](https://github.com/cline/cline/blob/main/sdk/packages/core/docs/messages-contract-v1.md) |
| Hermes Agent | `sessions.id` | `message_uid`, que no cambia al compactar | `parent_session_id`, salvo en un reinicio | [código y documentación](https://hermes-agent.nousresearch.com/docs/developer-guide/session-storage) |
| OpenClaw | `session_id` | `id` de la entrada; en una reescrita, el de la primera (`supersedesEntryId`) | `fork_source_session_id` y `previous_session_id` | [eventos](https://docs.openclaw.ai/reference/session-management-compaction/schema) y esquema público |
| Copilot Chat de VS Code | `sessionId` | `requestId` | sin vínculo conocido | [código](https://github.com/microsoft/vscode/blob/main/src/vs/workbench/contrib/chat/common/model/objectMutationLog.ts) |
| DAEX | nombre del archivo | `messageId`, si está | el ID que le puso al chat Codex, Claude Code, OpenCode, Pi o Copilot | [código y documentación](https://github.com/arul28/DAEX/blob/main/docs/features/chat/transcript-and-turns.md) |
| Zed | `threads.id` | solo en los mensajes de la persona | sin vínculo conocido | [código](https://github.com/zed-industries/zed/blob/main/crates/agent/src/db.rs) |

**DAEX** usa otros clientes por debajo, que guardan el mismo chat en su historial. Al pasarles el mensaje le antepone instrucciones (`[DAEX launch directive] … User request:`): la limpieza común las quita de cualquier historial, así las dos copias quedan iguales y las notas no las toman como de la persona.

**Límites.** Una copia sin vínculo se procesa otra vez. También un mensaje de DAEX cuyas instrucciones previas no empiezan con esa marca, uno que Cursor cortó distinto en cada almacén y una bifurcación de OpenClaw que cambie los ID. Zed y Cursor no guardan la fecha de cada mensaje: sus notas quedan sin fecha y no salen con `--since` ni `--until`. También la bifurcación de otra bifurcación de Claude Code hecha con `--fork-session`, que cambia los `uuid` en cada paso. Si una fuente sin ID se movió de lugar, es otra fuente. Dos continuaciones de sesiones vinculadas sin ID que escriben el mismo texto con el mismo número de aparición cuentan como copia.

### Líneas repetidas (`duplicates.rs`)

`unicorn memory sessions-duplicates` busca líneas de un mismo tema con igual texto, salvo espacios, mayúsculas y puntuación final; nunca por parecido. No escribe ni toma `sessions.lock`. Devuelve las notas examinadas, las líneas que sobrarían (`redundant`) y los grupos completos, cada uno con su huella (`fingerprint`), proyecto, tema y líneas con todos sus orígenes; la primera línea es la que queda. `kind` es el motivo:

- `verified`: salieron del mismo bloque, o sea que el modelo repitió la línea. El Manager los marca al abrir.
- `possible`: mismo texto en otro bloque. Puede haber ocurrido dos veces: los decide la persona.

La línea que queda de un grupo comprobado puede estar también en uno posible. Sin base o con una vacía, el resumen da cero; si la base es de otra versión o no se puede leer, es un error.

`unicorn memory sessions-combine --groups HUELLA…` combina solo los elegidos, y no con una corrida en curso. En una transacción vuelve a agrupar con la misma regla: si alguna huella ya no existe, no cambia nada y pide analizar de nuevo. Queda la línea con la fecha conocida más vieja (a igual fecha, la de menor id), con las fechas, agentes y sesiones de todas, y `unverified` si alguna lo era. Una nota sin líneas se borra y el vector del tema se recalcula con las notas que quedan, sin pasar por Blink. No cambia el interés, el avance ni los mensajes conocidos.

**Correcciones** (`edit.rs`, `unicorn memory sessions-edit --topic ID --title T` o `--note ID --lines '[{"id","text"}]'`; como el borrado, no con una corrida en curso): el título de un tema y el texto de las líneas de una nota, el título con el tope de la corrida (`topics::cut`) y las líneas completas. Un texto vacío borra la línea; una nota no puede quedar sin líneas, y una línea de otra nota no se toca. Lo corregido vuelve a pasar por Blink (`pipeline::with_vectors`, vectores de las líneas y de la nota; `topics::refresh_vector`, el del tema), así `recall` lo busca por significado; sin Blink solo las líneas corregidas quedan sin vector y el resto de la nota y el tema conservan los suyos. Si el tema o la nota ya no existen, responde `{"edited": false}` y el Manager lo muestra como error. No cambia fechas. El título de un tema lo pone la corrida solo al crearlo, así que una corrida posterior no pisa uno corregido.

## En caliente

- `unicorn recall ["tema"] [--since DÍA] [--until DÍA] [--project R]`: `recall/select.rs` elige los puntos, `recall/render.rs` arma la salida y `relevance.rs` puntúa. Un **punto** es una línea guardada: una idea completa.
  - **Puntos principales:** hasta `[recall] points` (16) entre todos los temas, del más al menos pertinente, siempre completos. Es un máximo: si responden 4, salen 4. No hay techo de tokens. Se agrupan por tema, en el orden de su mejor punto, y dentro del tema van de lo más nuevo a lo más viejo, para que el agente lea la evolución (propuestas, decisiones, reversiones).
  - **Encabezado:** `topic: TÍTULO · N points · DESDE..HASTA`, con los puntos del tema en el período. `… N more` cuenta los que el agente todavía no tiene. Cada punto lleva fecha y hora (o `unknown date`) y `(unverified)` cuando corresponde.
  - **Temas secundarios:** hasta `[recall] extracts` (8) temas que responden y no tienen puntos a la vista, bajo `-- more matches (unicorn recall "<title>" for one):`, con hasta 16 palabras alrededor de la que coincidió. Los demás se cuentan en `… N more topics`.
  - **Tags:** una línea `-- related tags:` para toda la respuesta, con hasta 5 tags de los temas mostrados del proyecto actual. Dan otras palabras para buscar: quedan afuera los que ya están en la consulta o en los títulos y los de más de 4 palabras. Van primero los que comparten varios de esos temas y pocos del resto de la memoria.
  - **Proyectos:** busca en todos. Los puntos del proyecto actual (el de la carpeta, o `--project R`) van primero, sin importar el puntaje; después los de otros, con `· project: RAÍZ`. En la lista secundaria van primero hasta 3 temas de otros proyectos (`select::OTHER_PROJECTS`), dentro de `recall.extracts`: si no, un proyecto con muchas coincidencias los dejaría siempre afuera.
  - **Responde o no:** 0,7 · coseno Blink + 0,3 · parte de las palabras de la consulta que están en el punto (las que solo están en los tags valen la mitad), más 0,2 si la consulta nombra el título del tema. Mínimo: 0,39 con Blink y 0,5 sin Blink (consulta o línea sin vector: solo palabras y bono). Las palabras que nombran el título se apartan y no diluyen a las demás.
  - **Orden:** el mismo puntaje sin el bono, sobre toda la consulta. Una palabra que está solo en el título o en los tags vale un cuarto. El bono lo reciben todos los puntos de un tema: en una lista única, un tema largo con una palabra en el título taparía a los demás.
  - **Palabras:** coinciden enteras, en singular o plural (`lote`/`lotes`, con 3 letras o más) o por sus 5 primeras letras. Las de pregunta o comparación (`cómo`, `quedó`, `what`, `vs`: `tokenize::is_filler`) no cuentan.
  - **Título exacto:** si la consulta tiene las mismas palabras y números que un título, ese tema va primero con sus 25 puntos más nuevos, respondan o no. Si tiene menos de `points`, se completa con los demás que responden.
  - **Memoria corta:** los puntos que este agente recibió en la ventana dejan su lugar a los siguientes, y la respuesta empieza con `-- N points already shown 40 s ago, omitted`. Si no queda ninguno: `-- no other points than those shown 40 s ago; change the words or the period`. Repetir un título sigue con los puntos más viejos. Un extracto no cuenta como visto ni suma interés al tema.
  - **Sin resultado:** `no session memory for this` y `-- topics here: A · B (unicorn recall "<title>")`, con los temas del proyecto actual (del período, si lo hay) del más reciente al más viejo, hasta 80 tokens.
  - **Medido** el 2026-12-14 ([spec](../archived/2612141703-recall-por-puntos/spec.md)), antes y después de elegir por puntos, con Blink: en una memoria de ejemplo, 14 de 15 respuestas en los dos casos y ninguna de las 2 ajenas. En una copia de una memoria real, 60 puntos buscados por tres palabras propias pasaron de 57 a 59 encontrados, sin perder ninguno, y 1 de 10 consultas ajenas devuelve algo, igual que antes. Tokens (caracteres / 4): en esas consultas puntuales la mediana bajó de 318 a 237 y el máximo subió de 902 a 1322; en 12 consultas amplias la mediana pasó de 829 a 1001 y el máximo de 902 a 1319. El mínimo tiene poco margen: en la calibración anterior el peor ajeno dio 0,388 y el acierto más bajo 0,402 ([spec](../archived/2612101358-recall-y-web/spec.md)).
  - Es una pista de conversaciones pasadas: si el código cambió después, vale el código.
- **Período** (`--since`, `--until`): días enteros en UTC, los dos incluidos; la CLI los lee con `calendar::parse_day` (`AAAA-MM-DD`, o `Nd`/`Nw` hacia atrás, `0d` es hoy) y el núcleo recibe días. Sin precisión de hora: dentro de esos días se busca el contenido. Filtra las **líneas** por día: un tema entra solo con líneas en el período y los conteos salen de ellas; lo que no tiene fecha queda afuera. Una línea combinada muestra todas sus fechas, entra si alguna cae en el período y se ordena por la más nueva de esas. Sin tema, muestra los puntos más nuevos del período, con el mismo formato y los mismos topes. Si no hay nada: `no session notes between <desde> and <hasta>`. Decisiones en el [spec archivado](../archived/2612081700-recall-fechas/spec.md).
- **Línea de inicio** (hook, `SessionStart`): si está activada y en alguno de los 50 temas más recientes del proyecto la nota con fecha más reciente (o la última guardada si ninguna tiene fecha; una línea combinada cuenta en su última fecha) contiene marcas de **pendiente** (no basta lo decidido), muestra hasta 3 títulos: `-- session memory: open items in "X"; run unicorn recall "<topic>"`. Esto evita avisar pendientes ya resueltos en notas posteriores sin ocultar las notas anteriores en `recall`.

## Manager y medición

El Manager usa `unicorn memory sessions-status|sessions-list|sessions-topic|sessions-edit|sessions-duplicates|sessions-combine|sessions-forget|sessions-exclude|sessions-calibrate|sessions-cloud|sessions-cloud-test|sessions-cloud-resume` (JSON); activación, calibración y tarea programada en [instalador.md](instalador.md). `sessions-forget` y `sessions-exclude` aceptan varios `--project`, en una transacción. Borrar un proyecto quita sus temas y su exclusión; el registro de lo ya leído queda, así que solo vuelve a aparecer con conversaciones nuevas. `unicorn admin sessions-eval` corre el mismo `pipeline.rs` sobre sesiones reales y deja `notes.md`, `grading.csv`, `blocks.jsonl` y `report.md` en `tmp/sessions-eval/<label>/`.

## Mejoras posibles

La calidad está aceptada para la primera versión: útil, no perfecta. Hay [mediciones antiguas](benchmarks.md#resultados-antiguos); diseño y decisiones en el [spec archivado](../archived/2612060229-unicorn-memoria-sesiones/spec.md).

- **Extracción:** Gemma usa «Decidido:» en cosas hechas, guarda algo de ruido (listas de pasos de un spec, comandos `git`) y a veces una opinión. Se ajusta el prompt (`extract::PROMPT`) y se valida con `sessions-eval`.
- **Unión de temas:** `JOIN` 0,6 sale de una muestra chica (uniones correctas 0,60–0,77, ajenas 0,53–0,57). Un tema que crece se compara contra su promedio, que se vuelve genérico: con el uso puede volver un tema «cajón de sastre».
- **Identidad sin medir:** copias omitidas y no detectadas, inferencias evitadas, y el tiempo, la memoria y el espacio que suman `messages` y `appearances` (no cuentan para el tope de espacio y solo se van al vaciar la memoria).
- **Umbrales y limpieza sin medir tras retirar reemplazos:** pesos y vida media del interés, tamaño de lote, cuánto ocupan las líneas casi iguales dentro del cupo de 5 líneas por tema en `recall` y cuántos temas completos se borran al limpiar por tope de espacio.
- **Mínimo de `recall` (0,39):** medido con una muestra chica (25 consultas sobre un proyecto real más una memoria de ejemplo) y con poco margen. Conviene ampliar la muestra con otras memorias. Una consulta en otro idioma que la nota (`batch size` contra «lotes») sigue sin salir: la similitud multilingüe da 0,18.
- **Recursos:** `llama-server` usa ~7,4 GB de RAM en una Iris Xe (la placa integrada toma la RAM del sistema) con E4B. El 12B ocuparía 9–10 GB: es una estimación, y falta comprobar que el margen de «modelo + 1 GB» le alcance. La reducción es de 11–14× en sesiones cortas.
- **Motores:** CUDA y MLX descartados por ahora (Vulkan cubre NVIDIA, CUDA pesa 230–600 MB más, macOS usa Metal). `sessions-eval` mide solo el modelo local.
- **Agentes:** Devin Local no se lee. Según un [relevamiento de terceros](https://github.com/Icaro0310/devin-internals-spec), la CLI guarda en `sessions.db` y la aplicación de escritorio en `acp-messages/*.db`, dos formatos distintos; falta una muestra o documentación oficial del cliente que integra el Manager. Tampoco se leen los `.pb` cifrados de Antigravity.
- **Fuentes nuevas sin medir:** cobertura con sesiones reales, atribuciones incorrectas, omisiones y duplicados, duración y memoria de una pasada (estos clientes se releen enteros al cambiar) y cuánto suma `ruzstd` al binario.

## Sin verificar

- **`recall`:** el lugar de otros proyectos en la lista secundaria (`OTHER_PROJECTS`) está probado solo con tests, y las opciones `recall.points` y `recall.extracts` no se abrieron en la ventana del Manager.
- **Sesiones Cloud con conversaciones reales:** los seis proveedores se configuraron con claves reales sin errores (2026-12-12), pero falta una corrida. Falta confirmar los textos de cupo de Groq, Google y OpenRouter, que Google baje el razonamiento de Gemma con `reasoning_effort: minimal`, y la calidad de las notas de cada modelo.
- **Gemma 4 12B:** nunca se cargó. Su arquitectura (`gemma4`) es la de E4B y la build fijada la conoce; faltan calidad, memoria y velocidad.
- Una semana de uso real: temas creados, rechazos por cita, tamaño de la base, cuántas veces sale la línea de inicio y la corrida sin cambios (< 1 s, en `sessions-status`).
- `pipeline::fit` con un bloque real que no entra en el contexto (cubierto por test).
- La tarea programada completa en Linux y macOS.
- Las señales de inactividad de Linux (qué escritorios publican `IdleHint`) y de macOS (`ioreg`, `pmset` desde el LaunchAgent), y `PR_SET_PDEATHSIG` con `llama-server` real: escritas según la documentación y probadas con texto de ejemplo.
- Los lectores de Qoder, Qwen, Copilot CLI, Gemini CLI, Cursor, Antigravity, Pi, Cline, Hermes Agent, OpenClaw, Copilot Chat de VS Code, DAEX y Zed, escritos según su documentación o su código (2026-12) y probados en Windows con ejemplos armados: sin una sesión real no está confirmado que generen notas.
