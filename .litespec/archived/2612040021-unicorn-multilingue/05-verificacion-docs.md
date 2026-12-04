# 05 Verificación y docs

**Estado:** done (2026-12-04).

**Resultado:** el cambio queda medido contra la línea de base y documentado.

## Tareas

- [x] Verificación completa del proyecto (`cargo fmt`, `clippy`, `test`).
- [x] Corrida final de `bench/multilingue` y `bench/blink` contra la base; anotar los idiomas que siguen flojos y por qué.
- [x] Revisar que no quede código experimental, dependencias sin uso ni flags de variantes (`cargo tree`, búsqueda de los nombres de las variantes).
- [x] Comparar con la base en `bench-dev/multilingue.md`: tamaño del binario, tiempo de indexado, `bench/blink` sin retroceso y tiempo de una consulta típica.
- [x] `busqueda.md`: tokens por escritura, normalización, oraciones, idioma del documento y raíces. Agregar la entrada en `index.md`.
- [x] Revisar si la skill o `cli.md` mencionan algo que cambió (en principio no).

## Aceptación

- Todo lo de "Aceptación general" del spec, con los números anotados.

## Evidencia

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` (limpio) y `cargo test --workspace` (18 + 7 + 304 + 17 ok), más el test `words_without_spaces_are_split_into_the_pattern`, agregado después (`run::tests` 11 ok, `clippy -p unicorn-core` limpio). El instalador no cambió y no se corrió `go test`.
- `bench/multilingue --label final` contra la base: 39/27/35 → **51/37/46**. Páginas con los mismos hechos y más cortas en ja, zh, th, ar, de y ru; hi +46 caracteres. `bench/blink --label multilingue-final` igual que la base (c01–c06, p01–p04, w01–w04).
- Limpieza: sin `UNICORN_SEG`, `UNICORN_STEM`, `UNICORN_STOPX` ni `UNICORN_ABL` en `crates/`. `cargo tree --depth 1` muestra solo `icu_segmenter`, `unicode-normalization-alignments` y `unicode_categories` como dependencias nuevas; `whatlang` no entró. La skill y el instalador no cambian.
- Los totales del spec quedan en 51/37/46 (la última suma son las stopwords del paso 04).

Docs: busqueda.md (escrituras sin espacios con ICU4X, stopwords de 11 idiomas, `fold` en cualquier escritura, lo descartado con su motivo; esquema 6), cli.md (`--words` sin patrón segmenta las escrituras sin espacios), bench-dev/multilingue.md (todas las mediciones), index.md (punto 24).
