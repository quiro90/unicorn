# 02 Selección por puntos

Estado: done · Requiere: 01

## Resultado

`recall` elige puntos entre todos los temas, los agrupa para mostrarlos y resume lo que quedó afuera.

## Configuración

`config::Recall { points, extracts }` reemplaza a `{ topics, tokens }`:

| Clave | Defecto | Rango |
|---|---|---|
| `recall.points` | 16 | 1 a 40 |
| `recall.extracts` | 8 | 0 a 20 (0 = sin lista secundaria) |

Tocar `config/mod.rs`, `layer.rs`, `catalog.rs` y sus tests.

## Selección

1. **Candidatos:** las líneas del período, puntuadas como hoy con `Scorer`.
   - Título exacto (ver abajo): todas las líneas del tema, sin mínimo.
   - Resto: las que llegan al mínimo de hoy, con el bono de título incluido. Es lo que se calibró.
   - Sin consulta: todas, ordenadas por fecha.
2. **Orden:** proyecto actual primero; después, puntaje **sin el bono de título**. A igual puntaje, la más nueva.
   - El bono (0,2) se suma a todas las líneas de un tema. Entre temas servía; en una lista única de puntos, un tema largo con una palabra en el título llenaría los 16 lugares.
   - Para ordenar, `Scorer` da 0,7 · similitud + 0,3 · palabras de toda la consulta. Las que están solo en el título valen la mitad, como las que están solo en los tags.
3. **Principales:** las primeras `points`.
4. **Agrupado:** por tema, en el orden de su mejor punto. Dentro del tema, por fecha, de la más nueva a la más vieja.
5. **Secundarios:** los temas con candidatos y sin ningún punto a la vista, en el mismo orden, hasta `extracts`. Los demás se cuentan en `… N more topics`.

**Título exacto:** si las palabras de la consulta y las del título son las mismas, no solo un subconjunto, ese tema ocupa los principales con sus `POINTS_PER_TITLE` (25) puntos más nuevos. Si hay varios temas con ese título, se reparten los 25 por fecha. El resto de las coincidencias va a secundarios.

## Formato

- **Encabezado:** `topic: TÍTULO · N points · DESDE..HASTA[ · project: RAÍZ]`. N y las fechas son de todos los puntos del tema en el período. Un solo día se escribe una vez; sin fechas, `unknown date`. Los tags salen del encabezado.
- **Puntos:** como hoy (`  hint (fecha): texto`, con `(unverified)`), completos. `  … N more` si quedan otros.
- **Secundarios:** `  TÍTULO · N points · DESDE..HASTA[ · project: RAÍZ] · "extracto"`. El extracto son hasta `EXTRACT_WORDS` (16) palabras del mejor punto, alrededor de la primera que coincide con la consulta. Si coincidió solo por significado, las primeras 16. Lleva `…` donde se cortó.
- **Tags:** `-- related tags: a, b, c`. Salen de los temas mostrados, principales y secundarios:
  - iguales una vez plegados cuentan como uno; primero los que están en más temas, después por el orden de los temas;
  - se descartan los de más de 4 palabras y los que no aportan ninguna palabra nueva frente a la consulta y los títulos a la vista;
  - hasta `MAX_TAGS_SHOWN` (5). Sin ninguno útil, la línea no sale.

## Interés

`log_shown` anota solo los temas con puntos completos a la vista. Un extracto no cuenta: si contara, cualquier mención de paso protegería al tema de `topics::cleanup`.

## Limpieza

Eliminar `TOP`, `MAX_TOKENS`, `MIN_TOPIC_TOKENS`, `HEADER_TAGS`, `LINES_PER_TOPIC`, `LINES_PER_TITLE_TOPIC`, `Pick`, `clip` y el `index` por tokens. `HERE_TOKENS` queda solo para `topics_here`. Conviene separar la selección y el formato en módulos propios: `recall.rs` ya es grande.

## Tests

- Con 4 puntos que responden, salen 4; con 30, salen 16 y el resto se cuenta.
- Un tema puede aportar más de 5 puntos si son los mejores.
- Un punto largo sale completo.
- Los puntos de un tema salen juntos y por fecha; los temas, por su mejor punto.
- El proyecto actual va primero, en principales y secundarios.
- El título exacto va primero con hasta 25 puntos; un título que solo contiene la palabra compite por puntaje.
- «instalador descarga» con un tema «instalador» de 30 puntos que no hablan de descargas: no ocupa los lugares de los puntos de otros temas que sí.
- El extracto contiene la palabra que coincidió aunque esté al final del punto.
- Un tema mostrado solo como extracto no suma interés.
- Un tema con puntos a la vista no se repite en secundarios; `extracts = 0` quita la lista.
- Tags: sin repetidos, sin los de la consulta ni los títulos, sin los largos, y sin línea si no queda ninguno.
- Solo por fecha: los puntos más nuevos del período.
- Siguen en verde los de líneas combinadas, sin resultado, período y línea de inicio.

## Aceptación

- La respuesta no depende de ningún presupuesto de tokens.
- `unicorn settings --check` rechaza `recall.topics` y `recall.tokens`.
