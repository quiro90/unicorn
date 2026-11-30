# 01 Rutas de filtro confiables

**Resultado:** lo que la IA excluye o incluye se aplica de verdad, escriba la ruta como la escriba, y la salida dice qué se aplicó.

- Normalizar cada patrón de `--include`/`--exclude` antes de `OverrideBuilder` (`walk.rs`, `UserFilter::new`):
  - quitar `./` inicial; resolver `../` y rutas absolutas contra la raíz de búsqueda (`--path` o cwd) y dejarlas relativas;
  - una ruta absoluta o `../` que cae fuera de la raíz: error claro (`--exclude fuera de la búsqueda: …`), no se ignora;
  - `\` → `/` en Windows.
- Listas separadas por coma en un mismo valor: `--exclude "*.md,*.txt,archived/"` (también en MCP, que ya acepta lista). Una coma literal en un nombre de archivo se escapa con `\,` (asunción: caso raro; documentarlo).
- Podar directorios excluidos durante el recorrido (`ignore` `filter_entry` o equivalente en `walk`), no solo por archivo. Con índice, aplicar el mismo filtro a la lista de archivos (nuevo si hoy no pasa por `UserFilter`: verificar en `corpus.rs`/`index/read.rs`).
- Línea nueva `FILTER: -*.md -.litespec/archived/ +lib/ (312 archivos fuera)` en compact cuando hay filtros; JSON `filters: {include:[], exclude:[], excluded_files:n, unmatched:[]}` (nuevo, opcional).
- Aviso por patrón que no coincide con ningún archivo: `FILTER: … · sin coincidencias: ./foo/` y en JSON `unmatched`.

## Tareas

- [ ] Normalización de patrones y error fuera de raíz; listas con coma.
- [ ] Poda en el recorrido; mismo filtro con índice.
- [ ] `FILTER:` compact y `filters` JSON; aviso de patrones sin coincidencias.
- [ ] Tests (`walk.rs` y `crates/unicorn-cli/tests/search.rs`): `./dir`, absoluta, `..\\dir` desde un subdirectorio, lista con coma, patrón inexistente → aviso; los patrones que ya funcionaban dan lo mismo que antes.
- [ ] Medir el tiempo de una búsqueda con `--exclude` de un directorio grande antes y después de la poda (corpus de `unicorn-context-eval`).
- [ ] README EN/ES y `.litespec/docs/cli.md`: formas aceptadas y `FILTER`.

## Aceptación

- En el corpus de prueba, `"stamp floats" --exclude X` sin resultados en `.litespec/archived/` para X = `.litespec/archived`, `./.litespec/archived`, la ruta absoluta y `.litespec\archived`.
- `--exclude nada/` → aviso `sin coincidencias`, exit 0.
- Sin filtros, la salida no cambia (sin línea `FILTER`).
