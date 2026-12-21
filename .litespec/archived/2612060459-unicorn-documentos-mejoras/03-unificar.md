# 03 · Una sola forma de recorrer un comprimido y de leer una entrada de zip

## Resultado

Sin cambios visibles: menos código repetido.

## Decisiones locales

- `archive::Listing::under(prefix)` (entradas bajo una ruta interna), `has_file(name)` y `has(name)` (archivo o carpeta), todos nuevos. Los usan:
  - `tree`;
  - `walk.rs::expand`;
  - `builtin/search.rs::archive_files`;
  - `content::exists` e `is_file`.
- `archive::zip_entry(zip, name, max)` (nuevo, `pub(crate)`): busca la entrada, rechaza las cifradas y las de proporción sospechosa, y lee con tope. Lo usan `archive::read_zip` y `office::Package::part`; los dos guardan su propio tope (20 MB y 64 MB).

## Tareas

- [x] `Listing::under`, `has` y `has_file`, y los cuatro usos (`archive_files` toma las entradas de `under` directamente; `archive_visits` sigue con `tree`, que ya usa `under`).
- [x] `zip_entry` compartido. El documento de Office ahora también rechaza partes cifradas o con proporción sospechosa; el motivo sale como `parte: motivo`.
- [x] Tests: los de `content::archive`, `content::office` y `run::tests_tools` siguen pasando; un test de `under`/`has`.

## Aceptación y verificación

- `cargo test -p unicorn-core`, clippy.
- Resultado (2026-12-06): `cargo test -p unicorn-core`, 433 pasan; `under`/`has`/`has_file` en `paths_split_and_trees_have_folders`.
