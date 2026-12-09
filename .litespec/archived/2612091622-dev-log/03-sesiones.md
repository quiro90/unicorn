# 03 · Memoria de sesiones: el registro pasa a `dev-log`, `dev-pace` solo cambia el ritmo

Estado: **done**. Requiere: 01 (`dev_log!`).

## Resultado

Los eventos del ritmo de sesiones (`start`, `loaded`, `check`, `block`, `round`, `stop`) quedan en `dev.jsonl` (área `sessions`) cuando se compila con `dev-log`. `dev-pace` solo deja `AWAY_AFTER` en 1 min. Para medir el ritmo como hoy se compila con las dos.

## Estado actual (citado)

- `memory/sessions/trace.rs`: `Event`, `Stop`, `PACE_LOG` (`sessions-pace.jsonl`) y `trace()` con su propia escritura de archivo (lo que `devlog` reemplaza).
- Llamadas a `trace::trace`: `sessions/model.rs:137`, `sessions/round.rs:94` y `:112`, `sessions/run/mod.rs:170`, `:179` y `:198`.
- `cfg_attr(feature = "dev-pace", derive(Serialize))` en `pace.rs` (`Signals`, `Round`) y `system/mod.rs` (`Power`).
- Test `with_dev_pace_the_run_leaves_its_timeline` (`sessions/run/tests.rs:292`).

## Decisiones locales

- Se va la escritura propia de `trace.rs` y `PACE_LOG`. Si `Event` solo existe para el registro, las llamadas pasan a `dev_log!` y `trace.rs` se borra. Si `Stop` se usa fuera del registro, queda donde se usa. Ningún tipo queda solo para traducirlo a otro.
- Los `derive(Serialize)` condicionales pasan a `feature = "dev-log"`.
- `pace.rs` `AWAY_AFTER` sigue con `dev-pace`. Se actualiza su comentario y el de la feature en los dos `Cargo.toml`.

## Tareas

- [x] Llamadas a `dev_log!(sessions, …)` con los mismos campos de hoy; se borra el código muerto de `trace.rs`.
- [x] `cfg_attr` a `dev-log`; comentarios de `dev-pace` en `Cargo.toml` y `pace.rs`.
- [x] Test con `#[cfg(feature = "dev-log")]` que lee `logs/dev.jsonl` (área `sessions`) con el mismo orden de eventos de hoy.
- [x] Docs: `benchmarks.md` › `dev-pace` (solo ritmo; medir con `--features dev-pace,dev-log` y leer `logs/dev.jsonl`); `estado.md` sin `sessions-pace.jsonl`; `memoria.md` si menciona el registro.

## Aceptación

- Requeridos: `cargo test -p unicorn-core` con `dev-log`, con `dev-pace`, con las dos y sin ninguna; clippy en esas variantes.
- Revisión: `grep sessions-pace` y `grep PACE_LOG` sin resultados en `crates/` y `.litespec/docs/`.

## Resultados

- Las 6 llamadas pasan a `crate::dev_log!(sessions, …)` con los mismos campos. Se borró `trace.rs` (el `Event` solo existía para el registro). `Stop` pasó a `run/mod.rs` (es el valor de retorno de `rounds`), con `Serialize` solo con `dev-log`. `Signals`, `Round` y `Power`: `cfg_attr` a `dev-log`. `dev-pace` queda solo en `pace.rs` `AWAY_AFTER`.
- Para probar sin `init` ni disco: `devlog::capture::events(f)` (solo `cfg(all(test, feature = "dev-log"))`, por hilo); `emit` le entrega la línea si está activo. Test `with_dev_log_the_run_leaves_its_timeline` (reemplaza al de `dev-pace`): orden `start < loaded < block < round`, `check` con `signals`, y `stop` al final.
- `cargo test -p unicorn-core --lib sessions`: sin features 88, `dev-log` 89, `dev-pace` 88 y las dos 90, todo ok. Clippy del workspace sin features, con `dev-pace` y con `dev-log,dev-pace`: ok. `grep sessions-pace|PACE_LOG|trace::trace` en `crates/` y docs: sin resultados.
- Docs: `benchmarks.md` › Features reescrita (`test-loopback`, `dev-log` con áreas, rotación y advertencia; `dev-pace` solo el ritmo, compilado con los scripts) y `memoria.md` (se va `trace.rs`; línea de `dev-log`).

Docs: benchmarks.md — `dev-pace` solo cambia `AWAY_AFTER`; el paso a paso de una corrida está en `logs/dev.jsonl` (área `sessions`) con `dev-log`; las pruebas del núcleo capturan eventos con `devlog::capture::events`.
