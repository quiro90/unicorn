# 01 · Núcleo y CLI sin memoria de sesiones

Estado `done` · Requiere: ninguno · Covers: R1, R2, R3, R17 (parte de `recall`), R18 (parte de sesiones), R19

## Resultado

La CLI y el núcleo no tienen memoria de sesiones. La búsqueda, la reducción de salidas y la memoria de archivos funcionan igual.

## Contexto

- `last_user_text` está en `crates/unicorn-core/src/memory/sessions/readers/claude.rs:26` (con su test `last_user_text_reads_only_the_tail`) y lo usa `run/after/mod.rs::reduce`. Se mueve a un módulo nuevo fuera de `memory/sessions` (por ejemplo `crates/unicorn-core/src/transcript.rs` o junto a `run/after`), con su test.
- La memoria de archivos (`memory/explore.rs`, `history.rs`) tiene sus propios lectores: no depende de `sessions/readers`. Comprobarlo al compilar.
- `memory/batch.rs` es común: queda; solo salen las menciones y el test de `sessions-events.jsonl`.
- `config/layer.rs:12` importa `memory::sessions::cloud`; `config/mod.rs` define `Recall` y las secciones de sesiones.

## Tareas

- [x] Mover `last_user_text` y su test fuera de `memory/sessions`; actualizar `run/after/mod.rs`.
- [x] Borrar `crates/unicorn-core/src/memory/sessions/` y `pub mod sessions` de `memory/mod.rs`, con su comentario de módulo.
- [x] Config: sacar `[sessions]`, `[sessions_cloud]` y `[recall]` de `config/mod.rs`, `layer.rs`, `catalog.rs` (`recall.*`, `sessions_cloud.*`) y `config/tests.rs`. Ajustar el comentario de ejemplo de `config/mod.rs`.
- [x] CLI: borrar `recall.rs` y `sessions_eval.rs`; sacar `Recall` de `main.rs`; sacar los `Sessions*` de `memory.rs` (y `open_sessions_read`, `read_sessions` y lo que quede sin uso) y `SessionsEval` de `admin.rs` con su comentario.
- [x] Hook: sacar la línea de inicio de sesiones (`hook/mod.rs:287`, `start_line`) y sus tests.
- [x] `stats_view/` y `stats/`: sacar lo de sesiones, si lo hay.
- [x] `devlog` y comentarios que nombran la memoria de sesiones: limpiar.
- [x] Borrar `tests/contracts/sessions.json` y las pruebas de la CLI de `recall` y `sessions-*` (`crates/unicorn-cli/tests/cli.rs`).
- [x] `memory.recent_secs` en `labels.ts`: quitar «unicorn recall no le repite puntos» (el texto se termina de ordenar en el paso 04).
- [x] SKILL.md y `installer/backend/payload/SKILL.md`: sacar la línea de `recall`. Ayuda de `main.rs`: sacar `recall`.
- [x] Docs: `memoria.md` queda solo con la memoria de archivos (sale «# Memoria de sesiones» entera); sacar sesiones y `recall` de `cli.md`, `hook.md`, `estado.md`, `benchmarks.md`, `semantica.md`, `architecture.md` e `index.md`.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

## Aceptación

- `unicorn recall x` falla como comando desconocido; `unicorn memory --help` no lista `sessions-*`; `unicorn admin --help` no lista `sessions-eval`.
- Un `unicorn.toml` con `[recall]` o `[sessions]` se rechaza como clave desconocida (es lo esperado: el Manager lo restablece, R16).
- El test movido de `last_user_text` pasa, y los tests de `run/after` siguen pasando.
- `rg -i "sessions::|recall" crates` solo encuentra usos ajenos a la memoria de sesiones (por ejemplo `strikes`).
- Verificación de Rust sin errores.

## Para continuar

Hecho el 20/12/2026.

- `last_user_text` y su test viven en `run/after/prompt.rs`; `memory/sessions/`, `recall.rs` y `sessions_eval.rs` ya no existen, y `tests/contracts/` se borró.
- `unicorn recall x` responde «`recall` is not supported»; `unicorn memory --help` lista explore, status, list, forget y exclude; `unicorn admin --help` no lista `sessions-eval`.
- `settings --check` con `[recall]` devuelve `false` (incompatible): el Manager lo restablece.
- `memory/db.rs` es un `Store` único sin genéricos (lo usaba también sesiones); su test de versión crea la carpeta temporal.
- Rust: `cargo fmt --check`, `clippy -D warnings` (con y sin `dev-log`) y `cargo test --workspace` (398 tests del núcleo; 405 con `dev-log`) pasan.

Docs: `memoria.md`, `cli.md`, `hook.md`, `estado.md`, `benchmarks.md`, `semantica.md`, `architecture.md`, `index.md`.
