# 02 · `unicorn settings`: catálogo y validación

Estado: done. Requiere: 01 (structs y rangos en `config.rs`).

## Resultado

El Manager obtiene de Rust qué se puede ajustar, con qué rango y qué valor tiene, y puede validar un archivo antes de guardarlo. Así no duplica rangos ni valores por defecto en Go.

## Contrato (nuevo, oculto como `memory`)

- `unicorn settings` → JSON a stdout, una entrada por clave del paso 01:
  `{"key":"output.max_candidates","tab":"search","group":"output","kind":"int","default":10,"value":10,"min":1,"max":30,"unit":"results","project":false}`
  - `kind`: `int` | `float` | `globs`. `unit`: `tokens` | `results` | `files` | `lines` | `secs` | `minutes` | `bytes` | `weight`.
  - `tab`: `search` | `web`; `group`: `output`, `noise`, `exclude`, `extras`, `recall`, `run`, `strikes`, `semantic`, `web`, `answers`, `sources`.
  - `value`: lo del archivo del usuario o el valor por defecto; `project`: `true` si el `unicorn.toml` del proyecto más cercano al directorio actual pisa la clave (el Manager corre fuera de proyectos: casi siempre `false`, pero queda el dato).
- `unicorn settings --check` lee un `unicorn.toml` de usuario por stdin y sale 0, o 1 con el mensaje de `Config::parse` en stderr (en español, como hoy).
- Mensajes para la IA: no aplica (solo lo lee el Manager).

## Tareas

- [x] Catálogo en `unicorn-core` (`config.rs` o módulo nuevo `config/catalog.rs` si crece), derivado de los mismos rangos y `Default` del paso 01; un test verifica que cada clave del catálogo se acepta en su mínimo y máximo y se rechaza fuera.
- [x] Subcomando oculto en `crates/unicorn-cli` (junto a `memory`), con `UNICORN_HOME`.
- [x] Test de CLI: JSON con todas las claves; `--check` acepta `[output]\nmax_candidates = 5` y rechaza `= 0`.
- [x] Docs: `cli.md` (flujo de `main.rs`: `settings` oculto, para el Manager).

## Aceptación

`cargo test --workspace`; `unicorn settings | jq length` = cantidad de claves del paso 01.

## Resultado de la aplicación

- `config::Setting` y `config::catalog` (núcleo); `crates/unicorn-cli/src/settings.rs` (nuevo) y `Command::Settings` oculto en `main.rs`.
- Cambios al contrato: sin el campo `project` (el Manager corre fuera de proyectos; nada lo usaría). `--check ARCHIVO` lee un archivo (no stdin: el Manager ya lo escribe al lado antes de ponerlo en su lugar) y sale con 2 y `error: …` en stderr, como cualquier error de la CLI (no 1). `kind` `globs` usa `max` como tope de patrones (50).
- Checks: `config::tests::the_catalog_lists_every_setting_with_default_and_value`, `settings::tests::check_accepts_values_in_range_and_rejects_the_rest`; a mano: `UNICORN_HOME=<vacía> unicorn settings` → 32 entradas; `max_candidates = 0` con `unicorn settings --check ARCHIVO` → `error: output.max_candidates debe estar entre 1 y 30`, salida 2.

Docs: cli — `settings` oculto: catálogo JSON (`config::catalog`) y `--check ARCHIVO`.
