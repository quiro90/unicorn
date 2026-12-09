# 02: Vista de `unicorn stats`

Requiere 01: `Project::kinds` (`Kind` → `Usage`), `Project::usage()`, `Project::queries_usage()` y `Usage::{saved, saved_pct}`.

## Resultado

`unicorn stats` (y `admin stats`) muestra **tokens ahorrados** con su porcentaje y el desglose por tipo, en vez de "Tokens avoided (estimate)" y "Reduced outputs". Se mantienen el filtro por proyecto (una ruta) y `--all`.

## Diseño

- `stats_view/sections.rs`:
  - "Tokens entregados" usa `queries_usage().out`.
  - La sección nueva "Tokens ahorrados" / "Tokens saved" tiene una línea de total (`~X · Y% de lo que habría recibido`) y una por cada tipo con llamadas (`tipo · N llamadas · ~X · Y%`). La formatea una sola función (`saved_line`) para el total y para cada tipo.
- Nombres de tipo: una función `kind_name(Kind, Lang)` en `text.rs`.

| `Kind` | Español | Inglés |
|---|---|---|
| `Search` | búsqueda | search |
| `List` | listado | list |
| `Read` | lectura | read |
| `Document` | documento | document |
| `Web` | web | web |
| `Other` | otros | other |
| `Hook` | salidas de la IA | AI outputs |

## Tareas

- [x] `sections.rs` y `text.rs`.
- [x] `stats_view/mod.rs`: `sample_project` con `kinds` y la vista exacta en los dos idiomas.
- [x] `README.md` y `README.ES.md`: la línea **Local stats** / **Estadísticas locales**.

## Aceptación

- `cargo test -p unicorn-cli` pasa, con la vista exacta en los dos idiomas.

## Hecho

Hecho (2026-12-08).

- **Checks:** la vista exacta en los dos idiomas (`plain_view_is_exact_in_both_languages`).
- **Formato:**
  - Total: `~X · Y % de lo que habría recibido`.
  - Por tipo: `tipo: ~X · Y % (N llamadas)`.
  - La función común es `amount`; los nombres de tipo están en `Lang::kind`.
- **Docs:** `cli.md` (Vista) y los README.
