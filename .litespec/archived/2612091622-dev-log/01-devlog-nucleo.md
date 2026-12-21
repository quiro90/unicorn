# 01 · Núcleo de `devlog`

Estado: **done**. Requiere: —

## Resultado

`unicorn-core` tiene el módulo `devlog` y la feature `dev-log`. Con la feature, `dev_log!` escribe líneas en `logs/dev.jsonl` con rotación y un panic hook; sin ella, no queda nada en el binario. Lo consumen los pasos 02 a 05.

## Contrato para los pasos siguientes

- `devlog::init(|| etiqueta)` (la etiqueta se arma solo con la feature): fija la etiqueta del proceso y el instante de inicio, e instala el panic hook. Se llama una vez al empezar `main`. Sin feature, no hace nada.
- `dev_log!(area, evento { campo: valor, otro })` (`otro` = la variable del mismo nombre): los valores, cualquier `serde::Serialize`, por referencia. Es el único punto de escritura. Escribe solo si el proceso llamó `init`: las pruebas, que no lo llaman, nunca tocan la carpeta real.
- `devlog::Stopwatch::start()` / `.ms()`: cronómetro solo para el registro (sin la feature no ocupa lugar y da 0).
- `devlog::FEATURES: &[&str]`: las features de diagnóstico compiladas (`dev-log`, `dev-pace`); vacío en release. Lo usa `--version` (paso 02).

## Decisiones locales

- Archivos nuevos: `crates/unicorn-core/src/devlog/{mod.rs,sink.rs,panic.rs}`; `pub mod devlog;` en `lib.rs`.
- `sink` recibe la carpeta (`&Path`) y el tope en bytes, para probar la rotación con un tope chico. En producción usa `index::user_dir()/logs` y 5 MB.
- Rotación: el primer `N` libre de `dev.oldN.jsonl`. El destino se reserva sin pisar: en Unix `rename` pisa en silencio, así que no alcanza con comprobar si existe; usar una operación que falle si el destino existe (por ejemplo `hard_link` + `remove_file`) y probar con el siguiente `N`.
- Escritura en modo append, una línea por `write`, para que procesos en paralelo no mezclen líneas.
- El panic hook usa `std::panic::take_hook` y vuelve a llamar al anterior.
- `serde`/`serde_json` ya son dependencias de `unicorn-core`: no se agregan dependencias.

## Tareas

- [x] Feature `dev-log = []` en `crates/unicorn-core/Cargo.toml` y `dev-log = ["unicorn-core/dev-log"]` en `crates/unicorn-cli/Cargo.toml`, con comentarios como los de `dev-pace`.
- [x] `devlog/mod.rs`: contexto del proceso (`OnceLock`), `init`, `FEATURES` y las dos definiciones de `dev_log!` (`#[macro_export]`, con `#[cfg]` en la definición).
- [x] `devlog/sink.rs`: armado de la línea con los campos comunes (`at_ms`, `pid`, `ms`, `proc`, `area`, `event`), escritura y rotación.
- [x] `devlog/panic.rs`: evento `panic` con `message` y `location`.
- [x] Tests (con `#[cfg(feature = "dev-log")]` y carpeta temporal): formato de línea; rotación a `old1`; con `old1` existente usa `old2` y no lo pisa; nada se borra; el panic queda registrado (`catch_unwind`).
- [x] Docs: `.litespec/docs/estado.md` (fila `logs/dev.jsonl` y `dev.oldN.jsonl`: solo con `dev-log`, el borrado es de la persona). La entrada `dev-log` de `benchmarks.md` › Features pasa al paso 05.

## Aceptación

- Requeridos: `cargo test -p unicorn-core --features dev-log devlog`; `cargo clippy --workspace --all-targets -- -D warnings`, sin y con `--features dev-log`.
- Revisión: no queda en ningún otro módulo código que abra o rote archivos de log.

## Resultados

- `devlog/mod.rs` (macro con dos definiciones y `__dev_log_value` para la forma corta, `init`, `FEATURES`, `Stopwatch`, `Fields`, `emit`, `line`), `sink.rs` (append y rotación con `hard_link`, que falla si el destino existe), `panic.rs` (`describe` + hook encadenado). Área de proceso: `process` (en vez de `cli`; el panic también ocurre en el daemon).
- La línea se arma a mano: `serde_json::Map` ordena por nombre y activar `preserve_order` cambiaría el orden en todo el workspace.
- Panic: se prueba `describe` con `catch_unwind` y `Location::caller()`. Instalar el hook global en una prueba afectaría a las demás.
- `cargo test -p unicorn-core --features dev-log --lib devlog`: 5 ok. `cargo clippy -p unicorn-core --all-targets -- -D warnings`, sin y con `dev-log`: ok. `cargo fmt`: ok.
- Docs: `estado.md` (fila `logs/` y raíz de usuario). La entrada de `benchmarks.md` va con los pasos 03 y 05 (se reescribe la sección de features una sola vez).

Docs: estado.md — `logs/dev.jsonl` y `dev.old<N>.jsonl` solo con `dev-log`, rotación a 5 MB al primer N libre, sin borrado; escribe solo un proceso que llamó `devlog::init`.
