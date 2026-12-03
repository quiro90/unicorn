# 01 `unicorn stats` e idioma

**Estado:** done (2026-12-03).

**Resultado:** `unicorn stats` muestra el total sin pasar por `admin`, y la ventana sale en el idioma de la persona aunque falte `[ui] language`.

## Contrato

- **`unicorn stats [ruta] [--all]`** (`main.rs`):
  - `stats` se suma a `is_own` y es un subcomando de clap.
  - Sin argumentos: igual que `unicorn admin stats --all`.
  - Con ruta: igual que `unicorn admin stats <ruta>`.
  - `--all`: igual que sin argumentos (con o sin ruta).
  - Sin `--reset`: el borrado queda solo en `unicorn admin stats --reset`.
  - Reutiliza `stats_view::run`; no se duplica la vista.
- **`admin stats`:** sin cambios.
- **Ayuda:** la línea de `admin` en `unicorn --help` nombra todo lo que hace ("índice, estado, evaluación y estadísticas") y `stats` tiene la suya.
- **Idioma** (`config.rs`):
  - Sin `[ui] language` en ningún archivo, se usa el idioma del sistema: `es`, `es-AR`, `es_ES.UTF-8`… → `es`; cualquier otro o ninguno → `en`.
  - Se reutiliza `system_language()`, que ya usa `web.language`.
  - Un valor que no sea `es` ni `en` sigue siendo error.

## Tareas

- [x] `Command::Stats` en `main.rs` y `stats` en `is_own`.
- [x] Respaldo del idioma del sistema en `[ui] language`.
- [x] Tests: `unicorn stats` sin argumentos es igual a `admin stats --all`; `unicorn stats --reset` da error de uso; idioma con y sin clave (con el idioma del sistema inyectado, sin depender de la máquina).

## Aceptación

- `cargo test --workspace` en verde.
- `unicorn stats` en una carpeta cualquiera muestra el total de todos los proyectos.

## Hecho

- `stats_view::ViewArgs` (`[ruta]`, `--all`) y `stats_view::view`: arma un `StatsArgs` con `all = --all || sin ruta` y `reset = false`, y llama a `run`. No se duplica la vista.
- `main.rs`: `Command::Stats` y `"stats"` en `is_own`. En `--help`: `stats` "Estadísticas de uso: todos los proyectos, o el de la ruta dada"; `admin` "Mantenimiento: índice, estado, evaluación y estadísticas (con borrado)".
- `config.rs`: sin `[ui] language`, `ui_language(locale)` da `es` si el idioma del sistema empieza con `es` (sin distinguir mayúsculas) y `en` en cualquier otro caso. `sys-locale` deja de ser opcional (antes era solo del feature `web`), así el respaldo también funciona con `--no-default-features`. No es una dependencia nueva.
- Tests:
  - `config::tests::ui_language_is_es_or_en_and_follows_the_system_without_the_key`;
  - `tests/cli.rs`: `stats_is_the_read_only_shortcut` (sin ruta, `--all` y `. --all` → todos; `.` → el proyecto; `--reset` → código 2 y no borra) y `help` nombra `stats`.
- fmt, clippy y tests (con y sin `--no-default-features`) en verde.
