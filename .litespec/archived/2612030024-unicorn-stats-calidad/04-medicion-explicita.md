# 04 Medición explícita en `page.rs` (evaluar)

**Estado:** done (2026-12-03).

**Resultado:** queda decidido, con motivo escrito, si `page.rs` devuelve lo que mostró o lo sigue anotando.

## Situación

- `run/page.rs` llama a `stats::note_page(files, parts, top)` en `lines`, `paths` y `content_words`; `content_plain`, `no_results`, `error` y `direct` no anotan (cuentan 0). La nota va a un `thread_local` (`stats::CALL`) que abre y cierra `stats::measure`.
- El mismo `thread_local` lleva la huella para `strikes` (`current_fingerprint`), así que **no desaparece** aunque se haga el cambio: solo dejaría de llevar `files/parts/top`.
- `run/mod.rs` llama a esas funciones en 6 lugares dentro de un `match` cuyas ramas devuelven `String`.

## Opción explícita

- `page.rs` devuelve `Page { text: String, shown: Shown }` (`Shown { files, parts, top }`, `Default` para las que no anotan) en vez de `String`.
- `run/mod.rs`: el `match` devuelve `Page`; las ramas con `content_plain` o texto armado a mano envuelven con `Page::from(text)`; `execute_in` toma `.text` y `execute_in_measured` pasa `shown` a `measure`.

## Criterio de decisión (fijo)

Se hace solo si se cumplen todas:

1. Las firmas de `page.rs` cambian solo en el tipo de retorno (sin parámetros nuevos).
2. En `run/mod.rs` cada rama cambia a lo sumo en una línea, sin `let (text, shown) = …` repetidos ni ramas nuevas.
3. `execute_in` (sin medir) no cambia por fuera.
4. `measure` deja de leer `files/parts/top` del `thread_local` y la diferencia neta de líneas no es positiva.

Si falla alguna, se deja como está y se anota acá el motivo (por ejemplo: "la rama de contenido sin respuesta arma el texto con un `content_plain` interno y obligaría a desarmar y rearmar un `Page`"). En ese caso, mejora mínima: un comentario en `note_page` y en `measure` que explique el contrato (quién anota, qué pasa si nadie anota) y un test de que una consulta de `content_plain` registra 0 archivos.

## Aceptación

- Decisión y motivo escritos en "Hecho"; salida de búsqueda idéntica (tests de `run::` sin tocar).

## Hecho

- **Decisión: se deja como está.** Falla el criterio 2: el texto no sale de `page.rs` directo a `measure`, pasa por `run_in` → `local` (y `web::execute`, que no usa `page.rs`), todas `Result<String>`. Devolver `Page` obligaría a cambiar esas firmas y a envolver en `Page::from` las ramas de texto tal cual, error, sin resultados y de la web, solo para las estadísticas. Además el `thread_local` no desaparece: los strikes leen de ahí la huella (`current_fingerprint`). Ganancia chica, costo repartido por todo `run/`.
- Mejora mínima: comentario en `stats.rs` que explica el contrato (quién anota, por qué no se devuelve, qué cuenta 0, que fuera de `measure` no hace nada) y "la última anotación gana" en `note_page`.
- Test `run::tests_tools::measuring_counts_what_the_page_showed`: medir no cambia la salida; con `--words` hay archivos, fragmentos, archivo top y huella; `cat` sin palabras cuenta 0/0/0.
