# 01 · `run.rs` dividido por responsabilidad

## Resultado

`memory/sessions/run.rs` deja de tener siete responsabilidades. Se reparte en módulos privados de `sessions/` (`pub(super)` donde haga falta). Las funciones se mueven tal cual; los cambios de forma son del paso 02.

| Módulo | Contenido | Hoy en `run.rs` |
|---|---|---|
| `run.rs` | API pública: `run`, `Summary`, `Deps`, `status`, `Status`, `last`, `forget_all`, `running`, `DB`, `EVENTS`, `Shown`; `rounds` (las tandas), `no_resources`, `missing`, `finish`, `integrate_events` | igual |
| `ready.rs` (nuevo) | Qué hay listo: `Ready`, `explore`, `fresh`, `pending_since`, `ready_blocks`, `session_id`, `blocks_in`; constantes `IDLE`, `MAX_PENDING_AGE`, `BLOCK_WORDS` | sección «exploración» |
| `plan.rs` (nuevo) | El orden de una tanda: `plan`, `take`, `RECENT` y sus tests | `plan`, `take` |
| `model.rs` (nuevo) | El modelo levantado: `Backend`, `start_llama`, `Model` (`start`, `extract`, `step_down`), `launch`, `CONTEXT` | `Backend`, `start_llama`, `Model`, `launch` |
| `round.rs` (nuevo) | Una tanda: `process`, `may_start`, `save_block` (y `commit_block`, del paso 02), `MAX_FAILED_IN_A_ROW`, `USED_WINDOW` | sección «proceso» |

- `pub` que usa la CLI (`start_llama`, `real_env`, `session_id`, `BLOCK_WORDS`) se reexporta desde `run.rs` si hace falta, para no cambiar los llamadores, o los llamadores pasan al módulo nuevo. Se elige lo que deje menos `pub use`.
- **Tests:** cada módulo se lleva los suyos (`plan.rs`: los de orden; `ready.rs`: sesión que se sigue escribiendo, historial reemplazado). Los de corrida completa quedan en `run.rs`. Los helpers de test (`history`, `long_history`, `config`, `deps`, `here`, `gone`, `counting_start`) pasan a un `sessions/test_support.rs` con `#[cfg(test)]`, para no duplicarlos entre módulos.

## Tareas

- [ ] Crear `ready.rs`, `plan.rs`, `model.rs` y `round.rs`, y mover el código sin cambiarlo.
- [ ] `test_support.rs` con los helpers compartidos; mover los tests a su módulo.
- [ ] Ajustar `use` y visibilidades al mínimo (`pub(super)`).
- [ ] `cargo test -p unicorn-core sessions` pasa con la misma cantidad de tests.

## Aceptación

- `run.rs` queda con unas 250 líneas de código, y cada módulo nuevo tiene una responsabilidad que se puede decir en una línea (su doc de módulo).
