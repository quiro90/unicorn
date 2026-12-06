# 02 · Sin segundo recorrido cuando el alcance no tiene documentos ni comprimidos

## Resultado

`real::with_opaque` junta en un recorrido rápido los documentos y comprimidos del alcance. Sin ninguno no suma nada; con alguno, `builtin::search_opaque` y `files_opaque` trabajan solo sobre esa lista, sin recorrer el árbol otra vez.

## Decisiones locales

- `walk::opaque_files(roots, hidden, ignore, max_depth) -> Vec<PathBuf>` (nuevo): `ignore::WalkBuilder::build_parallel`, solo nombres (`content::is_opaque_file`), con las reglas de ocultos, ignore y profundidad de la herramienta; ordenado por ruta.
- `builtin::Scope` con `search_scope` y `files_scope` (nuevos; reemplazan a `search_targets` y `files_targets`): raíces, ocultos, ignore y profundidad del comando. También sirven a `names_opaque`.
- `search_in` y `files_in` reciben `candidates: Option<&[PathBuf]>`: con candidatos, la búsqueda arma los archivos con `candidate_files` (mismos filtros de nombre y exclusiones) y el listado con `candidate_visits`, que agrega las carpetas de cada candidato para que `-prune` y la profundidad sigan igual.
- Revisión: el contrato original era un chequeo `any_opaque -> bool` con salida temprana. Al medir, con un solo tar en `node_modules` el motor interno volvía a recorrer las 41.000 entradas; juntar la lista evita ese segundo recorrido.

## Tareas

- [x] `walk::opaque_files` y los alcances en `builtin`.
- [x] `real::with_opaque` junta la lista y la pasa al motor interno.
- [x] Tests: `opaque_files_follow_the_tool_rules` (sin docx, docx en carpeta ignorada para `rg`, profundidad de `ls`, tgz en la raíz); los tests de punta a punta del cambio anterior siguen igual.
- [x] Medición en debug, este repo.
- [x] Docs: `cli.md` (costo de la suma).

## Aceptación y verificación

- `cargo test -p unicorn-core`: 433 pasan (2026-12-06).
- Medición (debug, 2026-12-06): `unicorn find crates -name "*.toml"` (sin comprimidos) 0,3 s; `unicorn find . -name "*.toml"` 1,2 s (el árbol tiene `bench/work/cli-install/node_modules/tar-fs/test/fixtures/invalid.tar`; sin la suma tardaba 0,7 s); `unicorn rg -n` 0,4 s, igual que sin la suma.
