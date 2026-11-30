# unicorn-agent-controls

**Estado:** ready. Explore confirmado y Propose hecho el 2026-11-29. **Implementación no autorizada todavía.**

## Objetivo

Que la IA tenga herramientas explícitas para decirle a Unicorn dónde buscar, dónde no, qué tipo de cosa quiere y desde dónde está mirando, sin que Unicorn interprete ni tenga reglas internas sobre qué es importante. Unicorn aplica lo que se le pide y muestra qué aplicó.

Fuera de alcance: índice de vectores (`unicorn-semantic-recall`), reglas automáticas de exclusión, cualquier juicio sobre vigencia de documentos.

## Acuerdo (usuario, 2026-11-29)

- Pedido: "la IA si quisiera debería tener que poder excluir directorios… path relativo o absoluto, para que directamente NO BUSQUE ahí adentro… excluir tipos de documentos… darle más flexibilidad… no obligando a unicorn a saber qué excluir o reglas internas, SINO que tenga la IA herramientas para indicarle cosas… si se puede indicarle 'contexto'".
- Propuesta aceptada ("Ok planifica el agente control… hacé propose todo así queda listo para después"): los 6 puntos de abajo, en un cambio propio, antes de `unicorn-semantic-recall`. Antes de aplicarlo se cierra `unicorn-context-eval` (archivo y commit).
- Sin sintaxis nueva de comodines: se usan los globs de `.gitignore` que ya acepta `--exclude`; regex sigue siendo para contenido.

## Hallazgos (verificados en el código y en el corpus de prueba)

- `--include`/`--exclude` existen en CLI y MCP (`crates/unicorn-cli/src/main.rs:118-122`, `mcp.rs:146-147`, `223-227`). Se repiten (`Vec<String>`), son globs de `ignore::overrides` relativos a la raíz (`walk.rs`, `UserFilter`), y un directorio ancestro excluido excluye todo su contenido.
- Probado en el corpus de `unicorn-context-eval`: `archived/`, `.litespec/archived`, `**/archived/**` y `*.md` excluyen bien. **`./.litespec/archived` y la ruta absoluta no excluyen nada y no avisan**: la IA cree que filtró.
- El filtro se evalúa por archivo después de recorrer (`Scan::accept`), no poda directorios: se recorren igual.
- El grafo (`related.rs`, `relate`) solo une a los candidatos léxicos: las semillas del PageRank personalizado son los 10 primeros (`SEED_COUNT`). Hoy no hay forma de sembrarlo desde un archivo que la IA elija.
- Los tipos (`kind`) dependen del lenguaje (`syntax.rs`: `fn`, `method`, `function`, `getter`, `setter`, `constructor`, `class`…, `chunk.rs`: `const`, `section`, `header`, ventanas sin kind): `--kind` necesita grupos estables.
- La skill está limitada a ≤25 líneas (`TestRepoSkillTemplate` en `installer/`): sumar flags obliga a compactar.

## Decisiones compartidas

- **La IA decide, Unicorn aplica y lo dice.** Todo filtro o señal activa aparece en una línea `FILTER:` (compact) y en `filters` (JSON). Un filtro que no coincide con nada se avisa; nunca se ignora en silencio.
- **Duro vs. blando:** `--exclude`/`--include`/`--only`/`--kind`/`--must`/`--not` quitan resultados; `--prefer`/`--near` solo reordenan, nunca quitan.
- **Mismas reglas en CLI y MCP:** el MCP sigue convirtiendo parámetros en argv (`mcp.rs`), así los defaults y la salida son idénticos.
- **Medir antes de conservar:** cada flag se mide con las preguntas de `bench/context-eval.local.json` (A sin agentes, `bench/visible.py`). Se descarta lo que no baje búsquedas o tokens sin perder decisivas. La skill solo nombra lo que se conserva.

## Continuidad

- `extend`: flags de `search` (CLI y MCP), cabeceras compact y JSON. `preserve`: semántica actual de `--include`/`--exclude` con globs relativos (mismo resultado para los patrones que ya funcionan), exclusiones fijas (`.git/`, `.env*`, binarios…), `.gitignore` sigue mandando sobre `--include`.
- Compatibilidad `required`: JSON con campos nuevos opcionales (`filters`), sin cambiar los existentes; `schema_version` se mantiene en 3 salvo que un paso cambie un campo existente (entonces 4, anotado en el paso). Skill ≤25 líneas.

## Aceptación global

- Con un corpus de prueba: `--exclude ./x`, `--exclude <ruta absoluta>/x` y `--exclude x` dan el mismo resultado; un patrón sin coincidencias produce un aviso.
- `FILTER:` muestra lo aplicado en cada búsqueda con filtros o señales.
- A: por cada flag conservado, al menos una pregunta de dev con menos tokens o una decisiva más visible que sin él, y ninguna decisiva perdida en las demás.
- fmt, clippy (también `--no-default-features`), `cargo test --workspace`; `go test` en `installer/` (skill).

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [01 Rutas de filtro confiables](01-rutas-filtro.md) | none | pending |
| [02 Alcance por tipo de archivo (`--only`)](02-only.md) | 01 | pending |
| [03 Tipo de fragmento (`--kind`)](03-kind.md) | 01 | pending |
| [04 Términos obligatorios y prohibidos (`--must`/`--not`)](04-must-not.md) | 01 | pending |
| [05 Preferir una ruta (`--prefer`)](05-prefer.md) | 01 | pending |
| [06 Contexto desde un archivo (`--near`)](06-near.md) | 05 | pending |
| [07 Medición y guía](07-medicion-guia.md) | 02–06 | pending |

Orden sugerido: 01 → 02 → 03 → 04 → 05 → 06 → 07 (02–05 tocan el mismo pipeline: uno por vez).

## Verificación global

Al cerrar cada paso: fmt, clippy (también `--no-default-features`), `cargo test --workspace`. En 07, además `go vet`/`go test` en `installer/`.
