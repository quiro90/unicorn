# Conclusión y observaciones: Claude Opus 5.5 (claude-opus-5-5)

Corrida: Claude Code 2.1.332, unicorn 0.1.2, corpus llama.cpp 1715275 (v1.1.0), Windows, 2026-11-30.
153 corridas: 17 preguntas x 3 variantes (native, mixed, unicorn) x 3 corridas.
Datos: `2026-12-01-claude-claude-opus-5-5-windows-3fa767.csv` e informe `.md` del mismo nombre. Los transcripts están en `bench/work/*claude-opus-5-5*`.
La corrida se cortó una vez en la 48/153 (el proceso de fondo murió con exit 127; no fue un CORTE del kit) y se reanudó sobre el mismo CSV.

Las explicaciones sobre la elección de herramientas son hipótesis basadas en los transcripts.

## 1. Resumen en una línea

Con Opus, Unicorn **no cambia la tasa de acierto** (es prácticamente 100 % en las tres variantes, una vez corregidos los falsos negativos del corrector) y **no ahorra plata**: la variante solo-Unicorn cuesta un 45 % más en código y el doble en web. Ahorra algo en las preguntas de "buscar un valor o un archivo puntual" y pierde en las de "seguir un flujo".

## 2. Números (medianas por corrida, preguntas de código)

| | native | mixed | unicorn |
|---|---|---|---|
| Correctas según el corrector | 38/39 | 36/41 | 35/38 |
| Correctas tras revisar los transcripts (ver §3) | 42/42 | 42/42 | 42/42 |
| Tokens de salida | 1123 | 1002 | 1025 |
| Tokens escritos a caché (cache_creation) | 3518 | 4439 | 7109 |
| Tokens leídos de caché | 33238 | 36559 | 29614 |
| Costo USD | 0.0573 | 0.0607 | 0.0833 |
| Tiempo s | 15.2 | 14.8 | 17.0 |
| Llamadas a herramientas / a Unicorn | 3 / 0 | 3 / 0 | 3 / 3 |

Web (w01-w03): la revisión dio 9/9 para native, 9/9 para mixed y 7/9 para unicorn (w03 unicorn r1 y r3 fallan). Unicorn cuesta 0.125 USD contra 0.064 y tarda 39.6 s contra 20.8.

## 3. ¿Hubo muchas respuestas incorrectas? No: casi todo lo que el corrector marcó son falsos negativos

Se revisaron todas las filas que no salieron `ok`.

- **q04 (9 filas parciales, 3/4 hechos). Es un bug del corrector.** Las 9 respuestas dan los cuatro valores bien y citan `common/common.h:237-243`. Escriben la temperatura como `0.80f`, que es como aparece en el código, y la regex `\b0\.80?\b` no la reconoce: entre `0` y `f` no hay límite de palabra. Por eso la tabla dice que native "gana" en q04 y mixed/unicorn "pierden" 0/3. Esa diferencia no existe. Arreglo sugerido: `re:\b0\.80?f?\b` o `re:0\.80?(?![0-9])`.
- **q11 (8 filas en review o parciales). La trampa salta con la respuesta correcta.** Las respuestas indican que no hay evidencia de un backend TPU. La trampa `GGML_TPU` se dispara cuando la respuesta enumera los términos que se buscaron, como `GGML_*TPU`, XLA o Edge TPU. Las filas parciales se marcaron por falta de cita. La validación podría limitarse a afirmaciones como "se activa con `GGML_TPU`".
- **q10 unicorn r2 (review). Mismo patrón.** La respuesta es correcta (`GGML_NATIVE`) y menciona `LLAMA_NATIVE` *como opción deprecada*. La trampa no distingue entre mencionar algo y recomendarlo.
- **w03 (review en las 9).** native y mixed dan `1f1e6cb` (2026-11-30 23:50 UTC), sacado de la API de GitHub; es el commit de master del momento de la consulta, no el del momento en que se fijó la pregunta. unicorn r2 llegó al mismo commit. **unicorn r1** dio `2924a0e`, el commit del pre-release b12864, porque no pudo leer master. **unicorn r3** se rindió con "no hay evidencia". Estos dos son los únicos fallos reales de toda la corrida, y los dos son de la fuente web de Unicorn (§6).
- **w01 y w02:** `ok~` por consenso.

> **Actualización (2026-11-30).** Se corrigieron q04, q10 y q11 en `questions.json` y se recalificaron los resultados. El informe de código registra 40/42 para native, 39/42 para mixed y 41/42 para unicorn. Las respuestas parciales que quedan corresponden a q11, por falta de cita. La trampa de w03 (`1715275`) ahora se activa solo cuando la respuesta no da otro SHA. La corrida r2 pasa a `ok~` por consenso. r1 y r3 siguen en revisión por falta de consenso, con fallos en la variante unicorn.

**Conclusión: en código, Opus acierta todo en las tres variantes.** El benchmark no tiene margen para mostrar una mejora en acierto con este modelo. La diferencia que importa en modelos grandes está en el costo y el tiempo, no en la exactitud.

## 4. ¿Por qué se usó poco Unicorn en mixed?

En mixed se usó Unicorn en **10 de 51 corridas** (q06, q07 x2, q08 x2, q11 x3, w01 x2), casi siempre solo en **la primera llamada**. En q11 mixed r2, por ejemplo, a `unicorn search "TPU"` le siguió `grep -rn`. En las preguntas fáciles (q01-q04, q09, q10, q12-q14) no se usó.

Posibles motivos

1. **Las herramientas nativas son el camino por defecto.** Claude Code trae Grep, Glob y Read como herramientas propias. Unicorn se presenta mediante una guía en el prompt y un comando de Bash.
2. **Las preguntas eran acotadas.** En native se resolvieron en 2-3 llamadas, con `Grep` para encontrar el identificador y `Read` para leer unas 40 líneas.
3. **Verificación de citas.** Incluso cuando la búsqueda empezó con Unicorn, se usó `grep -n` para confirmar la línea exacta que pedía el prompt.
4. **Unicorn ayudó a encontrar el archivo inicial** en las preguntas conceptuales q07 y q08.

## 5. ¿Por qué se repitieron tantas llamadas en la variante unicorn?

En la variante unicorn hubo entre 1 y 14 llamadas a Unicorn por corrida. Muchas se encadenaron en una sola llamada Bash, por eso `unicorn_calls` supera a `tool_calls`.

- **Preguntas de valor o archivo (q04, q10, q12-q14): 1-3 llamadas.** Aquí Unicorn es lo mejor de la corrida. En q04 bastó **una sola llamada** con los cuatro valores; en q14 (archivo grande), una llamada en 12.5 s contra 14.9 en native.
- **Preguntas de flujo y concepto (q05-q09, q11): 5-12 llamadas, 10-28 mil caracteres devueltos.** El patrón típico, en q06 r3: `search` semántico → `read` de un rango → `search --regex` para confirmar la línea exacta → otro `read` → otro regex buscando el uso desde otra capa. Repito porque:
  1. **Verificación de la línea exacta.** Después de ubicar el archivo con el fragmento semántico, se usó `--regex` para confirmar la línea.
  2. **Navegación por referencias.** Para seguir la cadena de llamadas se repitió `search --regex "X\("`.
  3. **Presupuestos grandes.** Se usó `--max-chars 4000-8000`, lo que aumentó el contexto devuelto.
- En las preguntas de código se repitieron búsquedas para verificar líneas y seguir referencias.
- **Web: 8-14 llamadas.** Hubo reintentos por fallos (§6).

## 6. Por qué Unicorn cuesta más con Opus (el punto más importante)

Los tokens de salida bajan un 9 % y el costo sube un 45 %. La variante unicorn escribe 7.1 mil tokens en caché por corrida, frente a 3.5 mil en native. Los resultados de Unicorn incluyen contexto y varios candidatos, con presupuestos de 4-8 mil caracteres en estas corridas. Además, la guía `SKILL.md` suma unos 3.7 mil caracteres a cada prompt de mixed y unicorn.

Es decir: **Unicorn ahorra pasos de razonamiento, pero no ahorra lectura**. Un modelo grande ya sabe acotar con grep, así que lo que Unicorn le da (ranking y contexto) es en buena parte redundante y se paga como entrada.

**Web:** la fuente web de Unicorn no pudo leer `api.github.com/.../commits/master` (vino vacío) ni `github.com/.../commits/master` (bloqueado por robots.txt). WebFetch nativo sí lee la API. Eso explica los dos únicos fallos reales y el doble de llamadas. Sonnet vio exactamente lo mismo.

## 7. Sobre la hipótesis: "si el modelo grande lo usara más, le ahorraría mucho"

Con Opus, la variante unicorn mantuvo la tasa de acierto y aumentó el costo.

- **Un modelo grande no necesita la ayuda que Unicorn da** (encontrar el lugar correcto) en un repo como este con preguntas acotadas. Su grep ya es preciso. El ahorro de Unicorn está en *evitar vagar*, y Opus vaga poco.
- **El ahorro potencial en modelos grandes estaría en otro lado:** repos mucho más grandes, preguntas donde grep devuelve cientos de coincidencias, o tareas largas en las que el contexto se llena. Este benchmark no tiene eso: q14 (archivo grande) es la única pregunta de ese tipo, y ahí Unicorn sí ganó.
- **La elección de comandos y opciones puede afectar la relevancia de los resultados.** En algunas llamadas se combinaron cuatro o cinco opciones. En q11, Sonnet recibió un resultado irrelevante en `package.nix`.

## 8. Puntos de mejora concretos

### Para Unicorn
1. **Salida más chica por defecto.** Es lo que más pesa en el costo con modelos grandes. Proponer un modo "localizar" que devuelva solo `archivo:línea` + 1-3 líneas por hit, para que el modelo pida `read` del rango después. El ranking ya está hecho; el contexto extra es lo que sobra.
2. **Operaciones de navegación.** `def <símbolo>` y `refs <símbolo>` (definición y llamadores) reemplazarían la mayoría de las cadenas `search --regex "X\("` de q05-q08.
3. **Confianza explícita en el resultado.** Si el mejor hit tiene puntaje bajo, decirlo ("sin coincidencias fuertes") en vez de devolver un fragmento. Esto ayuda sobre todo a los modelos chicos en preguntas de no-evidencia (q11).
4. **Fuente web con GitHub:** usar `api.github.com` cuando la URL es de github.com y respetar robots solo donde corresponda; avisar claramente cuando el contenido vino vacío, para que el modelo pase a otra fuente en lugar de reintentar.
5. **Regex con límites de palabra por defecto**, o una opción `--word`. En las corridas se agregó `\b` de forma manual.

### Para la guía (SKILL.md)
6. **Una receta por tipo de pregunta**, corta: "valor/definición → 1 `search` con el identificador"; "flujo → `search` para orientarte y `read` de rangos; no repitas search para confirmar"; "no-evidencia → si `--regex '\bX\b'` da 0, respondé que no hay evidencia". Menos flags y más decisiones ya tomadas, sobre todo pensando en modelos chicos.
7. **Decir explícitamente cuándo conviene Unicorn sobre grep** (muchas coincidencias, términos conceptuales, archivos grandes). En mixed predominaron las herramientas nativas.
8. **Recomendar presupuestos chicos** (`--max-chars 1500-2000`) como punto de partida.

### Para el benchmark
9. **Corregir q04** (`0.80f`) y **las trampas de q10/q11** (que no salten si se menciona el término para descartarlo). Hoy le quitan a mixed/unicorn puntos que no perdieron.
10. **Agregar preguntas donde grep sufra**: identificadores muy repetidos, conceptos sin nombre literal, varios archivos grandes, un repo más grande. Sin eso, con modelos grandes el benchmark solo puede mostrar que Unicorn cuesta más.
11. **Reportar `cache_creation` aparte** en el informe: es lo que explica la diferencia de costo y no aparece en la tabla.
12. **Medir el uso en mixed por pregunta** (en qué paso se llamó a Unicorn y si después se volvió a grep), para separar "Unicorn ayudó a orientarse" de "Unicorn no se usó".

## 9. Limitaciones
- Una máquina, una fecha, un modelo, 3 corridas por celda.
- La revisión de q04, q10, q11 y w03 se hizo a partir de las respuestas y algunos transcripts. El CSV conserva las marcas originales.
- El benchmark permite observar qué herramientas se eligieron. Las razones de esa elección son hipótesis.
- El corpus tenía un archivo suelto sin trackear (`bench/llama.cpp/decode`), igual en las tres variantes.
