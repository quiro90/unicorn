# 01 Rutas de filtro confiables

**Estado:** done (2026-11-30).

**Resultado:** lo que la IA excluye o incluye se aplica de verdad, escriba la ruta como la escriba, y la salida dice qué se aplicó.

- Mismo tratamiento para `map` (`MapArgs`, `main.rs`), que comparte `--include`/`--exclude`.
- Normalizar cada patrón de `--include`/`--exclude` antes de `OverrideBuilder` (`walk.rs`, `UserFilter::new`):
  - quitar `./` inicial; resolver `../` y rutas absolutas contra la raíz de búsqueda (`--path` o cwd) y dejarlas relativas;
  - una ruta absoluta o `../` que cae fuera de la raíz: error claro (`--exclude fuera de la búsqueda: …`), no se ignora;
  - `\` → `/` en Windows.
- Listas separadas por coma en un mismo valor: `--exclude "*.md,*.txt,archived/"` (también en MCP, que ya acepta lista). Una coma literal en un nombre de archivo se escapa con `\,` (asunción: caso raro; documentarlo).
- Podar directorios excluidos durante el recorrido (`ignore` `filter_entry` o equivalente en `walk`), no solo por archivo. Con índice ya se aplica el mismo filtro: `Corpus::open` siempre llama a `walk` (`corpus.rs:76`), verificado el 2026-11-30. Basta con la poda.
- Línea nueva `FILTER: -*.md -.litespec/archived/ +lib/ (312 archivos fuera)` en compact cuando hay filtros; JSON `filters: {include:[], exclude:[], excluded_files:n, unmatched:[]}` (nuevo, opcional).
- Aviso por patrón que no coincide con ningún archivo: `FILTER: … · sin coincidencias: ./foo/` y en JSON `unmatched`.

## Tareas

- [x] Normalización de patrones y error fuera de raíz; listas con coma.
- [x] Poda en el recorrido; mismo filtro con índice.
- [x] `FILTER:` compact y `filters` JSON; aviso de patrones sin coincidencias.
- [x] Tests (`walk.rs` y `crates/unicorn-cli/tests/search.rs`): `./dir`, absoluta, `..\\dir` desde un subdirectorio, lista con coma, patrón inexistente → aviso; los patrones que ya funcionaban dan lo mismo que antes.
- [x] A-rutas y A-tiempo del paso 00 con el binario nuevo, comparados con la base.
- [x] README EN/ES y `.litespec/docs/cli.md`: formas aceptadas y `FILTER`.

## Aceptación

- En el corpus de prueba, `"stamp floats" --exclude X` sin resultados en `.litespec/archived/` para X = `.litespec/archived`, `./.litespec/archived`, la ruta absoluta y `.litespec\archived`.
- `--exclude nada/` → aviso `sin coincidencias`, exit 0.
- Sin filtros, la salida no cambia (sin línea `FILTER`).

## Implementado

- `walk.rs`: `split_list` (comas, `\,`), `normalize_pattern` (`\`→`/` en Windows; `./`, `../` y absolutas contra el cwd, ancladas a la raíz como `/x`; fuera de toda `--path` → error `--exclude fuera de la búsqueda`), `UserFilter` sobre `Gitignore` (no `Override`) para saber qué patrón coincidió, poda de directorios en `scan_root`, `walk_filtered` → `Filters`.
- Salida en inglés como el resto de la cabecera (cambio frente al texto del paso): `FILTER: -/.litespec/archived (0 files, 1 dirs out) · no match: nada/`. JSON `filters: {include, exclude, excluded_files, excluded_dirs, unmatched}` (patrones normalizados; `unmatched` como se escribieron). Los archivos de directorios podados no se cuentan (sería recorrerlos).
- `map` y el índice pasan por el mismo `walk`.

## Verificación

- Tests: `walk.rs::filter_tests` (2) y en `crates/unicorn-cli/tests/search.rs` 6 nuevos (formas de ruta con `./`, absoluta y `.\`; `../src` desde `lib/`; lista con coma; sin coincidencias; fuera de la raíz → error; sin filtros no hay `FILTER` ni `filters`). fmt, clippy (también `--no-default-features`) y `cargo test --workspace` en verde.
- A (binario `s01`): A-base sin filtros **idéntica** a la base. A-rutas: las 4 formas excluyen (0 fragmentos en `.litespec/archived`), `nada/` avisa. A-controles: solo cambian las filas con `--exclude "*.md"` porque `FILTER` ocupa presupuesto (~10 tokens): q05 natural pasa de ~1494 a ~956 tokens con la decisiva visible; q07 code, de absent a ref.
- A-tiempo intercalado (mediana de 7): sin cambios sin filtros (426/421 ms); Git con `--exclude usr/ --exclude mingw64/share/` 305 → 279 ms. La poda ahorra poco porque antes los excluidos ya no se leían.

Docs: cli.md (Filtros: formas de ruta, listas, `Gitignore`, poda, `FILTER`/`filters`); README EN/ES (tabla de flags).
