# 07 · Descubrimiento: CLI, MCP de Unicorn y skill

Execution: medium

**Prerrequisitos:** 03, 04 y 05.

**Resultado:** la IA sabe qué fuentes puede pedir (solo las activas y sanas) y las usa desde la CLI o desde el MCP de Unicorn.

## Decisiones
- `unicorn sources [--refresh] [--clear]` lista `LOCAL`, `WEB: nombre — para qué` y `MCP: nombre (búsqueda / lectura)`, junto con las desactivadas y su motivo. `status` suma una línea de resumen.
- MCP (`crates/unicorn-cli/src/mcp.rs`): al arrancar, `tools()` agrega `web`/`mcp` (arrays con `enum` de las fuentes activas) a `search` solo si existen, y suma la herramienta `read`. Sigue el patrón actual Params → argv → clap.
- Skill `skills/unicorn/SKILL.md`: líneas nuevas con el marcador `<!-- sources: web|mcp|any -->` que el instalador filtra (paso 08), con el mismo criterio que `<!-- engine: … -->`. Siguen en inglés y cortas. El texto de cada fuente activa lo inserta el instalador.

## Tareas
- [ ] El subcomando `sources` y la línea en `status`.
- [ ] Los parámetros dinámicos y la herramienta `read` en el MCP, más sus tests (sin fuentes → el esquema queda igual que hoy).
- [ ] Las líneas de la skill para web, MCP y `read`.

**Hecho (2026-11-29).** Executed: executor; corrections: 0.
- Evidencia: fmt, clippy (con y sin `--no-default-features`), `cargo test --workspace` y `cargo test --workspace --no-default-features` en verde. Tests en `tests/mcp.rs`:
  - sin fuentes, el mismo esquema de 4 herramientas, sin palabras de fuente;
  - con `fake`, el `enum` es `["fake"]` y la desactivada no aparece;
  - `read` pasa por argv.
- Tests en `tests/mcp_source.rs`: `sources` con `DISABLED`, `--refresh` aprende las herramientas, `--clear`, `status` `SOURCES: mcp 1 (1 disabled)`.
- La lógica de armar el registro y el comando `sources` está en `crates/unicorn-cli/src/catalog.rs`. `Registry::{sources(kind), disabled(kind), probe(kind)}`; `Source::{tools, probe}`; las herramientas MCP salen del mapeo o de la caché de la última prueba (7 días). `unicorn sources` solo arranca servidores con `--refresh`.
- La herramienta MCP `read` solo aparece con alguna fuente activa.
- Skill: marcador `<!-- sources: web|mcp|any -->` y placeholders `{{web_sources}}`/`{{mcp_sources}}`. El paso 08 los compacta a una línea por tipo.

Docs: cli.md — `unicorn sources [--refresh] [--clear]` y la línea `SOURCES` en `status`; el MCP de Unicorn suma `web`/`mcp` (enum de las activas) y `read` solo si hay fuentes; la skill filtra `<!-- sources: … -->`.

## Aceptación
- Sin fuentes configuradas, `tools/list` no menciona `web`, `mcp` ni otras fuentes. Con un registro falso, el `enum` lista solo las activas.
- `unicorn sources` con un servidor desactivado lo muestra con su motivo y no lo incluye en el enum.
