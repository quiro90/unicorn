# 07 · Recursos del sistema fuera de la memoria de sesiones

**Resultado.** `memory/sessions/run.rs` solo contiene la corrida de la memoria de sesiones. La medición de RAM libre, que depende de la plataforma, vive en su propio módulo. Sin cambio de comportamiento.

**Punto de partida.** [sessions/run.rs](../../../crates/unicorn-core/src/memory/sessions/run.rs), 1050 líneas con secciones `exploración`, `proceso` y `recursos del sistema` (`free_ram` en tres variantes `#[cfg]`, desde ~636). La CLI llama a `sessions_run::free_ram()` ([unicorn-cli memory.rs:254](../../../crates/unicorn-cli/src/memory.rs)). Con el paso 01, `integrate_events` ya pasó a `batch`.

**Decisiones.**
- Módulo nuevo `unicorn-core/src/system.rs` con `free_ram()`. La CLI lo llama desde ahí.
- Si después del 01 la sección «exploración» de `run.rs` sigue siendo un bloque autónomo grande (más de ~150 líneas, sin estado compartido con «proceso»), se mueve a `sessions/explore.rs`. Si no, se queda.

**Tareas**

- [x] Mover `free_ram` y sus `#[cfg]` a `system.rs`; ajustar `use` en core y CLI.
- [x] Decidir y, si corresponde, mover «exploración».
- [x] Mapa de `AGENTS.md` si cambia la lista de módulos.

**Comprobaciones (requeridas).** Solo se mueve código; `cargo clippy` sin avisos en las tres plataformas a nivel de `cfg` (revisar que no quede ninguna variante sin usar); `cargo test --workspace` pasa.

**Hecho (2026-12-07).** `system.rs` con `free_ram` y `battery` (los dos eran «recursos del sistema»). «Exploración» se queda en `sessions/run.rs`: comparte `Ready` y `Deps` con el proceso.
Docs: mapa de AGENTS.md.
