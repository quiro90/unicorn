# 07 · Recall: detalle e índice

Requiere: 02

## Resultado

`unicorn recall` sigue mostrando en detalle hasta `[recall] topics` (3) temas dentro de `[recall] tokens` (600). Los demás temas que coinciden ya no se pierden: van después, uno por línea, con título, fecha y cantidad de notas, para que la IA pida uno con `recall "título"`:

```
-- 77 more topics (unicorn recall "<title>" for one):
  Unicorn area 3 · 2026-12-05 · 1 note
  …
  … 23 more
```

## Acuerdo

- «Dejamos topic 3 la cantidad y damos configuraciones de tamaños»: el número queda como tope del detalle; el tamaño lo dan los tokens.
- Tamaño crudo: la suma de los temas que coinciden, ya armados. Con el techo masivo (`[output] massive_trigger` y `massive_factor`, sobre `recall.tokens`), una pregunta amplia llega hasta 1500 tokens por defecto.
- El espacio extra va al índice, no a más detalle: en una pregunta amplia sirve más ver qué hay.

## Hecho (2026-12-07)

- `search` devuelve todos los temas que pasan el umbral; `recall` muestra el detalle de los primeros y `index` lista el resto dentro del techo. Solo el detalle cuenta como mostrado para el interés.
- `Query` lleva `output` (los multiplicadores de `[output]`).
- Tests: 80 temas que coinciden con «unicorn» dan 3 en detalle, el índice de los otros 77 (los que entran y `… N more`) y entre 700 y 1500 tokens; una pregunta puntual queda en 600 sin índice.

Docs: [memoria.md](../../docs/memoria.md#en-caliente), [cli.md](../../docs/cli.md).
