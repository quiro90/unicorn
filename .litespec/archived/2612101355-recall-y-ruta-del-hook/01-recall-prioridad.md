# 01 Recall por prioridad de proyecto

Resultado: `recall` busca en todos los proyectos. Los temas del proyecto actual van primero y los de otro proyecto dicen de cuál son. La IA encuentra la respuesta en un solo turno.

## Decisiones

- `Query.project` pasa a ser `&str`, el proyecto actual, que antes era `Option`. La CLI siempre lo conoce y no hay otro constructor.
- Orden: una sola vez, en `search()` de `crates/unicorn-core/src/memory/sessions/recall.rs`. Es un orden estable por «de otro proyecto», aplicado sobre el orden propio de cada modo (relevancia o fecha).
- `Found.project: Option<String>` (nuevo) tiene la raíz cuando el tema es de otro proyecto. `render` e `index` la muestran como `· project: RAÍZ`.
- `topics_here` (sin resultado) lista solo los temas del proyecto actual: el «here» lo dice.
- El índice vacío (`-- N more topics` + `… N more`) pasa cuando el tope ya está consumido. El índice recibe un piso de `HERE_TOKENS` para listar algunos títulos. La salida puede pasar el tope en ese piso.
- `start_line` no cambia: es del proyecto actual.
- Se borra `--all` en `crates/unicorn-cli/src/recall.rs`.

## Tareas

- [x] `topic_rows` sin filtro, con la raíz (`TopicRow`, nuevo); `Found.project`; orden en `search`.
- [x] `render` e `index` con `project:` (`project_mark`); piso del índice.
- [x] CLI sin `--all`.
- [x] Tests: `other_projects_come_after_the_current_one_and_say_which` y `the_index_names_topics_even_when_the_ceiling_is_used_up`. Sin el piso, el segundo falla.
- [x] SKILL: `unicorn recall "title/1-3 words" [--since 3d] [--until 1d] (UTC; code wins; this project first)`, 449 tokens.
- [x] Docs: `memoria.md` (En caliente) y `cli.md`.

## Evidencia

- `cargo test -p unicorn-core recall`: 18 ok. `cargo test -p unicorn-cli`: ok.
- Manual, con una copia de `sessions.db` en una `UNICORN_HOME` aislada: desde el repo, `recall "boleta"` mostró 3 temas de Alexia con `project: C:\Educaria\Alexia CL\Desarrollo` y un índice con su título.

Docs: memoria (En caliente). `recall` busca en todos los proyectos, el actual primero y los demás con `· project: RAÍZ`. `--all` ya no existe. El índice tiene un piso de 80 tokens.

## Aceptación

- `cargo test -p unicorn-core recall` y `cargo test -p unicorn-cli` verdes.
- Manual: desde el repo, `recall "boleta"` muestra los temas de Alexia con `project:`.
