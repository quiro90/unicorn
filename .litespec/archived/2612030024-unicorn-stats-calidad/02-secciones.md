# 02 `sections()` como tabla

**Estado:** done (2026-12-03).

**Resultado:** cada sección se lee en pocas líneas; agregar una es sumar una entrada.

## Contrato

- Hoy `sections()` (~170 líneas) arma cada sección a mano: `section(t(..), vec![line(Style::Metric, format!(..))])` repetido 8 veces.
- Propuesta: una tabla `const SECTIONS: [(&str, &str, fn(&Project, Lang) -> Vec<Line>); N]` (título es, título en, métricas), o funciones `fn queries(p, lang) -> Vec<Line>` llamadas en orden; la de "Proyectos" sigue aparte porque depende de la lista de `--all`.
- Auxiliares para lo repetido:
  - `metric(text)` y `note(text)` en lugar de `line(Style::Metric, …)` / `line(Style::Note, …)`.
  - `Lang::avg(total, n)` o similar para los promedios por consulta (`x as f64 / q`), que hoy se repiten.
  - `t` devuelve `&'static str` donde alcanza, sin `to_owned()` en cada llamada.
- Mismos textos, mismo orden, mismas líneas en blanco entre secciones. Las frases y los textos de `run` (reset, sin datos, error de lectura) no cambian.

## Tareas

- [x] Tabla o funciones por sección, con auxiliares.
- [x] Cabecera (3 líneas) en su propia función; `layout` sigue recibiendo cabecera + secciones como hoy (o se pasa como estructura `{ head, body }` si simplifica el `split_at(3)`).

## Aceptación

- Foto del paso 00 idéntica en es y en, también con `--all`.

## Hecho

- `sections::window` devuelve `Window { head, body }` (la cabecera ya no se separa con `split_at(3)` en `layout`).
- Tabla `SECTIONS: [(es, en, fn(&Project, Lang) -> Vec<Line>); 7]` con una función por sección (`queries`, `time`, `per_query`, `tokens_out`, `tokens_avoided`, `cache`, `index`); "Proyectos" aparte (`projects`), solo con `--all`.
- Auxiliares: `metric`, `note`, `per_q` (promedio por consulta). `run` usa `say(es, en)` para los mensajes de una línea.
- `sections()` pasó de ~170 líneas a ~150 repartidas en funciones de 5–20 líneas cada una.
