# 02 · Señales: alimentación e inactividad

## Resultado

`system.rs` sabe, en los tres sistemas, **de qué se alimenta la PC** y **cuántos segundos lleva sin entrada la sesión del usuario**. Solo mide; no decide. Donde no se sabe, lo dice (`Unknown` / `None`).

```rust
pub enum Power { Ac, Battery(u8), Unknown }
pub fn power() -> Power;
pub fn idle_seconds() -> Option<u64>;
```

`Power` reemplaza a `battery()`: hoy `None` significa a la vez «enchufada» y «no sé», y la ausencia necesita distinguirlos.

## Código

- `crates/unicorn-core/src/system.rs`:
  - **Windows:**
    - `power`: `GetSystemPowerStatus`. `BatteryFlag & 128` (sin batería) o `ACLineStatus == 1` → `Ac`; `ACLineStatus == 0` y `BatteryLifePercent <= 100` → `Battery(%)`; el resto → `Unknown`.
    - `idle_seconds`: `GetLastInputInfo` y `GetTickCount`, restados con `wrapping_sub` (el contador de 32 bits da la vuelta a los 49,7 días). La tarea corre con `InteractiveToken` en la sesión del usuario, que es la que interesa. `windows-sys`: `Win32_UI_Input_KeyboardAndMouse`.
  - **Linux:**
    - `power`: `/sys/class/power_supply`. Sin ninguna entrada `type = Battery` → `Ac` (escritorio). Una batería `Discharging` → `Battery(capacity)`. Si no → `Ac`. Sin la carpeta → `Unknown`.
    - `idle_seconds`: logind con `loginctl` (sin dependencia nueva): la sesión gráfica del usuario (`loginctl show-user <uid> -p Display --value`; `uid` con `libc::getuid`, dependencia que suma el paso 01) y su `IdleHint` e `IdleSinceHint` (`show-session <id> -p IdleHint -p IdleSinceHint`). `IdleHint=no` → `Some(0)`; `yes` → ahora − `IdleSinceHint` (µs, reloj real); sin sesión o error → `None`. *Supuesto a verificar*: GNOME y KDE publican `IdleHint`; un escritorio que no lo publica queda en `no` y la corrida se comporta como hoy.
  - **macOS:**
    - `power`: `pmset -g batt`. «Now drawing from 'AC Power'» → `Ac`; «'Battery Power'» con `NN%` → `Battery(NN)`; si no → `Unknown`. (De paso, macOS deja de saltear el chequeo de batería baja.)
    - `idle_seconds`: `ioreg -c IOHIDSystem -d 4 -r -k HIDIdleTime`, valor en ns. No pide permisos.
  - **Una sola ayuda** para correr un comando y leer su salida con timeout corto (la usan `loginctl`, `pmset` e `ioreg`), y **un parser puro por formato** (`parse_loginctl`, `parse_pmset`, `parse_ioreg`) para testear con texto de ejemplo.
- `crates/unicorn-core/src/memory/sessions/run.rs` `no_resources`: `Power::Battery(p) if p < LOW_BATTERY` → `low battery`.
- `crates/unicorn-cli/src/memory.rs` `run_sessions`: arma las señales con `system::power` e `idle_seconds` (paso 03).

## Tareas

- [ ] `Power`, `power()` e `idle_seconds()` por plataforma; borrar `battery()`.
- [ ] Parsers puros con tests: salida real de ejemplo de `pmset` (AC y batería), `ioreg` y `loginctl` (`yes` y `no`).
- [ ] Tests de la regla de Windows con una función pura `power_from(ac_line, flag, percent)`.
- [ ] `no_resources` y su test de batería baja con `Power::Battery(12)`.
- [ ] Prueba manual en esta PC (Windows): `idle_seconds` sube con la PC quieta y vuelve a 0 al mover el mouse (con `dev-pace`, paso 05).

## Aceptación

- `cargo test -p unicorn-core system` pasa en los tres sistemas (los parsers se prueban en todos).
- Sin batería ni señal, nada cambia respecto de hoy.

Docs: paso 07 (`memoria.md`: señales por sistema y sus límites).
