# 01 Núcleo y CLI: `unicorn memory sessions-edit`

## Resultado

`unicorn memory sessions-edit` cambia el título de un tema o las líneas vigentes de una nota, aplica las reglas acordadas y deja los vectores al día, así `recall` encuentra el texto nuevo. `sessions-topic` devuelve el id de cada línea.

## Interfaz (la consume el paso 02)

- `unicorn memory sessions-edit --topic <id> --title <texto>` → `{"edited": bool}` (`false` si el tema no existe).
- `unicorn memory sessions-edit --note <id> --lines '<json>'` con `[{"id": <línea>, "text": "<texto>"}, …]` → `{"edited": bool}`.
- `--topic` y `--note` se excluyen (clap `conflicts_with`, como `SessionsForget`). Error (salida distinta de 0, mensaje en inglés) con una corrida en curso, título vacío, un id de línea que no es vigente de esa nota, o si la nota quedaría sin líneas.
- `LineView` suma `id: i64` (también en `sessions-topic`).

## Decisiones locales

- **Módulo nuevo** `crates/unicorn-core/src/memory/sessions/edit.rs` con `rename_topic(c, topic, title)` y `edit_note(c, note, &[LineEdit], embed: Embed)`; `LineEdit { id, text }` (nuevo, `Deserialize`). Las reglas viven solo acá.
- **Línea vacía** (tras `trim`) = se borra esa fila de `lines`. Las líneas vigentes que no vienen en la lista quedan como están. Las reemplazadas no se pueden tocar.
- **Recorte:** el de `topics::clamp` pasa a una función compartida (`topics::cut` o similar, `pub(super)`) que usan `clamp` y `edit`; `MAX_TITLE`/`MAX_LINE` siguen en `topics.rs`.
- **Vectores:** se arma el `Note` vigente de la nota desde la base (título de la nota, tags, «sin respaldo», líneas vigentes ya editadas) y se pasa por `pipeline::with_vectors` (hoy privado: `pub(super)`); se escriben el vector de la nota y el de cada línea. El promedio del tema sale de `refresh_topic` a una función propia (p. ej. `refresh_vector(c, topic)`) que usan la corrida y la edición. Sin Blink (`embed` → `None`) se guarda el texto con vectores vacíos, igual que la corrida.
- **Sin reemplazos al editar:** lo que escribe la persona no marca ni desmarca `replaced_by` de otras líneas; la fecha del tema (`updated`) y la de la nota no cambian. El título del tema no tiene vector (recall lo usa por palabras).
- **Todo en una transacción** (`Store::write`). El CLI repite el patrón de `SessionsForget`: `not_while_processing`, `open_sessions`, y el mismo `embed` que arma `run_sessions` (extraerlo a una función si hoy está en línea, para no duplicarlo).

## Tareas

- [x] `topics.rs`: recorte compartido, `refresh_vector` extraído de `refresh_topic`, `LineView.id` en `view`.
- [x] `pipeline.rs`: `with_vectors` visible para `edit`.
- [x] `edit.rs` (nuevo) + `pub mod edit` en `sessions/mod.rs`.
- [x] `crates/unicorn-cli/src/memory.rs`: `SessionsEdit` y `embed` compartido.
- [x] Docs: `memoria.md` (Base/Manager: `sessions-edit`, qué se recalcula, que el título no lo pisa una corrida).

## Aceptación (tests en `edit.rs`, base temporal, `embed` falso)

- Renombrar cambia el título; un título vacío falla; uno largo se recorta a `MAX_TITLE`; un tema que no existe da `false`.
- Editar una línea cambia su texto y su vector, el de la nota y el promedio del tema (con `embed` falso que devuelve vectores distintos por texto).
- Una línea vacía se borra; dejar la nota sin líneas falla y no cambia nada.
- Un id reemplazado o de otra nota falla y no cambia nada.
- `replaced_by`, `updated` y la fecha de la nota quedan igual.
- `view` devuelve los ids de las líneas.
- Requeridos: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

## Resultados

- Hecho como se planeó. `topics::cut` (recorte compartido), `topics::refresh_vector` (lo usa `refresh_topic`), `pipeline::with_vectors` `pub(super)`, `topics::tests` `pub(super)` para que `edit` reuse sus ayudantes de prueba. `embed_text` en el CLI lo comparten la corrida y `sessions-edit`.
- 5 tests nuevos en `edit.rs`; `cargo test -p unicorn-core --lib memory::sessions`: 85 ok. Prueba a mano con base vacía: `--topic 1 --title x` y `--note 1 --lines …` → `{"edited":false}`; `--topic` sin `--title` lo rechaza clap.

Docs: memoria.md › Base — `sessions-edit` (`edit.rs`) corrige título y líneas vigentes con los topes de la corrida y recalcula los vectores Blink de línea, nota y tema; vacío borra, la nota no queda sin líneas, no cambia fechas ni marca reemplazos; una corrida posterior no pisa un título corregido.
