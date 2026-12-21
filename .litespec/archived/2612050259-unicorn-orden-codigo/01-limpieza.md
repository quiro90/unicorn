# 01 · Código muerto, visibilidad, literales y comentarios

**Resultado:** se van el código sin consumidores y los comentarios viejos; los `pub` se cierran a lo que se usa; los strings con saltos de línea literales pasan a `\n`. La salida no cambia.

## Línea base (antes de editar)

- [x] Script `bench/dev/orden.local.sh` (privado, no se versiona) con `UNICORN_HOME` temporal y el binario debug, que corre sobre un **corpus fijo** (`git archive 023ed0d` extraído en `bench/dev/orden.local.out/corpus/`; el repo vivo cambia con cada paso y no sirve de referencia), que guarda la salida de cada comando en `bench/dev/orden.local.out/{antes,despues}/`:
  - `unicorn rg build_context --words "context budget"`, `unicorn rg "fn fold" crates`, `unicorn grep -rn HEADER crates/unicorn-core/src`
  - `unicorn cat crates/unicorn-core/src/context.rs --words "assemble plan"`, `unicorn sed -n 1,40p crates/unicorn-core/src/run/mod.rs` (rutas relativas al corpus)
  - `unicorn find crates -name "*.rs"`, `unicorn ls crates/unicorn-core/src`
  - `unicorn Select-String -Path crates/unicorn-core/src/*.rs -Pattern Doc` (PowerShell)
  - `unicorn hook` con un evento Bash `rg` y un evento WebFetch de ejemplo por stdin
  - `unicorn admin eval` si corre en segundos sobre este repo; si no, se omite
  - Sin red: `web` queda cubierto por `tests/web_sources.rs` (servidores en 127.0.0.1).
- [x] Comparación: `antes/` y `despues/` iguales salvo líneas de tiempo/estadística (filtro en el script).

## Tareas

- [x] Borrar la búsqueda por nombres del viejo comando `files`: `files::{find, Names, NameHit, Pattern, best, kind_of, ymd}` y sus tests (`files.rs`), `render::{render_names, NAMES_SCHEMA, NamesResponse}` (`render.rs:313-404`). Queda solo `files::human_size` (lo usa `run/web/online.rs:772`): moverlo a `online.rs` y borrar `files.rs` si queda vacío.
- [x] `retrieve.rs:40` `HEADER_CONSTANTS` y sus ramas (638, 646): queda el camino `true`.
- [x] Sin llamadas: `run::execute` (`run/mod.rs:79`), `score::Fields::content_slices` (`score.rs:100-104`, y el doc de 100 vuelve a `has_content`), re-exports `split_command` y `reserved` (`run/mod.rs:38-39`), parámetro `_weight` de `online::execute` (`online.rs:27`, llamada en `run/mod.rs:161`).
- [x] `sources/registry.rs:124-145`: `settle` devuelve `(SourceStatus, Option<Retrieved>)`; se van `Settled` y `warnings`.
- [x] Funciones que devuelven `Result` y nunca fallan: `builtin::read_slices` (813), `find_spec` (512); simplificar llamadas (`real.rs:217,351`, `builtin.rs:1017`).
- [x] Solo para tests → `#[cfg(test)]` o los tests usan la versión `_in`: `chunk::chunk_file` (111), `chunk::symbol_chunks` (292), `Store::is_available` (`sources/store.rs:210`), `Client::user_agent` (`net.rs:290`).
- [x] Visibilidad: `sources/mod.rs:27-31` re-exports que nadie usa fuera de `sources` → `pub(crate)`/privados; `net.rs:26 REPOSITORY`, `distill::KNEE`, `doc::slug`, `run::COMMANDS` (`run/mod.rs:61`, salvo que lo use un test del CLI del paso 03), `web::execute` → `pub(crate)`; `memory::events` y `memory::{relative, events_path}` → privados o `pub(crate)` (sin tocar el resto de `memory/mod.rs`). Lo que rustc marque muerto después de cerrar, se borra.
- [x] `cli/Cargo.toml`: quitar `serde` (sin uso; confirmar con `cargo check`).
- [x] Saltos de línea literales dentro de strings → `\n`: `run/mod.rs:52-55, 382-385, 451-454`, `run/page.rs:255-263, 474-481, 538-541`, `online.rs:72-73, 82-83`, `cli/admin.rs:351-357`. Buscar otros con un grep de `"` seguido de fin de línea.
- [x] Comentarios viejos: `definition.rs:2` (`unicorn def`, `search`), `run/mod.rs:43-44` (bloque de `AGENTS.md`), `net.rs:3` («solo GET»: existe `post_json`), `cli/main.rs:47` (falta `memory`), doc de `files.rs` si sobrevive.
- [x] `memory/eval.rs:124`: `i + 2 >= 3` → `i >= 1` con el comentario.

## Aceptación

- Requerido: línea base igual; fmt, clippy y tests pasan; `rg "render_names|HEADER_CONSTANTS|content_slices|Settled"` sin resultados en `crates/`.
- Un checkout con CRLF ya no puede cambiar esos strings (no se prueba; se verifica que no queden literales con salto).

## Resultado

Estado: **done** (2026-12-05).

- Línea base: `bench/dev/orden.local.sh antes|despues` (bash; 21 salidas: 15 comandos, 5 eventos de hook y `session-start`). Dos corridas sin cambios dieron igual, así que es determinista. El motor semántico no participa: con `UNICORN_HOME` temporal y el binario en `target/` no hay modelos, así que `neural` queda fuera de esta comparación.
- Hecho además de lo previsto:
  - Se borró `files.rs` entero y su test de `human_size` pasó a `online.rs`.
  - `Client` ya no guarda el User-Agent: el test compara con `net::user_agent()`.
  - `sources/mod.rs` deja públicos solo los nombres que usan `tests/web_sources.rs` y el CLI; los demás pasan a `pub(crate)` o se borran (`OsKeyStore`, `Page`, `Cached`, `Health`, `DISABLED_FOR`, `MAX_TIMEOUTS`, `user_agent`).
  - `run::COMMANDS` sigue público para el test del paso 03.
- Saltos de línea literales: los cortos pasaron a `\n` (`run/mod.rs`, `page.rs`, `online.rs`, `distill/doc.rs`, `admin.rs`). Los textos de varias líneas que son así a propósito (SQL, `USAGE`, prompts, fixtures) quedan como están y se protegen con `*.rs text eol=lf` en `.gitattributes`.
- Checks: `cargo fmt --all`, `cargo clippy --workspace --all-targets -D warnings` sin avisos, `cargo test --workspace` (382 + 18 + 17 + 8 ok), línea base `IGUAL`.

Docs: cli: `run::execute` ya no existe (la entrada es `execute_in` / `execute_measured`); estado: `files.rs` borrado.
