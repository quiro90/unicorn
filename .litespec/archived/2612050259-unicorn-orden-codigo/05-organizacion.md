# 05 · Archivos y funciones largas

**Resultado:** los archivos y funciones más largos se dividen **solo donde ya hay un corte claro** (marcas de sección, fases comentadas, ramas de un `match`). Solo se mueve código; no cambia ninguna lógica.

Va después de 02–04 porque toca los mismos archivos: así se evitan conflictos y se mueve código ya limpio.

## Tareas

- [x] `run/builtin.rs` (1097 líneas) → `run/builtin/{mod,search,files,read}.rs` según las marcas de sección (27 búsqueda, 477 archivos, 781 lectura); `ignored`, `parse_num`, `is_binary` y `split_ps_list` van a `mod.rs`. En el mismo archivo:
  - `search_spec` (69-190) se divide por rama del `match`: `rg_grep_spec` y `select_string_spec`.
  - `s.gitignore && !s.no_ignore` se calcula una vez (324-329).
  - `Search::case_insensitive()` reemplaza la lógica de mayúsculas repetida en 247-252 y 385-386.
  - El texto `"built-in {}"` se arma en un solo helper (397, 471, 775, 1042).
- [x] `run/web/online.rs::download` (696-788): `curl_download` y `pwsh_download`.
- [x] `run/page.rs::lines` (195-377, `too_many_arguments`): extraer el bucle de alta relevancia (227-310).
- [x] `run/analyze.rs::rank_lines`: tres funciones (armar unidades, puntuar, omitir/rescatar), ya sin las repeticiones que saca el paso 04.
- [x] `neural.rs::apply_embeddings` (543-649, `too_many_arguments`): separar el bucle de ventanas (561-616) del cierre (617-648). Si el `allow` deja de hacer falta, se quita.
- [x] `memory/explore.rs::run` (93-182): `learn_agents`, `learn_git` y `cleanup`, siguiendo las fases ya comentadas.
- [x] `context.rs`: los tests (836-1569) pasan a `context/tests.rs`.

## Aceptación

- Requerido: la línea base no cambia; fmt, clippy y tests pasan; ningún `#[allow(clippy::too_many_arguments)]` nuevo.
- Revisión: en el diff de cada archivo dividido, el código solo se mueve y no cambia.

## Resultado

Estado: **done** (2026-12-05). Lo hizo un subagente; lo revisé y volví a verificar.

- `run/builtin/`:
  - `mod.rs` tiene los helpers comunes y re-exporta la misma API (`files`, `Slice`, `apply_slice`, `read`, `read_slices`, `read_text`, `search`, `single_pattern`).
  - `search.rs`: `search_spec` llama a `rg_grep_spec` o `select_string_spec`; `ignore_files` se calcula una vez; `Search::case_insensitive()`.
  - `files.rs` y `read.rs`.
  - El texto `"built-in {}"` se arma en `builtin::engine(tool)`.
- `online.rs`: `curl_download` y `pwsh_download`.
- `page.rs`: `high_relevance` sale de `lines`.
- `analyze.rs`: `rank_lines` llama a `build_units`, `score_units` y `keep_related` (`UnitKey`).
- `neural.rs`: `measure_windows` y `rank_measured`.
- `explore.rs`: `learn_agents`, `learn_git` y `cleanup`.
- `context/tests.rs`: `context.rs` bajó de 1582 a 850 líneas.
- Siguen los dos `allow(too_many_arguments)` (`page::lines` con 9 argumentos y `apply_embeddings` con 8). Quitarlos pedía una estructura de parámetros nueva, que este paso no quería agregar. No se agregó ninguno.
- Checks (míos): `cargo fmt --all --check` ok, clippy `-D warnings` ok, `cargo test --workspace` (385 + 19 + 17 + 8) ok, línea base `IGUAL`.

Docs: cli: el respaldo interno está en `run/builtin/` (`search`, `files`, `read`).
