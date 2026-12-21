# 05 · Feature `dev-pace`: medir en minutos

## Resultado

Un *feature* de Cargo, como `test-loopback`, que **solo existe para medir en desarrollo**. Sin él, el código de medición no se compila.

Con `--features dev-pace`:

- `AWAY_AFTER` baja de 10 min a **1 min**, para que una prueba de 10–15 min alcance a entrar en tandas extra.
- Cada corrida agrega líneas a `~/.unicorn/memory/sessions-pace.jsonl`, una por evento, con hora Unix en ms y ms desde el inicio:
  - `start`: bloques listos y `while_away`;
  - `loaded`: ms de arranque y args;
  - `check`: `idle`, `power` y la decisión, antes de cada bloque extra;
  - `block`: ms, ok, notas y la tanda (`base` o `extra`);
  - `round`: fin de tanda y su `End`;
  - `stop`: motivo final.

El resumen (`extra_rounds`, `load_ms` y `blocks_ms`, paso 03) **no** depende del feature: es barato y útil siempre.

## Código

- `crates/unicorn-core/Cargo.toml` `[features]`: `dev-pace = []`, con comentario: «Solo para medir en desarrollo: umbral de ausencia de 1 min y registro `sessions-pace.jsonl`. Nunca se activa en una compilación normal.»
- `crates/unicorn-cli/Cargo.toml` `[features]`: `dev-pace = ["unicorn-core/dev-pace"]`.
- `crates/unicorn-core/src/memory/sessions/pace.rs`:
  - `AWAY_AFTER` con `#[cfg(feature = "dev-pace")]` y `#[cfg(not(...))]`, las dos definiciones juntas;
  - `pub fn trace(dir, event: Event)`: con el feature escribe una línea JSON, sin él es un cuerpo vacío `#[inline]`. Un solo punto de `cfg`: los llamadores no llevan `cfg`.
  - `Event`: enum con los eventos de arriba, solo `Serialize` bajo el feature.
- Sin cambios en `unicorn_build.ps1` y `.sh`: se compila con cargo (ver Docs).

## Tareas

- [ ] Feature en los dos `Cargo.toml`, `AWAY_AFTER` y `trace` en `pace.rs`, y llamadas a `trace` en `run.rs` (`start`, `loaded`, `check`, `block`, `round`, `stop`).
- [ ] Test con el feature (`#[cfg(feature = "dev-pace")]`): una corrida con `Deps` falsos deja el registro con `start`, `loaded`, `block` y `stop` en orden.
- [ ] Verificar que sin el feature no se compila: `cargo build -p unicorn-cli --release` y buscar `sessions-pace` en el binario (no aparece).
- [ ] `cargo clippy -p unicorn-core --features dev-pace --all-targets -- -D warnings` limpio.

## Aceptación

- Con el feature, `unicorn memory sessions` deja `sessions-pace.jsonl`; sin él, no lo crea y el binario no lo menciona.

Docs (paso 07): `benchmarks.md` sección «Memoria de sesiones: ritmo (`dev-pace`)», con:

```
cargo build --release -p unicorn-cli --features dev-pace
```

y la prueba del paso 06. `estado.md`: `sessions-pace.jsonl` solo existe en compilaciones con `dev-pace`.
