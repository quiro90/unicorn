# 06 Guía para el modelo: skill, MCP y AGENTS.md

**Estado:** done (2026-12-01).

**Acuerdo (usuario, 2026-11-30):**
- **Vacíos:** "1 empty se busca de otra forma, si hay resultados ok se sigue examinando, sino 2 empty chau… 2 en total".
- **Débiles:** "si se devuelve algo débil aclararlo… regla de 3 o 4 strikes débiles puede detenerse".
- **`read`:** darle "más protagonismo".
- **Todas las superficies:** "mejorar el agents.md y el mcp con la información brindada al modelo… sin ser tan largo… mantener el minimalismo".

**Resultado:** todo lo que el modelo lee sobre Unicorn dice lo mismo, en poco texto: cuándo usarlo, cómo seguir y cuándo parar.

## Superficies que lee el modelo (hoy)

| Superficie | Dónde está | Cuándo la ve | Estado hoy |
|---|---|---|---|
| Skill | `skills/unicorn/SKILL.md` (y la copia en `installer/payload/`) | al invocar la skill; el bench la inyecta en mixed y unicorn | 25 líneas, catálogo de flags |
| Instrucciones del servidor MCP | `INSTRUCTIONS` en `mcp.rs` | siempre, al conectar el MCP | 5 líneas: qué hace cada comando |
| Descripciones de las herramientas MCP | `SEARCH_GUIDE`, `READ_GUIDE`, `FILES_GUIDE` en `mcp.rs` | en cada herramienta | repiten la skill casi literal |
| `AGENTS.md` / `CLAUDE.md` del proyecto | no existe; el instalador no lo escribe | siempre, en cada sesión | — |

Hallazgo de v0.1.2: en mixed, Opus usó Unicorn en 10 de 51 corridas y casi siempre solo en la primera llamada. Le faltaba saber **cuándo** conviene Unicorn frente a grep. Ese "cuándo" es lo que tiene que decir la superficie que el modelo ve siempre (las instrucciones del MCP y `AGENTS.md`). El "cómo" (flags y salida) queda en la skill y en las descripciones de las herramientas.

## Contrato (texto en inglés, porque va literal al prompt)

- **Lo que se ve siempre** (instrucciones del MCP y bloque de `AGENTS.md`), 3 a 5 líneas:
  - **cuándo usar Unicorn:** conceptos sin nombre exacto, muchas coincidencias, archivos grandes, orientarse en el repo; para un identificador exacto, `def`/`search` o grep valen igual;
  - **flujo:** `search` (o `def`/`refs`) para ubicar → `read path:a-b` para ver;
  - **parada:** con el valor y el `file:line`, responder.
- **Skill y descripciones de las herramientas** (el "cómo"):
  - **vacíos (2 en total):** el primer `empty` se reformula una vez (otras palabras, `--regex -w` o `--stem`); el segundo, contando toda la tarea e informado por `EMPTY: n/2`, se concluye "no hay evidencia" o "ese nombre no existe en esta versión";
  - **débiles:** `WEAK`/`low` no es un hallazgo. Con 3 acumulados (`WEAK: n`) se concluye con lo que haya. El tope, 3 o 4, se fija en el paso 07;
  - **límites:** `LIMIT: fragments` → `--offset`, no `--max-chars`; `truncated` → paginar o leer, no reformular;
  - **COVERAGE `✗`:** ese término no aparece. Si era una suposición, no existe con ese nombre;
  - **recetas:** valor o definición → 1 `search` o `def`; flujo → `def` + `refs` + `read`; sin evidencia → regla de vacíos;
  - **Windows:** regex con `|` entre comillas simples.
- **Una sola fuente de verdad:** las descripciones del MCP se derivan del mismo texto que la skill (o se prueban contra ella), para que no se desincronicen.
- **Minimalismo:**
  - la skill sigue en 25 líneas o menos: se sacan los flags poco usados en v0.1.2, que siguen en `--help`, y entran las reglas;
  - el bloque de `AGENTS.md` tiene 5 líneas o menos.
- **`AGENTS.md`:** el instalador lo ofrece como opcional, con una pregunta y entre marcadores (`<!-- unicorn -->`), para poder quitarlo al desinstalar. Nunca lo escribe sin preguntar. A decidir en la revisión: si va también a `CLAUDE.md`, o solo a `AGENTS.md` y un `@AGENTS.md` en `CLAUDE.md`.

## Tareas

- [x] Redactar el bloque "siempre" y reemplazar `INSTRUCTIONS` en `mcp.rs` (y `SOURCES_INSTRUCTIONS` si hace falta).
- [x] Reescribir `skills/unicorn/SKILL.md` y `installer/payload/SKILL.md`; alinear `SEARCH_GUIDE`, `READ_GUIDE` y `FILES_GUIDE`, y sumar las guías de `def`/`refs`.
- [x] Instalador: paso opcional para el bloque de `AGENTS.md` (escribir y desinstalar), con su test.
- [x] Test que verifica que la skill y las descripciones del MCP nombran las mismas reglas (vacíos, débiles, parada, `read`).
- [x] Bench: que la variante mixed reciba también el bloque "siempre", como recibiría `AGENTS.md`. Regenerar `bench/prompts/` (`run.py --write-prompts`).

## Aceptación

- `go test` del instalador y `cargo test` en verde.
- La skill tiene 25 líneas o menos, el bloque de `AGENTS.md` 5 o menos, y las instrucciones del MCP 5 o menos.
- Las tres superficies nombran `read`, la regla de vacíos, la de débiles y la de parada, sin contradecirse.

## Hecho

- `INSTRUCTIONS` del MCP reescrito (flujo ubicar → `read`, cuándo parar, 2 `EMPTY`, `WEAK` no es evidencia); `SEARCH_GUIDE` nuevo y `DEF_GUIDE`/`REFS_GUIDE`.
- `skills/unicorn/SKILL.md` reescrita (≤25 líneas, el test del instalador pasa); el payload del instalador se copia al compilar.
- Instalador: bloque opcional de `AGENTS.md` (`installer/agents.go`, `--agents-md`, pregunta en el wizard, solo alcance de proyecto), con desinstalación y tests.
- Test `instructions_search_guide_and_skill_share_the_rules`.
- Bench: `{agents}` en los prompts mixed y unicorn (`render_agents_block` en `run.py`).
