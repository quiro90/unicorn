# 14 `--help` agrupado, skill y MCP

**Estado:** done (2026-11-30).

**Acuerdo (usuario, 2026-11-30):** instrucciones "concisas, organizadas, sin omitir herramientas, con una explicación breve y útil de cada una", para que la IA sepa usarlas sin consultar `--help`. Nombres que ya asocia a herramientas conocidas (`rg`, `fd`, `.gitignore`, Read). Revisar que no queden comandos que hagan lo mismo o se pisen. Dentro de cada grupo, lo más útil primero.

**Resultado:** la skill, la guía del MCP y el `--help` muestran los mismos grupos en el mismo orden, sin duplicados.

## Contrato

**Comandos** (uno por llamada, cada uno con sus flags):

| Comando | Qué hace | Equivale a |
|---|---|---|
| `search` | contenido | `rg` |
| `files` | archivos por nombre, sin contenido | `fd` |
| `read` | la parte justa de un archivo, página o recurso | Read |
| `map`, `status`, `sources`, `index` | panorama, índice, fuentes | — |

**Orden de la guía:**
1. `search` y qué buscar: palabras o `--regex`; `--kind const|fn|type|doc`; `--must` / `--not`; `--near archivo:línea`; `--mode semantic|hybrid` solo si hay motor.
2. Dónde buscar: `--path`; `--include`; `--exclude` (regla en una línea: "barra al final = carpeta, `*` = patrón de archivos"); `--prefer` al final.
3. Cantidad: `--max-chars`, `--detail`, repetir la búsqueda / `--offset` / `--fresh`, `--timeout`.
4. `files`.
5. `read` (ubicación · búsqueda · tope).
6. Fuentes externas: `--web`, `--mcp`, `sources`.

- `--help` de `search` con `help_heading` en esos grupos; al final, "Avanzado": `--embed-model`, `--rerank-model`, `--rerank`/`--no-rerank`, `--max-files`, `--max-fragments`, `--max-fragment-lines`, `--min-score`, `--no-index`, `--context`, `--stem`, `--prf`, `--no-synonyms`, `--format`.
- Duplicados a revisar al implementar (se anota qué se hizo con cada uno): `--max-tokens`/`--max-chars` (13), `--mode regex`/`--regex` (10), `search --files`/`files` (11), `--only`/`--include` (09).
- **Límite de la skill:** hoy ≤25 líneas (`TestRepoSkillTemplate`, `installer/`). Si con todos los comandos no entra sin perder claridad, se le propone al usuario subir el límite antes de cambiar el test (asunción: con los grupos entra en ~30).

## Tareas

- [x] `help_heading` en `SearchArgs`, `FilesArgs`, `ReadArgs`.
- [x] Reescribir `skills/unicorn/SKILL.md` por grupos; `SEARCH_GUIDE`, `READ_GUIDE` y la descripción de `files` en `mcp.rs`.
- [x] Revisión de duplicados y ambigüedades (tabla en "Implementado").
- [x] `go vet`/`go test` en `installer/`.
- [x] README EN/ES y `cli.md` con el mismo orden.

## Aceptación

- Cada flag documentado aparece una sola vez en la skill y en el MCP, en su grupo.
- `unicorn search --help` muestra los grupos en el orden de arriba.
- La skill no menciona `--help`, y nombra todos los comandos.

## Implementado

- `--help` agrupado con `help_heading` en `SearchArgs`, `FilesArgs`, `ReadArgs`, `ExpansionArgs` y `ModelArgs`:
  - Qué buscar
  - Dónde buscar
  - Cantidad y paginación
  - Fuentes externas
  - Avanzado
- `--include`/`--exclude` explican "`dir/` = carpeta, `*.md` = patrón".
- `skills/unicorn/SKILL.md` reescrita por grupos, **en 25 líneas** (no hizo falta subir el límite):
  - comandos (search/files/read/map…);
  - search; qué; dónde; cantidad;
  - línea de resultado; read;
  - COVERAGE; low_confidence;
  - motor; fuentes.
- MCP: `INSTRUCTIONS`, `SEARCH_GUIDE`, `FILES_GUIDE` y `READ_GUIDE` con el mismo orden.

**Duplicados y ambigüedades revisados:**

| Par | Resolución |
|---|---|
| `--only`/`--include` | `--only` se sacó (09) |
| `--mode regex`/`--regex` | alias oculto (10) |
| `--max-tokens`/`--max-chars` | `--max-tokens` oculto (13) |
| `search --files`/`files` | se sacó `search --files` (11) |
| `--query`/posicional | los dos valen, mismo efecto |
| `min_score` en la guía del MCP sin parámetro MCP | se sacó la mención |
| `--path`/`--include` | se conservan los dos: raíz frente a filtro |

## Verificación

- fmt, clippy (también `--no-default-features`), `cargo test --workspace` (todo en verde) y `go vet`/`go test` en `installer/`. `TestRepoSkillTemplate` en verde con los 12 combos.
- README EN/ES con la tabla en el mismo orden que `--help` y con `files`/`read`; `cli.md` actualizado.

Docs: cli — guía de agentes ordenada por grupos en skill, MCP y `--help`; skill en 25 líneas.
