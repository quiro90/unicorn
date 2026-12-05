# 03 · CLI: lógica al núcleo y funciones cortas

**Resultado:** `unicorn-cli` solo parsea, llama al núcleo y escribe; la lógica de archivos y de configuración de la memoria vive en `unicorn-core`. Mismos comandos, códigos de salida y salida.

Restricción: `admin.rs` y `main.rs` tienen cambios sin commitear del spec de sesiones (`sessions-eval`). Se editan solo las funciones listadas y se conserva todo lo de `sessions-eval`.

## Tareas

- [x] `index::os_home()` nuevo (lo usa `index::user_dir`, `index/mod.rs:112-119`) reemplaza los tres `home()` del CLI: `admin.rs:333`, `memory.rs:158-164`, `sessions_eval.rs:174-179` (en este último solo la llamada). Las copias difieren: la de `memory.rs` filtra el valor vacío; se adopta ese filtro para todas y se anota en Resultado.
- [x] `memory::forget_all(dir)` en el núcleo (desde `cli/memory.rs:129-139`), usando `memory::EVENTS` y el `remove_db` del paso 02 (hoy el prefijo `"events"` está escrito a mano en `cli/memory.rs:134`).
- [~] `relations_mb` se resuelve una vez en el núcleo: lo usan `cli/memory.rs:149-155` y `neural.rs:296-298`. Hoy parten de carpetas distintas (`index::user_dir` y `installation_home`): conservar la de `neural.rs` (la del daemon) y anotar la diferencia en Resultado si la del CLI cambia de hecho.
- [x] `admin::eval` (260-329): `ModeArg::options()`/`ModeArg::mode()` en vez de mapear dos veces; extraer armado de la consulta y la medición.
- [x] `admin::similar_cmd` (197-254): separar el modo página del modo rutas; `const` para `"https://example.com/"` (202 y default de `PageArgs`, 75).
- [x] `admin::memory_eval` (332-366): el render va a `memory::eval::render(&[Report], days)` en el núcleo, como `eval::render_report_compact`.
- [x] `hook.rs:66-73` y `:105`: el JSON del evento se parsea una vez en `main` y se pasa `&Value`.
- [x] Test: `USAGE` (`main.rs:14-20`) nombra cada comando de `run::COMMANDS` (por eso `COMMANDS` sigue visible para el CLI).
- [x] `tests/cli.rs`: `unicorn()` (13-29) reutiliza `Home::run` (69-82) si queda más corto.

## Aceptación

- Requerido: línea base igual (incluye el hook); fmt, clippy, tests (`crates/unicorn-cli/tests/cli.rs`); `unicorn memory` sigue respondiendo igual al Manager (mismo JSON).
- `rg "fn home" crates/unicorn-cli` sin resultados.

## Resultado

Estado: **done** (2026-12-05).

- `index::os_home()` reemplaza las tres copias de la carpeta personal: `memory.rs`, `sessions_eval.rs` y la de `admin::memory_eval`, que no estaba listada. Todas filtran el valor vacío; antes `sessions_eval` y `memory_eval` no lo hacían.
- `memory::forget_all` se hizo en el paso 02.
- `admin eval` quedó en `ModeArg::{options, query_mode}`, `eval_query` y `measure`.
- `admin similar` quedó en `page_similarities` y `path_similarities`, con `SAVED_PAGE_URL`.
- `admin memory-eval` usa `memory::eval::render` y `walk::unix_now`.
- El hook parsea el evento una vez (`respond_to`); `respond(&str)` queda solo para los tests.
- Test `usage_names_every_command`. `tests/cli.rs`: `unicorn()` reutiliza `Home::run` con la carpeta compartida.
- `[~]` No se hizo:
  - `relations_mb`: las dos lecturas difieren a propósito cuando `unicorn.toml` no se puede leer. El Manager muestra el tope por defecto (300) y el daemon no integra (0). Unirlas cambiaría ese caso.
- Checks: fmt, clippy `-D warnings`, `cargo test -p unicorn-cli` (19 + 8) ok. Línea base `IGUAL`, incluidos los 5 eventos del hook y `session-start`.

Docs: cli: la carpeta personal del sistema es `index::os_home`; el render de `admin memory-eval` está en `memory::eval::render`.
