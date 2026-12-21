# 03 Regla única de búsquedas en `stats.rs`

**Estado:** done (2026-12-03).

**Resultado:** cerrar una búsqueda y sumar proyectos usan la misma regla de mínimo/máximo.

## Contrato

- Hoy la regla "mínimo ignorando 0, máximo" está tres veces: `Project::tries_range`, `apply` (al cerrar la búsqueda anterior) y `Project::add` (al sumar proyectos); y la de "mínimo ignorando 0" una cuarta vez para `since` en `add`.
- Propuesta:
  - `fn min_set(a, b)`: el menor de los dos que no sea 0 (0 = "sin dato"). Usado por `tries_range`, `add` (intentos y `since`).
  - `Project::close_search(&mut self)`: `(tries_min, tries_max) = tries_range(); tries_cur = 0`. `apply` la llama antes de abrir una búsqueda nueva (con `tries_cur == 0` no cambia nada, igual que hoy); `add` cierra una copia de cada lado y combina los rangos con `min_set`/`max`.
- `stats.json` idéntico: mismos campos y valores para cualquier secuencia de `apply` (la foto del paso 00 lo comprueba).

## Tareas

- [x] `min_set` y `close_search`; `apply` y `add` las usan.
- [x] Revisar `apply` para que se lea en bloques: búsqueda (misma o nueva), tiempo, conteos, caché.

## Aceptación

- `cargo test -p unicorn-core stats::` en verde y foto de `stats.json` idéntica.
- Actualizar "Hecho" del paso 01 de `unicorn-stats` si cambian nombres.

## Hecho

- `min_set(a, b)` (menor sin contar 0) usado por `tries_range`, `add` (intentos y `since`).
- `Project::close_search()`: `(tries_min, tries_max) = tries_range(); tries_cur = 0`. `apply` la llama al abrir una búsqueda nueva; `add` cierra la propia y combina con el rango del otro.
- `Stats::project(root, now)`: crea el proyecto con `since = now`; lo usan `apply` y `record_index` (antes repetían el `entry(...).or_default()` y el `if since == 0`).
- `stats.json` idéntico (foto del paso 00).
