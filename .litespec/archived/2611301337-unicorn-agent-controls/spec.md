# unicorn-agent-controls

**Estado:** done. Explore y Propose el 2026-11-29; revisado e implementado el 2026-11-30 (primera ronda 00–08, segunda 09–15). Archivado el 2026-11-30 con autorización del usuario ("Sí, archivar ahora").

**Autorización de implementación (usuario, 2026-11-30):** pasos 00–06 y 08 (medición y guía, antes numerado 07). Paso 07 (`--files`) autorizado el mismo día ("Sí, arrancá"). B: **1 corrida por pregunta** (9 dev, Sonnet), base y final.

## Objetivo

Que la IA tenga herramientas explícitas para decirle a Unicorn dónde buscar, dónde no, qué tipo de cosa quiere y desde dónde está mirando, sin que Unicorn interprete ni tenga reglas internas sobre qué es importante. Unicorn aplica lo que se le pide y muestra qué aplicó.

Fuera de alcance: índice de vectores (`unicorn-semantic-recall`), reglas automáticas de exclusión, cualquier juicio sobre vigencia de documentos, la medición final comparativa (cambio propio, `unicorn-final-eval`, registrado en `.litespec/docs/index.md`).

## Acuerdo (usuario, 2026-11-29)

- Pedido: "la IA si quisiera debería tener que poder excluir directorios… path relativo o absoluto, para que directamente NO BUSQUE ahí adentro… excluir tipos de documentos… darle más flexibilidad… no obligando a unicorn a saber qué excluir o reglas internas, SINO que tenga la IA herramientas para indicarle cosas… si se puede indicarle 'contexto'".
- Propuesta aceptada ("Ok planifica el agente control… hacé propose todo así queda listo para después"): los 6 puntos de abajo, en un cambio propio, antes de `unicorn-semantic-recall`. Antes de aplicarlo se cierra `unicorn-context-eval` (archivo y commit).
- Sin sintaxis nueva de comodines: se usan los globs de `.gitignore` que ya acepta `--exclude`; regex sigue siendo para contenido.

## Acuerdo de revisión (usuario, 2026-11-30)

- Pedido: "deberíamos aplicar … la intención es mejorar y pulir funciones de unicorn. Todo se modifica y se aplica de 0 lo necesario".
- **Compatibilidad: libre de romper.** Se puede cambiar salida, JSON y flags existentes si queda mejor; si cambia un campo existente del JSON, `schema_version` pasa a 4.
- **Flag sin mejora:** no se descarta solo. Se habla con el usuario y se intenta una alternativa o se saca. "La intención es dejar lo mejor posible."
- **Mediciones:** el usuario no confía del todo en los escenarios actuales. Antes de cambiar código se define un conjunto de pruebas fijo y se mide antes y después (paso 00). Los datos son de desarrollo y no se publican: "no quiero dejar mal parado a unicorn"; las pruebas oficiales con distintos modelos y agentes se definen después. Para agentes se usa **Sonnet**.
- **Búsqueda por nombre de archivo** (usuario, 2026-11-30): "la búsqueda solo de archivos (de cualquier tipo) … no buscar solo cosas por contenido en archivo sino solo nombre de ficheros… ejemplo busco `*explore*`". Se suma como paso 07 con un flag propio, `--files PATRÓN`, y la consulta de contenido pasa a ser opcional (el contenido sigue siendo el default). Timeouts separados: `--files-timeout` y `--timeout` (contenido). Motivo: si la IA busca un programa, hoy Unicorn no lo encuentra.
- **Medición final (fuera de este cambio):** va en un cambio propio después de este (ver "Fuera de alcance").
- **`--only tests`/`code` (revertido en 09):** por fragmento (los tests inline de Rust, `#[cfg(test)]`, cuentan como tests), no solo por ruta.

## Acuerdo de la segunda ronda (usuario, 2026-11-30)

- Pedido: "facilidad, orden y experiencia para la IA": nombres que ya asocia a herramientas conocidas, sin comandos que hagan lo mismo, instrucciones "concisas, organizadas, sin omitir herramientas".
- `--only` se saca; queda `--include` (corregido para carpetas), combinable con `--exclude`. `--not`, `--prefer` y `--path` se conservan (decisiones en el paso 08).
- `--regex` como flag propio en `search` y `read`; `--mode` queda para `semantic`/`hybrid`.
- Comandos separados, uno por llamada: `search` (contenido), `files` (nombres; reemplaza a `search --files`), `read` (la parte justa: ubicación · búsqueda · tope). Sin prefijos `--f-`/`--w-`.
- `--max-chars` como límite visible; `--max-tokens` oculto.
- `--help` agrupado; skill y MCP por grupos, en el mismo orden.
- Fuera: sugerencias en la salida (`TRY:` de flags), anotado como spec propio en `.litespec/docs/index.md`.

## Hallazgos (verificados en el código y en el corpus de prueba)

- `--include`/`--exclude` existen en CLI y MCP (`crates/unicorn-cli/src/main.rs:118-122`, `mcp.rs:146-147`, `223-227`). Se repiten (`Vec<String>`), son globs de `ignore::overrides` relativos a la raíz (`walk.rs`, `UserFilter`), y un directorio ancestro excluido excluye todo su contenido.
- Probado en el corpus de `unicorn-context-eval`: `archived/`, `.litespec/archived`, `**/archived/**` y `*.md` excluyen bien. **`./.litespec/archived` y la ruta absoluta no excluyen nada y no avisan**: la IA cree que filtró.
- El filtro se evalúa por archivo después de recorrer (`Scan::accept`), no poda directorios: se recorren igual.
- El grafo (`related.rs`, `relate`) solo une a los candidatos léxicos: las semillas del PageRank personalizado son los 10 primeros (`SEED_COUNT`). Hoy no hay forma de sembrarlo desde un archivo que la IA elija.
- Los tipos (`kind`) dependen del lenguaje (`syntax.rs`: `fn`, `method`, `function`, `getter`, `setter`, `constructor`, `class`…, `chunk.rs`: `const`, `section`, `header`, ventanas sin kind): `--kind` necesita grupos estables.
- Búsqueda por nombre: no existe. Los binarios y los archivos de más de 1 MB se saltean por completo (`corpus.rs:21-26`, `is_binary`, `MAX_FILE_BYTES`). La ruta es solo un campo de bajo peso del BM25F, y un archivo que coincide solo por ruta no se entrega (`score.rs`, `has_content_ignores_the_path`). `map` muestra conteos por carpeta, no busca.
- La skill está limitada a ≤25 líneas (`TestRepoSkillTemplate` en `installer/`): sumar flags obliga a compactar.

## Decisiones compartidas

- **La IA decide, Unicorn aplica y lo dice.** Todo filtro o señal activa aparece en una línea `FILTER:` (compact) y en `filters` (JSON). Un filtro que no coincide con nada se avisa; nunca se ignora en silencio.
- **Duro vs. blando:** `--exclude`/`--include`/`--kind`/`--must`/`--not` quitan resultados; `--prefer`/`--near` solo reordenan, nunca quitan.
- **Mismas reglas en CLI y MCP:** el MCP sigue convirtiendo parámetros en argv (`mcp.rs`), así los defaults y la salida son idénticos.
- **Medir antes de conservar:** cada flag se mide con el conjunto fijo del paso 00 (A sin agentes con `bench/visible.py`; B con Sonnet). Si no baja búsquedas o tokens sin perder decisivas, se habla con el usuario: alternativa o se saca. La skill solo nombra lo que se conserva.
- **Resultados privados:** todo va a `Desarrollo/unicorn-bench-dev/`, fuera del repo (ver paso 00). No se toca `bench/BENCHMARKS.md`, `bench/results/` ni los README con estos números.
- **El conjunto reservado no se mira hasta el final** (q06, q08, q12, q13), para no ajustar los flags a las preguntas de desarrollo.

## Continuidad

- `extend`: flags de `search` (CLI y MCP), cabeceras compact y JSON. `preserve`: semántica actual de `--include`/`--exclude` con globs relativos (mismo resultado para los patrones que ya funcionan), exclusiones fijas (`.git/`, `.env*`, binarios…), `.gitignore` sigue mandando sobre `--include`.
- Compatibilidad: libre de romper (acuerdo 2026-11-30). Los cambios a salida o flags existentes se anotan en su paso y en `cli.md`; cambiar un campo existente del JSON sube `schema_version` a 4 (primera ronda) y a 5 (segunda: `search` sin `names`, `chars` en lugar de `tokens`). Skill ≤25 líneas, salvo que el usuario acepte subirlo (paso 14).

## Aceptación global

- Con un corpus de prueba: `--exclude ./x`, `--exclude <ruta absoluta>/x` y `--exclude x` dan el mismo resultado; un patrón sin coincidencias produce un aviso.
- `FILTER:` muestra lo aplicado en cada búsqueda con filtros o señales.
- El conjunto fijo del paso 00 da el mismo resultado base antes de empezar; se compara antes/después con el mismo binario de referencia.
- A: por cada flag conservado, al menos una pregunta de dev con menos tokens o una decisiva más visible que sin él, y ninguna decisiva perdida en las demás.
- fmt, clippy (también `--no-default-features`), `cargo test --workspace`; `go test` en `installer/` (skill).

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Conjunto de pruebas fijo y línea base](00-pruebas.md) | none | done |
| [01 Rutas de filtro confiables](01-rutas-filtro.md) | 00 | done |
| [02 Alcance por tipo de archivo (`--only`)](02-only.md) | 01 | done |
| [03 Tipo de fragmento (`--kind`)](03-kind.md) | 01 | done |
| [04 Términos obligatorios y prohibidos (`--must`/`--not`)](04-must-not.md) | 01 | done |
| [05 Preferir una ruta (`--prefer`)](05-prefer.md) | 01 | done |
| [06 Contexto desde un archivo (`--near`)](06-near.md) | 05 | done |
| [07 Búsqueda por nombre de archivo](07-archivos.md) | 01 | done |
| [08 Medición y guía (primera ronda)](08-medicion-guia.md) | 02–07 | done |
| [09 `--include` con carpetas y fuera `--only`](09-include.md) | 08 | done |
| [10 `--regex` como flag propio](10-regex.md) | 08 | done |
| [11 Comando `unicorn files`](11-files-comando.md) | 09 | done |
| [12 `read`: ubicación, búsqueda y tope](12-read.md) | 10, 13 | done |
| [13 `--max-chars` como único límite](13-max-chars.md) | 08 | done |
| [14 `--help` agrupado, skill y MCP](14-guia.md) | 09–13 | done |
| [15 Medición final del cambio](15-medicion-final.md) | 14 | done |

Orden sugerido: 00 → … → 08 (hecho); 09 → 10 → 13 → 11 → 12 → 14 → 15 (todos tocan `main.rs`/`mcp.rs`: uno por vez).

## Evidencia global (2026-11-30)

- fmt, clippy (también `--no-default-features`), `cargo test --workspace`, `go vet`/`go test` en `installer/`: en verde con el código final (sin commit).
- Compatibilidad: sin flags, A-base (13 preguntas × 3 estilos) da idéntico a la base; `schema_version` pasa a 4 (consulta opcional, `filters`, `names`, `partial`), como se acordó.
- Integración no cubierta: el MCP solo se probó con los tests de `crates/unicorn-cli/tests/mcp.rs` (parámetros y argv), no con un cliente real.

## Verificación global

Al cerrar cada paso: fmt, clippy (también `--no-default-features`), `cargo test --workspace`. En 08 y 14, además `go vet`/`go test` en `installer/` (skill).

## Cierre (2026-11-30)

- **Verificación:** fmt, clippy (también `--no-default-features`), `cargo test --workspace`, `go vet`/`go test` en `installer/` en verde.
  - A: sin flags igual a la base; mejoras en `--include` con carpeta, `read` acotado y `files`.
  - B: 9/9, empate en costo.
- **Docs:**
  - `.litespec/docs/cli.md`: comandos, filtros, `read`, `files`, presupuesto en caracteres, schema 5, MCP.
  - `.litespec/docs/busqueda.md`: semillas del grafo con `--near`.
  - `.litespec/docs/index.md`: cambio hecho; próximos `unicorn-final-eval` e idea `TRY`.
  - `.litespec/docs/benchmarks.md` y `bench/BENCHMARKS.md`: marcados como pruebas de desarrollo.
  - README EN/ES y `skills/unicorn/SKILL.md`.
- **Versión:** v0.1.2 (`Cargo.toml`, README).
- **Limitaciones:**
  - B con 1 corrida y un solo agente;
  - MCP probado solo con los tests (sin cliente real);
  - `read :N` en Markdown trae la sección entera.
- **Cierre:** verificado y autorizado; carpeta movida a `.litespec/archived/2611301337-unicorn-agent-controls/`.
