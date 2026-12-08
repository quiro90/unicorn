# 02 · Una tanda limpia: resultado propio, guardado aparte, tipos en vez de textos

## Resultado

### `Tally`: cada tanda devuelve lo que hizo

```rust
/// Lo que hizo una tanda.
#[derive(Default)]
struct Tally { blocks: usize, notes: usize, failed: usize, busy: Duration }
```

- `process` devuelve `Result<Tally>` y ya no recibe `&mut Summary`.
- `rounds` suma con `Summary::add(&Tally)`. `pending` sale de `blocks_in(&ready) - tally.blocks - tally.failed`, con el `Tally` de la última tanda y sin restar contadores de `Summary`.

### `process` corto

`process` solo recorre el plan, decide y cuenta. Se separan:

- **`commit_block(store, r, i, extracted, now)`** (`round.rs`): arma la `SourceRow` (offset, y tamaño y fecha solo si es el último de un historial completo) y escribe la transacción, con `save_block` y el borrado de `pending:` en el mismo lugar. Hoy esas ~20 líneas están dentro del bucle.
- **`Stalls`**: un tipo chico con `cursor`, `stalled` y `failed_in_a_row`, y métodos `next(index)`, `fail(index) -> bool` (devuelve `true` si hay que cortar la tanda) y `ok()`. Hoy son tres variables sueltas con la regla repartida en el bucle.
- **`timed(clock, f) -> (T, Duration)`** (`model.rs` o `round.rs`, una sola vez): lo usan `launch` y el bloque. Hoy el patrón «leer reloj, hacer, restar» está escrito dos veces.

Con eso `process` queda en ~30 líneas, sin `continue`/`break` anidados más allá del corte de tanda.

### `may_start` sin ramas ni lecturas de más

Una sola llamada a `pace::may_start`. Las señales se leen dentro del cierre perezoso, que las guarda para el registro, y el `check` se registra solo si se leyeron:

```rust
let mut read = None;
let start = pace::may_start(round, elapsed, &model.cfg, || *read.insert((deps.signals)()));
if let Some(signals) = read { trace(dir, Event::Check { signals, start }); }
```

`pace::may_start` ya evalúa `while_away` y el presupuesto antes que las señales, así que en la tanda extra no hay lectura si la opción está apagada o se pasó el presupuesto.

### `Stop` y `RunStatus`

- `enum Stop { Done, Paced, Failed }`: lo devuelve `rounds` y lo registra `trace`. Se serializa en minúsculas bajo `dev-pace`; el registro queda igual.
- `enum RunStatus { Off, Disabled, Idle, Skipped, Done }`, con `#[serde(rename_all = "lowercase")]`, reemplaza a `Summary::status: String`. El JSON de `last_run` no cambia. `Summary::default` necesita un valor: `#[default] Done`, o `Option`, lo que lea mejor.

## Tareas

- [ ] `Tally` y `Summary::add`; `process -> Result<Tally>`; `pending` desde el `Tally`.
- [ ] `commit_block`, `Stalls` y `timed`; `process` y `launch` los usan.
- [ ] `may_start` con lectura perezosa y `check` solo si se leyó.
- [ ] `Stop` y `RunStatus`, con un test de que `RunStatus::Skipped` se serializa `"skipped"` y uno de `last` que lee un `last_run` guardado.
- [ ] Los tests de corrida existentes pasan sin cambios en lo que verifican.

## Aceptación

- `process` ≤ ~30 líneas y `rounds` ≤ ~30; ninguna función de `round.rs` o `model.rs` pasa de ~40.
- No queda ningún `summary.status = "...".into()` ni ningún `&'static str` de motivo.
