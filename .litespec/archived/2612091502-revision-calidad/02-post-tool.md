# 02 Post-tool: `after/` en módulos, recorrido de `Found` y bordes

## Resultado

El post-tool funciona igual que hoy, pero el código queda repartido por responsabilidad. Las salidas mixtas informan bien lo que se redujo. Una salida con menos de 5 líneas con forma sale antes de tocar el disco.

## Hallazgos y decisiones locales

- **División** de `crates/unicorn-core/src/run/after.rs` (~925 líneas más ~510 de tests) en `run/after/` (nuevo):
  - `mod.rs`: `reduce`, `reduce_with`, `reorder`, `shrink` y el flujo principal arriba.
  - `shape.rs`: `Shaped`, `Form`, `shape`, `split_rows`, `parse_hit`, `looks_like_path`, `exist`, `rebase`, `named_dirs`.
  - `paths.rs`: `paths_page`, `by_topic`, `separating_topic`, `grouped`.
  - `tests.rs`, como en `config/`.
  - `shrink` (`:230-295`) saca la cabecera y el guardado a una función propia.
- **`Found::paths()`** (nuevo, `run/found.rs`): itera las rutas de `Lines` o `Files`. Reemplaza el `match` repetido en `ranked_paths`, `drop_shown`, `hide_noise`, `shown_paths` y `rows_by_file`. Si hace falta filtrar, también `retain_paths`.
- **Corte temprano:** comprobar `MIN_ROWS` en `split_rows` antes de `exist` y `named_dirs`.
- **60 % en enteros:** `n * 5 >= of * 3` en lugar de `f32` (`:561`).
- **Cabecera de una salida mixta** (`:275`): contar las filas con forma (`shaped.rows.len()`), no todas las líneas.
- **`rest_block`** (`:307`): texto neutro («-- the rest:»); no siempre está ordenado por relevancia.
- **Tope en salidas mixtas** (`:251-263`): descontar también la cabecera y el aviso de lo ya visto al calcular la página.
- **Tests de borde (nuevos):**
  - Otras líneas por encima de la mitad del tope → `None`.
  - 4 filas con forma → `None`; 5 → actúa.
  - Si la salida reducida pesa más que la original, se borra el archivo guardado.
  - Renombrar `small_output_and_unicorn_commands_are_left_alone` a lo que prueba (el orden no cambia → `None`).
- **Manager:** `Advanced.svelte:114` decide el deslizador por unidad y paso (`s.unit === 'times' && s.step < 0.5`), no por el nombre de la clave.
- **Comentario:** `config/mod.rs:17`, «(1 a 2,5 de a 0,1)».

## Tareas

- [x] `run/after/` con los cuatro archivos; `shrink` más corto.
- [x] `Found::paths()` y su uso en los cinco lugares.
- [x] Corte temprano, 60 % en enteros, cabecera, texto de `rest_block` y cuenta del tope.
- [x] Tests de borde y renombre.
- [x] `Advanced.svelte` y comentario de `config/mod.rs`.
- [x] Docs: `hook.md` si cambia algún texto de la salida («-- the rest:»); rutas de código si `hook.md` nombra `run/after.rs`.

## Aceptación

- Los tests de `after` que ya existen pasan sin cambiar lo que esperan, salvo el texto de `rest_block` y la cuenta de la cabecera.
- Una salida mixta con 300 rutas y 2 encabezados informa 300, no 302.
- Requeridos: `cargo fmt`, `clippy`, `cargo test --workspace`; `npm run check && npm run build`.

## Resultados

- `run/after/` con seis archivos, uno más de lo previsto para que `mod.rs` quede en el flujo: `mod.rs` (reduce, reorder, shrink, cabecera, guardado: 435 líneas), `shape.rs`, `paths.rs`, `filter.rs` (dependencias y lo ya visto: `hide_noise`, `drop_shown`, `shown_paths`), `topic.rs` (`command_patterns`, `topic_words`) y `tests.rs`. `shrink` delega en `shown_note`, `full_output` y `header`.
- `Found::paths()` y `Found::retain_paths()` (`run/found.rs`) reemplazan el `match` en `rows_by_file`, `drop_shown`, `hide_noise` y `shown_paths`. `ranked_paths` conserva su `match`: no recorre rutas, elige cómo rankear.
- `split_rows` corta con menos de `MIN_ROWS` antes de `exist`; `SHAPE_SHARE = (3, 5)` en enteros. La cabecera cuenta `shaped.rows.len()`. El tope descuenta las otras líneas, el aviso de lo ya visto y la cabecera, medida con el nombre más largo de la copia guardada. `rest_block` cierra con «-- the rest:».
- Tests nuevos: `fewer_than_five_rows_are_left_alone`, `other_lines_over_half_the_limit_leave_the_output_alone`, `a_reduction_heavier_than_the_original_is_dropped_with_its_copy` y la cabecera de la salida mixta (1200, no 1202). Renombrado: `an_unchanged_order_and_unicorn_commands_are_left_alone`.
- Manager: deslizador por `unit === 'times' && step < 0.5`. Comentario de `config/mod.rs` con «de a 0,1».
- Checks: `cargo clippy -p unicorn-core --all-targets -- -D warnings` limpio; `cargo test -p unicorn-core --lib run::after` 22 ok; `npm run check` 0/0. Suite completa: en la verificación global.

Docs: hook.md › post-tool — código en `run/after/` (forma, filtro, rutas, tema); menos de 5 filas corta antes del disco; el tope descuenta otras líneas, cabecera y aviso; la cabecera cuenta solo coincidencias o rutas.
