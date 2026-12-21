# 01 `stats_view` en módulos

**Estado:** done (2026-12-03).

**Resultado:** cada archivo tiene una responsabilidad y se entiende sin leer los otros.

## Contrato

`crates/unicorn-cli/src/stats_view.rs` pasa a `crates/unicorn-cli/src/stats_view/` (propuesta; el reparto fino lo decide quien implemente, sin pasar de ~300 líneas por archivo):

| Archivo | Contenido |
|---|---|
| `mod.rs` | Doc del módulo, `StatsArgs`, `run` (reset, carga, elegir proyecto o `--all`, sin datos) y `show` (impresión y animación). |
| `pet.rs` | `SPRITE`, `SPRITE_WIDTH`, `BREATH_ROWS`, paleta (`color`), `Frame`, `frame_rows`, `sprite_lines` y la secuencia de la animación como constante (`FRAMES: [(Frame, ms)]`, hoy dentro de `show`). |
| `term.rs` | `Term` (`plain`, `detect`), `size` por sistema (`cfg(windows)`, `cfg(unix)`, otro) y `env_has`. Todo el código `unsafe` y específico de sistema queda acá. |
| `text.rs` | `Lang` (`t`, `dec`, `compact`, `ms`), `date`, `width`, `wrap`, `DONATIONS`, `PHRASES_ES`/`PHRASES_EN` y `phrase`. |
| `sections.rs` | `sections()` (paso 02) y `short_name`. |
| `layout.rs` | `Style`, `Line`, `line`, `ACCENT`, `paint`, `layout`. |

- Visibilidad mínima: `pub(super)` entre módulos; desde afuera solo `StatsArgs` y `run`.
- Los tests van con el módulo que prueban (`#[cfg(test)] mod tests` en cada archivo); los auxiliares de test compartidos (`sample_project`, `term(width)`, `strip`) en un `tests_util` con `#[cfg(test)]` o en `mod.rs`.
- Solo mover y reexportar: ninguna línea de lógica cambia en este paso (la limpieza va en 02 y 05).

## Tareas

- [x] Crear la carpeta y mover cada bloque.
- [x] `show` usa `pet::FRAMES` en vez del arreglo local.
- [x] Repartir los tests existentes por módulo.

## Aceptación

- Foto del paso 00 idéntica; `cargo test -p unicorn-cli` en verde; `clippy` sin avisos (también `--no-default-features`, que en Unix/Windows no cambia `term.rs`).

## Hecho

- `stats_view/`: `mod.rs` (doc con el mapa de módulos, `StatsArgs`, `short_name`, `run`, `show`), `sections.rs`, `layout.rs` (`Style`, `Line`, `Window`, `paint`, `layout`, `GAP`, `RIGHT_WIDTH`), `pet.rs` (`SPRITE`, `color`, `Frame`, `ANIMATION`, `frame_rows`, `sprite_lines`), `term.rs` (`Term::{plain, detect}`, `enable_vt` y `size` por sistema, `env_has`, `env_num`), `text.rs` (`Lang` con `t`/`dec`/`compact`/`ms`/`phrase`, `date`, `width`, `wrap`, `DONATIONS`, `PHRASES_*`). Visibilidad `pub(super)`; desde afuera solo `StatsArgs` y `run`.
- `show` recorre `pet::ANIMATION` (pausa antes de cada cuadro) en vez del arreglo local con la espera aparte.
- De paso (sin cambiar la salida): `term::detect` sin `#[allow(unused_mut)]` (`!no_color && enable_vt()`, con `enable_vt` por `cfg`); `frame_rows` usa `rotate_right` y `flatten`; `layout` calcula el ancho izquierdo con un slice del rango compartido; `Lang::t` devuelve `&'static str` (todos los textos son literales).
- Se hizo junto con el paso 02 (la foto se comparó al terminar los dos).
