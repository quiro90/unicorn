# 06 · OpenCode desde `opencode.db`

Requiere: 03.

## Resultado

La memoria de sesiones arma notas de las sesiones de OpenCode leyendo su base SQLite en solo lectura, sesión por sesión, avanzando por número de mensaje en vez de bytes.

## Formato

- Base: `~/.local/share/opencode/opencode.db` (también en Windows, visto en el equipo del usuario el 2026-12-07; si no existe, probar `%LOCALAPPDATA%\opencode\opencode.db`). Modo WAL: abrir con `mode=ro` y tolerar que esté ocupada (si falla, se saltea la corrida para OpenCode).
- Esquema actual (v2, visto en el equipo del usuario: 52 sesiones):
  - `session_v2(id, directory, time_updated, parent_id, time_archived, …)`: `directory` es el `cwd`.
  - `session_message(id, session_id, type, seq, time_created, data)`: un registro por mensaje, `data` JSON.
  - `session_part(message_id, session_id, ordinal, type, data)`: partes de cada mensaje (texto, herramientas, razonamiento).
- Esquema v1 (`session`, `message`, `part`), anterior a OpenCode 2.x: no se lee (sin retrocompatibilidad; si solo existe v1, se saltea).

Fuentes: groundedby.com/agents/opencode, deepwiki sst/opencode «storage and database», PR thiga-co/tokstat#2; esquema confirmado localmente.

## Diseño

- `Source` de OpenCode: uno por sesión, con `path` virtual `<ruta de opencode.db>#<session_id>`. Así `sources`, `seen` y las notas (`session` = id de OpenCode) funcionan sin cambios de esquema.
- Avance: `offset` = último `seq` procesado; `modified` = `time_updated` de la sesión; `size` = cantidad de mensajes; `head_hash` = hash del `id` de sesión (no cambia). Una sesión sin cambios (`time_updated` igual) no se vuelve a leer.
- `Message::offset` = `seq` del mensaje, para que el corte en bloques y el avance sigan funcionando igual.
- Solo sesiones raíz (`parent_id` nulo: las hijas son subagentes) y no archivadas.
- Texto: mensajes de usuario y asistente; de sus partes, solo las de tipo texto. Se aplican `clean` y la redacción de secretos como en los otros agentes.
- El descubrimiento y la lectura viven en un archivo **nuevo** `crates/unicorn-core/src/memory/sessions/opencode.rs` (es el único lector que no es por líneas); `history::discover` lista las sesiones y `transcript::read` delega en él para `Agent::OpenCode`. `history::head_hash` y la lectura de tamaño/fecha en `run::explore` necesitan un caso para rutas virtuales: obtenerlos del lector de OpenCode en lugar de `std::fs::metadata`.

## Tareas

- [x] `opencode.rs`: listar sesiones (id, directory, time_updated, cantidad) y leer mensajes desde un `seq`.
- [x] Integración en `discover`, `transcript::read` y `run::explore` (metadatos de rutas virtuales).
- [x] Test con una base SQLite creada en el test con el esquema v2 mínimo: dos sesiones (una hija que no se lee), mensajes con partes de texto y de herramienta; una segunda lectura desde el `seq` guardado devuelve solo lo nuevo.
- [x] Test: base inexistente o sin tablas v2 → sin historiales, sin error.

## Aceptación

- `cargo test -p unicorn-core sessions` pasa.
- Usuario (manual): con OpenCode instalado, «Procesar ahora» y luego Memorias → Sesiones muestra notas con agente `opencode` en su proyecto.

Docs: pendiente (paso 07).

## Resultado (2026-12-07)

- Hecho: `sessions/opencode.rs` (`sources`, `stamp`, `head_hash`, `read`); `run::explore` usa `transcript::stamp` y `transcript::head_hash`, que delegan para rutas virtuales. Sin cambios en `sessions.db`.
- El texto del usuario está en `session_message.data.text` y el del asistente en las partes `text` de `session_part` (`content` viene vacío). La fecha, en `data.time.created` (ms).
- Tests: lectura desde el último `seq`, mensajes nuevos, sesión hija y `idle` afuera; base ausente o v1 sin resultados.
- Prueba con datos reales (solo lectura, sin modelo): 52 sesiones, 129 mensajes, todos con carpeta.

Docs: `memoria.md`, `estado.md`.
