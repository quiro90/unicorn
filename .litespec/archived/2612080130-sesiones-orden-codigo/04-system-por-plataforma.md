# 04 · `system/` con un archivo por sistema

## Resultado

`crates/unicorn-core/src/system.rs` (309 líneas, 17 `#[cfg]`) pasa a ser una carpeta:

| Archivo | Contenido |
|---|---|
| `system/mod.rs` | `Power`, la doc del módulo («solo mide; lo desconocido se dice»), un `#[cfg]` por plataforma para elegir el módulo y `pub use` de `free_ram`, `power` e `idle_seconds` |
| `system/windows.rs` | `free_ram`, `power`, `idle_seconds` con Win32; `power_from_windows` |
| `system/linux.rs` | `/proc/meminfo`, `/sys/class/power_supply`, `loginctl`; `power_from_supplies`, `parse_loginctl` |
| `system/macos.rs` | `pmset`, `ioreg`; `parse_pmset`, `parse_ioreg` (`free_ram` sigue en `None`) |
| `system/command.rs` | `output_of` (comando con límite de 2 s), compartido por Linux y macOS |

- **Los lectores puros se testean en todos los sistemas:** cada archivo de plataforma tiene una parte pura que se compila siempre (`pub(super) mod parse` sin `cfg`) y la parte que llama al sistema con `cfg`. Desaparecen los `cfg_attr(..., allow(dead_code))`: los lectores puros los usan sus tests en cualquier sistema y su plataforma en la real.
- Ningún llamador cambia: siguen usando `crate::system::{power, idle_seconds, free_ram, Power}`.

## Tareas

- [ ] Carpeta `system/` con los cinco archivos; mover las funciones sin cambiarlas.
- [ ] Tests en su archivo (`windows.rs`: `power_from_windows`; `linux.rs`: supplies y `loginctl`; `macos.rs`: `pmset` e `ioreg`), compilados en todos los sistemas.
- [ ] Sin `allow(dead_code)` en `system/`.

## Aceptación

- `mod.rs` sin lógica de plataforma más allá de elegir el módulo. Cada archivo de plataforma con ≤ 3 `#[cfg]`.
- `cargo clippy --all-targets -- -D warnings` limpio en Windows (CI cubre Linux y macOS).
