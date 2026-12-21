# 04 · Fechas de Excel como fecha

## Resultado

Una celda de xlsx con formato de fecha u hora sale como `2026-12-06`, `2026-12-06 14:30` o `14:30`, no como `46362`.

## Decisiones locales

- `xlsx.rs` lee `xl/styles.xml`: los `numFmts` propios y los `cellXfs` (el atributo `s` de la celda es su índice).
- Es fecha si el formato integrado es 14–22 o 45–47, o si el código propio tiene `d`, `m`, `y`, `h` o `s` fuera de comillas y corchetes (descartando `General` y los colores entre corchetes).
- La serie cuenta desde 1899-12-30, o desde 1904-01-01 si `workbookPr date1904` está activo. La conversión es el algoritmo civil de días a fecha, sin crates.
- Las celdas `t="d"` (ISO) salen tal cual.

## Tareas

- [x] Estilos, detección de fecha y conversión.
- [x] Tests: fecha, fecha con hora, solo hora, 1904, formato numérico que no es fecha.
- [x] Docs: `cli.md` (las fechas ya no salen como número).

## Aceptación y verificación

- `cargo test -p unicorn-core`.
- Resultado (2026-12-06): `date_serials_become_dates`, `date_formats_from_the_styles` y `a_cell_with_a_date_format_is_a_date` pasan. Una fecha anterior al 1 de marzo de 1900 corre un día (el 29 de febrero de 1900 que inventa la serie de Excel); no se corrige.
