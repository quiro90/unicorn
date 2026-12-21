# 06 Verificación y docs

**Estado:** done salvo la prueba a mano en los clientes (2026-12-03).

## Tareas

- [x] Verificación global de `spec.md` (Rust y Go).
- [ ] Prueba a mano en Windows:
  - [ ] instalar con Claude Code y Codex;
  - [ ] confirmar que un `rg` y un `Select-String` del agente salen con el formato de unicorn;
  - [ ] confirmar que la guía aparece al iniciar la sesión;
  - [ ] confirmar que un comando con `|` no se toca.
- [x] Versión **0.3.0** en `Cargo.toml` del workspace.
- [x] Docs:
  - [x] `.litespec/docs/cli.md`: superficie sin `mcp`, con `stats` y `hook`.
  - [x] `.litespec/docs/instalador.md`: flujo, clientes, hook o skill, registro y "Sin verificar".
  - [x] `.litespec/docs/index.md`.
  - [x] `README.md` y `README.ES.md`.
- [x] Resumen final al usuario. Sin commit.

## Hecho

- Verificación global en verde (ver `spec.md`).
- Versión 0.3.0 en el workspace (`Cargo.toml` y `Cargo.lock`).
- Docs: `cli.md` (superficie, hook, stats, idioma, guía), `instalador.md` (flujo, hook o skill, fusión, registro, desinstalación, "Sin verificar"), `index.md` (punto 20), `README.md` y `README.ES.md` (integración, instalación, flags, uso, hook a mano, stats).
- **Falta (usuario):** la prueba a mano en los clientes reales (instalar y ver que un `rg` del agente sale con el formato de unicorn, que aparece la guía al iniciar y que un comando con `|` no se toca). Sin commit.
