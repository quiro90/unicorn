# 07 · Documentación viva con los nombres nuevos

## Tareas

- [ ] `.litespec/docs/memoria.md`: las referencias de código pasan a los módulos nuevos (`run::rounds`, `round.rs` `process`/`commit_block`, `model.rs` `Model`, `ready.rs` `explore`, `plan.rs`, `pace.rs` y `trace.rs`, `system/`). Sin cambios de comportamiento que contar.
- [ ] `.litespec/docs/estado.md` y `benchmarks.md`: `pace::trace` → `trace::trace` (o el nombre que quede).
- [ ] `AGENTS.md` (mapa): `system.rs` → `system/` (RAM, alimentación e inactividad, un archivo por sistema).
- [ ] Buscar nombres viejos (`run::Model`, `run::plan`, `pace::trace`, `system.rs`) en docs, README y comentarios, y actualizarlos.

## Aceptación

- Cada doc nombra el archivo que implementa lo que describe, con el nombre vigente.
