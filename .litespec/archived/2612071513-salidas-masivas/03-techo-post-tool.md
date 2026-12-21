# 03 · Techo masivo en el post-tool

Requiere: 01, 02

## Resultado

`after::reduce` usa `massive_budget` en vez de `total_tokens` fijo, en los tres casos: coincidencias, rutas con tema y rutas agrupadas.

## Decisiones locales

- **Techo, no meta:** primero se saca el ruido y lo repetido; si lo que queda entra en la base, se entrega eso.
- Agrupado por carpeta (sin tema): el espacio extra va a más carpetas y más ejemplos por carpeta, no a más texto por línea.
- Coincidencias y rutas con tema: el espacio extra va a más resultados en el mismo orden de relevancia.
- Se mantiene la regla de ahorrar al menos un tercio.

## Tareas

- [ ] Pasar el presupuesto calculado a `hits_page`, `paths_page` y `grouped`.
- [ ] Tests: ~20k tokens de rutas relevantes (entrega más de la base y como mucho el techo); 3k (igual que hoy); enorme de puro ruido (menos que la base); listado sin tema (más carpetas que con la base).

## Aceptación

- `cargo test -p unicorn-core after` pasa.

Docs: pendiente (paso 06).
