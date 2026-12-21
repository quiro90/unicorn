# 04 Términos obligatorios y prohibidos (`--must`/`--not`)

**Estado:** done (2026-11-30).

**Resultado:** la IA afina por contenido sin excluir archivos enteros: "tiene que mencionar `isBusy`", "que no sea de `proto`".

- `--must T` (repetible o con coma): el fragmento debe contener T (mismas reglas de coincidencia que COVERAGE: término normalizado, partes de identificadores). `--not T`: se descarta el fragmento que lo contiene.
- Con índice, `--must` también preselecciona archivos por FTS (`prefilter.rs`/`index/read.rs`, `matching`), así baja trabajo; `--not` solo filtra candidatos.
- Se aplica a candidatos, antes de armar el contexto; `FILTER: must isBusy · not proto`.
- Un `--must` que deja la búsqueda vacía → `STATUS: empty` con `FILTER` visible, para que la IA vea que el filtro lo causó.

## Tareas

- [x] Filtro de candidatos y preselección por FTS con `--must`.
- [x] CLI y MCP.
- [x] Tests: `--must` deja solo los fragmentos con el término; `--not` los quita; vacío por filtro muestra `FILTER`.
- [x] Medir en A: preguntas de flujo y de valor con un `--must` tomado de la primera búsqueda (simula la segunda vuelta del agente).
- [x] README EN/ES y `cli.md`.

## Aceptación

- Se conserva si en A la segunda búsqueda con `--must` trae la decisiva con menos tokens que la misma consulta sin él.

## Implementado

- `scope.rs::Terms` (coma = lista; espacios = todas las palabras). Compara con `Fields::content_slices` (nombre, firma, doc, cuerpo; sin ruta), sin `_` al borde. Filtro duro en `retrieve.rs::apply_scope`, antes del ranking.
- `--must` preselecciona: `Prefilter::require_all` (AND en cada grupo FTS; quita los stems para que la preselección no deje pasar archivos sin el término) y `Terms::maybe_all_in` por subcadena antes de fragmentar, sin índice.
- CLI `--must`/`--not`, MCP `must`/`not`. `FILTER: must: isBusy · not: proto`; JSON `filters.must`/`filters.not`. `Command::Search` pasa a `Box<SearchArgs>` (clippy `large_enum_variant`).

## Verificación

- `prefilter.rs::must_terms_are_required_in_every_group`; `search.rs`: `--must isBusy` deja solo `save.dart`, `--not proto` quita `proto.dart`, un `--must` sin coincidencias da `STATUS: empty` con `FILTER`. Suite completa, fmt, clippy (también `--no-default-features`) en verde; A-base sin flags idéntica.
- A-controles (`s04`), con el término fijado antes de implementar, frente a la misma consulta sin él:
  - q02 `isBusy`: natural absent×3 ~1492 → ref|ref|absent ~265; code visible ~308 → visible ~240.
  - q09 `maxFps`: natural visible ~1493 → visible ~318; code absent ~1477 → visible ~1497.
  - q03 `120`: sin cambios (absent).
  - q04 `ffi`: code visible|absent ~788 → absent|absent ~276. **Pérdida:** el fragmento decisivo (`paintStamps`, engine.dart:2427) no contiene "ffi", que está en los `import`. `--must` es duro: el término tiene que estar en el fragmento buscado.
  - `--not slider` (q05): sin cambios.
- **Decisión:** `--must` se conserva (gana en 2 de 4 y la pérdida se explica por el término elegido; la guía tiene que decir "un nombre que esté en el código buscado"). `--not`: sin evidencia de mejora; se habla con el usuario en el paso 08.

Docs: cli.md (`--must`/`--not`, preselección); README EN/ES.
