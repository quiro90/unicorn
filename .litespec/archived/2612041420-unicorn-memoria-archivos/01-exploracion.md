# 01 · Exploración de historiales y Git

**Recorrido actual.** `main.rs` atiende comandos ocultos como `unicorn engine`. Los historiales locales confirmados en la PC del usuario son Claude Code (`~/.claude*/projects/<proyecto>/*.jsonl`: `cwd`, `tool_use` con `file_path`, `pattern`, `command`) y Codex (`~/.codex/sessions/AAAA/MM/DD/*.jsonl`: `session_meta` con `cwd`, `function_call` y `custom_tool_call` con comandos y parches). Claude Code borra sus historiales a los 30 días (`cleanupPeriodDays`).

- [x] Comandos ocultos `unicorn memory explore`, `unicorn memory status` (JSON para el Manager: proyectos, archivos, pares, tamaño, tope, exploración en curso) `unicorn memory list --project RUTA [--filter TEXTO] [--offset N] [--limit N]` (JSON: archivos con sus relaciones y puntajes, para la vista Controlar) y `unicorn memory forget --project RUTA [--file RUTA | --pair A B] | --all` (un proyecto, un archivo con sus relaciones, una relación, o `--all` para vaciar). El Manager no abre SQLite: el formato es de `unicorn-core`.
- [x] Flujo de `explore`, con `explore.lock` y prioridad baja:
  1. integrar `events.jsonl` (paso 02);
  2. **agentes:** por cada agente con lector, encontrar sus historiales y leer desde el `offset` guardado (si cambió `head_hash`, desde 0). Por turno (de un mensaje del usuario al siguiente) sacar solo rutas: archivos leídos o editados, y la búsqueda que los precedió como huella de palabras. Los archivos del mismo turno suman uso conjunto; la búsqueda suma búsqueda → archivo. Sin texto de la conversación;
  3. **proyectos:** agrupar por `project_root` del `cwd`, saltear los excluidos y las rutas fuera de la raíz;
  4. **Git**, si la raíz tiene `.git`: `git log --name-only --no-merges --format=%H` desde `last_commit` (la primera vez, hasta 5.000 commits). Commits con más de 50 archivos se ignoran; los demás suman `1/(n−1)` a cada par. Sin `git` en el PATH, se saltea con un aviso en `explore.json`;
  5. **limpieza:** revisar los archivos guardados de cada proyecto explorado; el que ya no existe se borra con todos sus pares y sus búsqueda → archivo. Un proyecto cuya raíz ya no existe se borra entero;
  6. guardar en lotes cortos (cada ~500 commits o cada historial) y actualizar `explore.json` en cada lote.
- [x] Un lector por agente, como funciones de un módulo (`memory/history.rs`: `claude_line` y `codex_line`), sin trait. Un formato desconocido se saltea sin cortar la exploración.
- [x] Cancelación: el Manager termina el proceso por su PID; al volver a lanzar se retoma desde los `offset` y `last_commit` guardados.
- [x] Pruebas con historiales de ejemplo armados en el test (no los reales) y un repo Git temporal: turno con lecturas y edición → pares y búsqueda → archivo; commit grande ignorado; re-exploración incremental (sin duplicar pesos); historial reemplazado; proyecto excluido; archivo borrado del disco desaparece con sus relaciones; raíz borrada desaparece entera; lock con PID muerto; dos exploraciones a la vez; cancelación a mitad de camino deja la base consistente.

**Aceptación.** Explorar dos veces seguidas no cambia los pesos. Una exploración cortada y retomada da el mismo resultado que una completa.

**Verificación (2026-12-04).** Pruebas en `history.rs` (turnos de Claude con búsqueda y archivos en orden, rutas de Codex en texto de herramientas con `cwd` al retomar, línea a medio escribir, descubrimiento de perfiles, `:línea` sin romper `C:\`), `git.rs` (commit grande, repo real incremental) y `explore.rs` (no suma dos veces, poda de archivos y raíces, lock vivo y muerto, historial reemplazado). La prioridad baja la pone el Manager al lanzar. Exploración real: 280 historiales, 87 s en debug. Las copias `api-request-blob` de Claude se saltean.
