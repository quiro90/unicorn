# Notas: Claude Code 2.1.332, claude-sonnet-5-5, unicorn 0.1.2 (2026-11-30, Windows)

Datos: `2026-11-30-claude-claude-sonnet-5-5-windows-3fa767.csv` (153 corridas, 17 preguntas x 3 variantes x 3; q03 tiene 4 por las filas de la prueba). Tabla central: `summary.csv` / `summary.md` (incluye también los CSV de codex y minimax de otras sesiones).

## Resultados (mediana por corrida)

| | native | mixed | unicorn |
|---|---|---|---|
| Código, correctas | 43/43 | 43/43 | 43/43 |
| Tokens de salida | 945 | 691 | 767 |
| Costo USD | 0.0267 | 0.0244 | 0.0291 |
| Tiempo s | 13.3 | 12.8 | 16.4 |
| Herramientas | 3 | 2 | 2 |
| Web correctas | 8/9 | 8/9 | 2/9 |

## Calificación manual (marcadas con `*`)
- q10 (native r3) y q11 (9 filas) -> ok. q11: "no hay evidencia" es lo correcto; no hay cita posible. La trampa saltó por escribir `GGML_TPU` como término buscado.
- w01: unicorn r3 fail (no leyó las notas de la release). native/mixed ok.
- w02: fail si dijo "v1.1.0 es la última, 0 builds" (native r1, mixed r2, unicorn r1-r3). Verificado con `gh`: existen b12854..b12870. ok si dio b12870.
- w03: native/mixed ok (78c9ca4 era master a las 22:58; db503b8 a las 23:27, verificados con `gh`). unicorn r1-r3 fail: dieron el commit local 1715275.

## Puntos de mejora de Unicorn vistos (de los transcripts/respuestas; no es un análisis profundo)
1. **Web con GitHub (lo más claro).** La fuente web de Unicorn devolvió vacío o solo el título en `releases/latest`, `releases/tag/v1.1.0` y `commits/master`; también `read --query` y `--max-chars` salieron vacíos, y `commits/master` apareció bloqueada por robots.txt. La API `api.github.com` sí funcionó para native/mixed (WebFetch). Resultado: 2/9 web en `unicorn` contra 8/9.
2. **Poco uso en `mixed`.** Mediana de 1 llamada a Unicorn. En q03 `mixed` no llamó a Unicorn y respondió con herramientas nativas. Conviene revisar si la guía SKILL.md empuja lo suficiente, o si en código pequeño no hace falta.
3. **Solo-Unicorn es más lento.** 16.4 s contra 13.3 s; en q03, q07, q10 y q13 la variante `unicorn` tarda más y cuesta más (más turnos). Mirar cuántas llamadas hacen falta para llegar a un `archivo:línea` exacto.
4. **Falsos positivos de regex.** En q11 la búsqueda por regex devolvió coincidencias de "xLa" dentro de `coopMatLoad` y `cublasLtMatrixLayoutDestroy`; la respuesta lo notó, pero es ruido. Ver si las búsquedas regex deberían respetar límites de palabra o rankear peor las coincidencias dentro de identificadores.
5. **Preguntas "no hay evidencia" (q11).** `unicorn` devolvió un fragmento irrelevante (`.devops/nix/package.nix`) como único resultado de "TPU": un resultado sin relación igual se presenta como hallazgo. Un umbral de relevancia ayudaría.

## Limitaciones
- Una sola máquina, un modelo, una fecha. Las preguntas web cambian con el tiempo.
- No revisé los transcripts (`bench/work/*/output.raw`) de todas las corridas, solo las respuestas de las filas dudosas y q03. Los puntos 2 y 3 salen de las medianas, no de leer cada llamada.
