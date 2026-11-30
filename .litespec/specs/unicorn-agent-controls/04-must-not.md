# 04 Términos obligatorios y prohibidos (`--must`/`--not`)

**Resultado:** la IA afina por contenido sin excluir archivos enteros: "tiene que mencionar `isBusy`", "que no sea de `proto`".

- `--must T` (repetible o con coma): el fragmento debe contener T (mismas reglas de coincidencia que COVERAGE: término normalizado, partes de identificadores). `--not T`: se descarta el fragmento que lo contiene.
- Con índice, `--must` también preselecciona archivos por FTS (`prefilter.rs`/`index/read.rs`, `matching`), así baja trabajo; `--not` solo filtra candidatos.
- Se aplica a candidatos, antes de armar el contexto; `FILTER: must isBusy · not proto`.
- Un `--must` que deja la búsqueda vacía → `STATUS: empty` con `FILTER` visible, para que la IA vea que el filtro lo causó.

## Tareas

- [ ] Filtro de candidatos y preselección por FTS con `--must`.
- [ ] CLI y MCP.
- [ ] Tests: `--must` deja solo los fragmentos con el término; `--not` los quita; vacío por filtro muestra `FILTER`.
- [ ] Medir en A: preguntas de flujo y de valor con un `--must` tomado de la primera búsqueda (simula la segunda vuelta del agente).
- [ ] README EN/ES y `cli.md`.

## Aceptación

- Se conserva si en A la segunda búsqueda con `--must` trae la decisiva con menos tokens que la misma consulta sin él.
