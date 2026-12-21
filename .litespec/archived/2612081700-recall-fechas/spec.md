# Recall · filtro por fecha con `--since` y `--until`

Estado del cambio: **done** (2026-12-08). Aplicado el 2026-12-08 («Sí, aplicalo»). Archivo autorizado el 2026-12-08 («archiva los spec…»). Propuesta pedida por el usuario el 2026-12-08 («saquemos between y pongamos flags que ya conozcan muy bien… hay que mencionarlo aunque sea mínimamente en la SKILL»).

## Objetivo

Que la IA acote `unicorn recall` a un período con los flags que ya conoce de `git log`: `--since` y `--until`. Además, que pueda preguntar «qué se trabajó» en un período sin dar un tema: `unicorn recall --since 2d`.

Fuera de alcance:
- Sacar fechas del texto de la consulta («ayer», «last week»): es frágil y depende del idioma.
- `--between`: obliga a dar las dos puntas, y lo más común es «desde X».
- Filtrar la línea de inicio del hook.

## Diagnóstico

| Dónde | Hoy |
|---|---|
| `recall.rs` (CLI) | `query` es obligatoria; no hay flags de fecha |
| `memory/sessions/recall.rs` | `Query` no tiene período; la fecha solo ordena las líneas dentro de un tema |
| `notes.at` | Cada línea tiene la fecha de su nota: texto ISO 8601 en UTC (`2026-12-04T13:05:00Z`), o vacío si el historial no la traía |
| Salida | `render` e `index` muestran la fecha en UTC (`2026-12-04`) |
| `SKILL.md` | `Past sessions: unicorn recall "topic" (a hint: verify)` |

## Decisiones

| Tema | Decisión |
|---|---|
| Flags | `--since` y `--until`, cada uno opcional y combinables. Nombres de `git log`. |
| Formatos | Fecha `YYYY-MM-DD`, o relativo `Nh`, `Nd`, `Nw` (horas, días, semanas hacia atrás desde ahora). Lo relativo evita que la IA calcule fechas. |
| Límites | `--since` incluye desde el inicio del día; `--until` incluye el día completo. `--since 2026-12-01 --until 2026-12-01` es ese día. Relativo: el instante exacto (`now − N`). |
| Zona horaria | **UTC**, igual que las fechas que ya guarda la base y que muestra la salida: la IA compara con lo que ve. Sin crate de zonas horarias (la hora local en `std` no existe sin dependencias). |
| Qué se filtra | Las **líneas**, por la fecha de su nota. Un tema entra si le queda alguna línea en la ventana, y su puntaje sale solo de esas. Las notas sin fecha quedan afuera cuando hay filtro. |
| Con consulta | Igual que hoy (umbral 0,35, presupuesto, índice), sobre las líneas de la ventana. |
| Sin consulta | Requiere `--since` o `--until`. Los temas con líneas en la ventana, del más reciente al más viejo; en detalle hasta `[recall] topics`, cada uno con sus líneas de la ventana (las más nuevas primero, hasta 5), y el resto en el índice. |
| `(replaced)` | Con `--history`, igual que hoy: se muestran si caen en la ventana. |
| Errores | Formato inválido o `--since` posterior a `--until`: mensaje en inglés con el formato esperado (`expected YYYY-MM-DD or Nh/Nd/Nw, e.g. 3d`). |
| Nada en la ventana | `no session notes between <desde> and <hasta>` en lugar de la respuesta vacía. |
| Interés | Lo mostrado cuenta como «mostrado», igual que hoy. |
| Skill | Una línea mínima; el test de menos de 450 tokens sigue valiendo. |

## Pasos

| Paso | Qué | Estado |
|---|---|---|
| [01](01-core.md) | Período en `Query` y filtro de líneas en el núcleo; modo sin consulta | done |
| [02](02-cli.md) | Flags `--since` y `--until`, parseo de fechas y consulta opcional (el parseo, en el núcleo: ver el desvío) | done |
| [03](03-skill-docs.md) | `SKILL.md`, `memoria.md` y los README (`cli.md` no lista los flags de `recall`) | done |

## Ajuste del 2026-12-08, después de archivar

Pedido por el usuario («que sean fecha y dentro de esa fecha buscar contenido, sin tanta precisión de hora… si ves punto de mejora hazlo»):

- **Días enteros.** El período es de días UTC, los dos incluidos. Se quitó `Nh`; `Nd` y `Nw` dan un día (`0d` es hoy), no un instante. `Query.since` y `Query.until` son días (`i64`), y el SQL compara `notes.at` contra `AAAA-MM-DD`. `--since` y `--until` pueden ser el mismo día.
- **Calendario único.** El cálculo de Hinnant estaba copiado en cinco lugares: `xlsx.rs`, `index/status.rs`, `stats_view/text.rs` de la CLI, `agents::iso_from_millis` (que usaba la de `xlsx`) y el de este spec. Ahora está una sola vez en `unicorn-core/src/calendar.rs`, con `date`, `clock`, `day_of`, `parse_date` y `parse_day`, y sus tests.
- **Flags solo en la CLI.** `recall::period` salió del núcleo. La CLI lee los días y escribe los errores con el nombre del flag, por ejemplo `invalid --since "ayer": expected YYYY-MM-DD or Nd/Nw, e.g. 3d`. Tiene su test.
- **Búsqueda por tema y por fecha separadas.** `search` elige entre `by_relevance` y `by_date`; ya no hay un puntaje ficticio para el modo sin tema.
