# 05 · `pace.rs` decide, `trace.rs` mide

## Resultado

- `sessions/pace.rs` queda solo con la decisión: `AWAY_AFTER`, `AWAY_BUDGET`, `Signals`, `Round`, `away` y `may_start`, con sus tests. La doc del módulo explica la tanda base y las extra, y la regla de decidir entre bloques.
- `sessions/trace.rs` (nuevo) tiene la medición de desarrollo: `Event`, `trace`, `PACE_LOG` y `Stop` (del paso 02). Es el único archivo con el `cfg(feature = "dev-pace")` de escritura. `AWAY_AFTER` sigue en `pace.rs` con sus dos definiciones, porque es una regla y no medición.
- Los llamadores usan `trace::trace(dir, Event::...)`. Se considera un nombre más corto si queda más claro (`trace::log`).

## Tareas

- [ ] Mover `Event`, `trace` y `PACE_LOG` a `trace.rs`; `Signals` y `Round` siguen en `pace.rs` y `trace.rs` los usa.
- [ ] El test de `dev-pace` (registro en orden) pasa con `--features unicorn-core/dev-pace`.
- [ ] Sin el feature, `trace.rs` solo tiene el tipo `Event` y la función vacía.

## Aceptación

- `pace.rs` sin ningún `cfg` salvo el de `AWAY_AFTER`.
