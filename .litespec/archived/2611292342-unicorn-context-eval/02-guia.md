# 02 Guía del agente (skill y MCP)

**Resultado:** el agente sabe que Unicorn solo compara palabras y busca con el vocabulario del código; confirma valores en el código y reconoce antes la falta de evidencia. Sin parámetro de intención.

- Archivos: `skills/unicorn/SKILL.md` (≤25 líneas renderizadas, en inglés), `SEARCH_GUIDE` en `crates/unicorn-cli/src/mcp.rs`, README EN/ES si cambia lo que describen.
- Contenido nuevo, breve (reemplazar líneas, no sumar bloques):
  - "Unicorn matches words, it does not understand: write the words the code would contain (identifiers, constants, English names), not the question."
  - Estrategia: texto para ubicar → símbolo o regex para fijar el dato.
  - "Docs and specs may be stale: confirm values and names in code."
  - Ausencia: una búsqueda de texto y una regex sin resultados → decir que no hay evidencia.
  - Un ejemplo corto por intención: dónde se define (símbolo), cómo funciona hoy (código), qué se diseñó (docs).
- Usar el paso 01 para elegir los ejemplos que de verdad funcionan en el corpus (anonimizados: sin nombres de pixan_art).
- Medir el costo: caracteres de la skill y del esquema MCP antes/después (hoy ~2155 y ~4249).

## Tareas

- [x] Reescribir la skill y `SEARCH_GUIDE` con el mismo contenido.
- [x] Actualizar tests de la descripción MCP si comparan el texto.
- [x] Registrar caracteres antes/después.

## Aceptación

- Skill ≤25 líneas renderizadas; la descripción del MCP crece ≤ +15 % (o baja).
- `cargo test --workspace` (tests de `mcp.rs`). El efecto se mide en el paso 08 (variante B "guía").

## Evidencia (2026-11-29)

- Skill: 3 líneas reemplazadas (consulta con palabras del código y regex para fijar valores; intención "definido / hoy / diseñado" con `--exclude/--include "*.md"`; criterio de ausencia), sin líneas nuevas. Plantilla 3269 → 3715 caracteres; renderizada sin fuentes 2155 → 2601 (~650 tokens reales a 2.27 caracteres/token).
- `SEARCH_GUIDE`: 1414 → 1873 caracteres; esquema MCP ~4249 → ~4708 (+11 %).
- README EN/ES: ejemplo regex y párrafo "Unicorn compara palabras".
- Checks: `go test -run 'TestRepoSkillTemplate|TestRenderSkill'` ok (≤25 líneas en todas las combinaciones); `cargo test -p unicorn-cli --test mcp` 6/6. Los tests no comparan el texto de `SEARCH_GUIDE`.
- El efecto en agentes se mide en el paso 08.

Docs: cli — la skill y `SEARCH_GUIDE` dicen que Unicorn compara palabras (no entiende), piden buscar con vocabulario del código y fijar valores con nombre o regex, confirmar en código y dar por ausente tras texto + regex sin resultados.
