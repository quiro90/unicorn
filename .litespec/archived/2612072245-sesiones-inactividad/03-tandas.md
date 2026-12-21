# 03 · Corrida en tandas con el modelo cargado

## Resultado

Una corrida de `unicorn memory sessions`:

1. Explora, revisa recursos y levanta `llama-server` **una vez**, como hoy.
2. **Tanda base:** `plan` + proceso hasta `max_blocks` o `max_minutes`, como hoy.
3. **Tandas extra:** mientras `while_away` esté activo, la persona esté ausente, no haya fallado ningún bloque y no se cumpla `AWAY_BUDGET` (2 h desde el inicio de la corrida): vuelve a explorar, arma otro `plan` y sigue con el **mismo backend**. Si no queda nada listo, termina.
4. **Dos estados:** antes de cada bloque de una tanda extra se pregunta si la persona sigue ausente (estado «quieto»). Durante un bloque (estado «ejecutando») no se pregunta ni se corta nada. Al volver la persona, el bloque en curso termina, se guarda y la corrida cierra.

## Diseño

Cada pieza con una responsabilidad:

- **`sessions/pace.rs` (nuevo), decide.** Solo funciones puras, sin sistema ni reloj real:
  - `pub struct Signals { pub idle: Option<u64>, pub power: Power }`
  - `pub fn away(s: &Signals) -> bool`: `idle >= AWAY_AFTER` y `Power::Ac`.
  - `pub enum Round { Base, Extra }` y `pub fn may_start(round, elapsed, cfg, signals) -> bool`:
    - `Base`: `elapsed < max_minutes`. El tope de `max_blocks` ya lo pone `plan`.
    - `Extra`: `cfg.while_away && elapsed < AWAY_BUDGET && away(signals)`.
  - Constantes con el porqué: `AWAY_AFTER` (10 min: leer sin tocar el mouse no debería contar como ausencia; 1 min con `dev-pace`) y `AWAY_BUDGET` (2 h: finita, y la tarea de Windows corta a las 3 h).
- **`run.rs`, orquesta.**
  - `run`: después de `no_resources` levanta el modelo y llama al bucle de tandas. El flujo principal queda arriba:
    ```text
    let mut model = Model::start(...)?;          // una vez
    let mut ready = ready_now;                    // la exploración ya hecha
    let mut round = Round::Base;
    loop {
        let order = plan(&shape(&ready), now, cfg.max_blocks);
        let end = process(&mut model, &ready, &order, round, ...)?;
        if end != End::Planned || !continue_away(...) { break; }
        ready = explore(store, deps, now_at(deps))?;
        if ready.is_empty() { break; }
        round = Round::Extra; summary.extra_rounds += 1;
    }
    ```
  - `End { Planned, Limit, Failed, Returned }`: por qué terminó una tanda. Solo `Planned` (se procesó todo lo del plan) habilita otra.
  - `process` recibe `&mut Model` y la `Round`, y ya no levanta ni cierra el backend. Antes de cada bloque llama a `pace::may_start(round, clock(), cfg, (deps.signals)())`.
  - **`Model` (nuevo, en `run.rs`), extrae.** Junta `Backend` y la `Sessions` con los args vigentes. Tiene `start`, que mide `load_ms`, y `extract(block, origin) -> Result<Option<Extracted>>`, que es el bucle actual de `Chat` + `crashed` + `step_down` sacado de `process`. `None` significa que no hay escalón más bajo. `step_down` pasa a ser un método privado de `Model`. Así `process` solo recorre el plan, guarda y cuenta.
  - `explore` recibe `now` explícito. En una tanda extra, `now = deps.now + segundos transcurridos`, para que «sesión quieta 10 min» y la fecha de las notas no queden viejas.
- **`Deps` cambia (sin compatibilidad):**
  - quita `battery`;
  - suma `signals: &dyn Fn() -> Signals`, leídas en vivo antes de cada bloque extra y una vez al inicio para `no_resources`;
  - suma `clock: &dyn Fn() -> Duration`, el tiempo desde el inicio de la corrida (reemplaza el `Instant` interno, para testear `max_minutes` y `AWAY_BUDGET` sin esperar).
- **`Summary` suma** `extra_rounds`, `load_ms` (suma de arranques, incluidos los de `step_down`) y `blocks_ms` (tiempo dentro de bloques). Con `started` y `finished` alcanza para separar carga, inferencia y espera, también en producción.

## Tareas

- [ ] `pace.rs` con `Signals`, `away`, `Round`, `may_start` y tests de tabla:
  - umbral exacto (599 s presente, 600 s ausente);
  - `idle: None`;
  - `Battery` y `Unknown`;
  - `while_away = false`;
  - `AWAY_BUDGET` cumplido.
- [ ] `Model` con `start`, `extract` y `step_down`; `process` sin creación de backend ni bucle de reintento.
- [ ] Bucle de tandas en `run` con `End`; `explore` con `now` explícito.
- [ ] `Deps` con `signals` y `clock`; `run_sessions` (CLI) arma las reales.
- [ ] `Summary` con `extra_rounds`, `load_ms` y `blocks_ms`; `pending` se calcula sobre la última exploración.
- [ ] Tests de corrida (con `fake_server` y `start` que cuenta arranques):
  - ausente siempre y más bloques que `max_blocks` → procesa todo, **un solo arranque**, `extra_rounds ≥ 1`;
  - ausente → presente tras el bloque 2 → 2 bloques guardados, el 3.º sigue pendiente con su offset intacto, sin `save_args`;
  - `while_away = false` → igual que hoy (tope de `max_blocks`);
  - un bloque fallido en la tanda base → no hay tandas extra;
  - reloj falso pasado `AWAY_BUDGET` → termina;
  - los tests existentes (orden, escalera, batería, eventos) siguen pasando con los `Deps` nuevos.

## Aceptación

- `cargo test -p unicorn-core sessions` pasa.
- `process` y `run` quedan cortos, con el flujo arriba; ningún método repite el arranque o el reintento del backend.

Docs: paso 07 (`memoria.md`, «Corrida»).
