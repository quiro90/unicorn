# 05 Tests

**Estado:** done (2026-12-03).

**Resultado:** los tests de stats dicen qué prueban, sin condiciones de más ni código repetido, y cubren los huecos baratos.

## Arreglos

- `stats_view`, `text_is_never_cut_and_the_pet_moves_or_hides`: `side` tiene dos condiciones y la primera (`Consultas` y `▀` en la misma línea) está contenida en la segunda (`▀` y alguna letra en la misma línea). Dejar una sola, con nombre (`pet_beside_text`). La cadena de `DONATIONS` con `collect`/`iter` se simplifica a un `chain(DONATIONS.iter().map(…))`.
- Auxiliares compartidos: `strip` (quitar escapes) y `term(width)` una sola vez (paso 01).
- `run/strikes.rs`: los dos tests repiten la preparación del archivo temporal (`temp_dir` + `remove_file` antes y después). Un auxiliar `temp_file(name)` que lo borra al salir (guardia con `Drop`), también usable desde `stats::tests`.
- `stats::tests`: el auxiliar `sample(root, ms, fp, top, out)` con 5 parámetros posicionales se lee mal; usar `Sample { …, ..base() }` o nombres en el sitio de llamada.
- `tests/cli.rs`: `queries_are_counted_and_shown_in_admin_stats` hace mucho; partir en (a) contar sin guardar texto y (b) ver y reiniciar, con un auxiliar `run_in(home, args)` compartido. Mismo fixture.

## Tests nuevos (baratos)

- **Texto exacto** de la vista plana (`Term::plain()`) en es y en para `sample_project`: guarda la salida entera y protege "mismos textos" mejor que los `contains`.
- `stats.rs`: `close_search` con `tries_cur == 0` no cambia nada; `total()` con búsquedas en curso en dos proyectos toma mínimo/máximo contando la actual; `since` = el menor distinto de 0.
- `sections`: con `--all` sale "Proyectos" con una línea por proyecto ordenada por último uso; índice en singular y plural; caché "sin uso todavía".
- `layout`: los links de donación son siempre las 2 últimas líneas (con y sin mascota).
- `pet`: el pestañeo solo cambia los píxeles `#`; la respiración deja las patas (filas ≥ `BREATH_ROWS`) iguales.
- CLI: `admin stats --all` lista los proyectos; `--reset` de un proyecto deja los demás (hoy probado solo en el núcleo, si no está).

## Aceptación

- `cargo test --workspace` (y `--no-default-features`) en verde; ningún test duplica a otro.

## Hecho

- `text_is_never_cut_and_the_pet_moves_or_hides`: una sola condición (`pet_beside_text`), `window.texts().chain(DONATIONS)`, y además: las filas con mascota entran en el ancho y los 2 links son siempre las últimas líneas.
- Nuevos en el CLI: `plain_view_is_exact_in_both_languages` (texto completo es/en), `empty_cache_single_index_run_and_project_list`, `short_project_names`; `pet::tests` (`every_frame_keeps_the_sprite_size_and_known_colors`, `blinking_only_closes_the_eyes`, `breathing_lowers_the_body_and_keeps_the_legs`); `text::tests` (frases por idioma, `phrase()` en un solo idioma, números, `ms`, fechas y anchos con emoji).
- `crate::test_util::TempPath` (núcleo, solo en tests): ruta temporal que se borra al empezar y al salir, también si la prueba falla. Lo usan `strikes::tests` (con `LIMITS` compartido y un solo cierre `r(root, words, t)`) y `stats::tests`.
- `stats::tests`: auxiliar `query(root, fp)` con valores por defecto y `..query()` donde importan los números; nuevos `queries_without_words_are_always_a_new_search`, `closing_a_search_keeps_its_tries` y `totals_merge_projects_and_their_searches_in_progress` (reemplaza a `totals_merge_projects`).
- `tests/cli.rs`: `Home` (carpeta de usuario propia, en español, se borra con `Drop`) y el test largo partido en `queries_are_counted_without_their_text_or_changing_the_output` y `admin_stats_shows_resets_and_lists_projects` (sin datos, vista plana, `--all`, `--reset`). `--reset` de un proyecto que deja los demás ya estaba cubierto en el núcleo (`stats::reset` usa `update_in`); no se duplicó.
