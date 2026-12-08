# 01 · Lotes de eventos recuperables y compartidos

**Resultado.** Las dos memorias toman, integran y confirman sus registros de eventos con la misma mecánica: un lote cortado se retoma en la siguiente corrida, un lote ilegible no se borra y un lote ya guardado no se cuenta dos veces. Cada memoria sigue interpretando sus propias líneas.

**Punto de partida.**
- Memoria de sesiones, `integrate_events` ([sessions/run.rs:607](../../../crates/unicorn-core/src/memory/sessions/run.rs)): renombra a `sessions-events.jsonl.taking`; si el proceso se corta, ese archivo no se vuelve a leer nunca (el siguiente `rename` falla porque no hay registro y devuelve `Ok`). `read_to_string(...).unwrap_or_default()` convierte un fallo de lectura en un lote vacío que después se borra.
- Memoria de archivos, `integrate`/`take` ([events.rs:72](../../../crates/unicorn-core/src/memory/events.rs)): recupera `events.<pid>.jsonl` pendientes, pero borra también el que no pudo leer. Si el corte llega entre el `commit` y el borrado, el lote se integra dos veces.
- Escritura duplicada: `events::append` (una sola escritura por línea) y `log_shown` ([recall.rs:375](../../../crates/unicorn-core/src/memory/sessions/recall.rs)) abren el registro cada uno a su manera.
- Vaciado duplicado: `memory::forget_all` ([memory/mod.rs:43](../../../crates/unicorn-core/src/memory/mod.rs)) conoce el patrón de nombres de los pendientes; `sessions_run::forget_all` ([sessions/run.rs:218](../../../crates/unicorn-core/src/memory/sessions/run.rs)) no borra `.taking`.

**Decisiones.**
- Módulo nuevo `memory/batch.rs`, solo con la mecánica de archivos y una tabla de lotes:
  - `append(path, lines)`: una escritura con `create+append` (reemplaza `events::append` en su parte de archivo y la apertura de `log_shown`).
  - `take(path) -> Vec<Pending>`: renombra el registro a `<stem>.<pid>-<nanos>.jsonl` (nombre único aunque se reuse el pid) y devuelve ese lote más los pendientes de corridas cortadas. `Pending { file, name, text: io::Result<String> }`.
  - `claim(tx, name) -> Result<bool>`: inserta `name` en la tabla `batches` dentro de la transacción del llamador; `false` si ya estaba (lote integrado antes de un corte), y entonces no se aplica.
  - `finish(&[Pending])`: tras el `commit`, borra los archivos leídos y después su fila en `batches`. Una fila sin archivo (corte entre los dos borrados) se limpia en el siguiente `take`.
  - `forget(path)`: borra el registro y todos los pendientes; lo usan los dos `forget_all`.
- Un `Pending` con `text` en error no se reclama ni se borra: queda para la próxima corrida.
- La tabla `batches(name TEXT PRIMARY KEY)` se crea en el esquema de `memory.db` y de `sessions.db`, sin migración (estado desde cero).
- Las líneas que no parsean se siguen saltando, como hoy.

**Tareas**

- [x] Crear `memory/batch.rs` con `append`, `take`, `claim`, `finish` y `forget`, con comentarios del porqué (nombre único, borrar después del `commit`).
- [x] `events::integrate` y `integrate_events` pasan a: `take` → transacción (`claim` + aplicar sus líneas) → `finish`. Borrar `events::take` y el `.taking`.
- [x] `events::append` y `log_shown` escriben con `batch::append`.
- [x] Los dos `forget_all` usan `batch::forget`. Borrar el armado de nombres en `memory/mod.rs`.
- [x] Esquemas: tabla `batches` en las dos bases.
- [x] Docs: `memoria.md` (cómo se integran los eventos y qué pasa ante un corte) y `estado.md` (nombres de los lotes pendientes).

**Comprobaciones (requeridas).**
- `batch`: un pendiente de una corrida anterior se devuelve en `take`; un pendiente ilegible (directorio con ese nombre, por ejemplo) no se borra en `finish`; `claim` dos veces el mismo nombre devuelve `false` la segunda.
- Memoria de archivos y de sesiones: simular el corte después del `commit` (integrar, restaurar a mano el archivo del lote) y volver a integrar → el contador de cada evento no cambia.
- Sesiones: un `.jsonl` pendiente con nombre de lote, sin registro nuevo → la corrida lo integra.
- El test existente de línea inválida ([sessions/run.rs:1032](../../../crates/unicorn-core/src/memory/sessions/run.rs)) sigue pasando.

**Hecho (2026-12-07).** `memory/batch.rs` (`append`, `take`, `claim`, `finish`, `any`, `forget`) usado por `events::integrate`, `sessions::run::integrate_events`, `log_shown` y los dos `forget_all`. `take` excluye el registro vivo de la lista de lotes (antes podía tomarlo mientras otro proceso agregaba). `integrate_pending` también corre si solo quedó un lote. Tests: los 4 de `batch`, `a_batch_saved_before_a_cut_is_not_counted_twice` (archivos), `a_batch_left_by_an_interrupted_run_is_integrated_next_time` (sesiones). `over_budget_the_weakest_pairs_go_first` pasa a un margen de dos páginas por la tabla `batches` vacía.
Docs: memoria — mecánica de lotes común (`batch.rs`, tabla `batches`, borrar después del `commit`); estado — nombres `<registro>.<pid>-<hora>.jsonl`.
