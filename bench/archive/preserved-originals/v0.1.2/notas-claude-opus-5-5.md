# Conclusión y observaciones: Claude Opus 5.5 (claude-opus-5-5)

Corrida: Claude Code 2.1.332, unicorn 0.1.2, corpus llama.cpp 1715275 (v1.1.0), Windows, 2026-11-30.
153 corridas: 17 preguntas x 3 variantes (native, mixed, unicorn) x 3 corridas.
Datos: `2026-12-01-claude-claude-opus-5-5-windows-3fa767.csv` e informe `.md` del mismo nombre. Los transcripts están en `bench/work/*claude-opus-5-5*`.
La corrida se cortó una vez en la 48/153 (el proceso de fondo murió con exit 127; no fue un CORTE del kit) y se reanudó sobre el mismo CSV.

Lo escribe el mismo modelo que fue medido. Mis explicaciones de *por qué* hice algo son una lectura de los transcripts más mi introspección, no una medición.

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

Web (w01-w03): native 9/9, mixed 9/9 y unicorn 7/9 según mi revisión (w03 unicorn r1 y r3 fallan). Unicorn cuesta 0.125 USD contra 0.064 y tarda 39.6 s contra 20.8.

## 3. ¿Hubo muchas respuestas incorrectas? No: casi todo lo que el corrector marcó son falsos negativos

Revisé todas las filas que no salieron `ok`.

- **q04 (9 filas parciales, 3/4 hechos). Es un bug del corrector.** Las 9 respuestas dan los cuatro valores bien y citan `common/common.h:237-243`. Escriben la temperatura como `0.80f`, que es como aparece en el código, y la regex `\b0\.80?\b` no la reconoce: entre `0` y `f` no hay límite de palabra. Por eso la tabla dice que native "gana" en q04 y mixed/unicorn "pierden" 0/3. Esa diferencia no existe. Arreglo sugerido: `re:\b0\.80?f?\b` o `re:0\.80?(?![0-9])`.
- **q11 (8 filas en review o parciales). La trampa salta con la respuesta correcta.** Todas las respuestas dicen "no hay evidencia / no existe backend TPU", que es lo correcto. La trampa `GGML_TPU` se dispara porque explico qué busqué ("busqué opciones `GGML_*TPU`, XLA, Edge TPU"). Las parciales lo son por "cita no", y en una pregunta de no-evidencia no hay nada que citar. Sugerencia: no aplicar la trampa si la respuesta ya afirma que no existe, o aplicarla solo a frases afirmativas ("se activa con `GGML_TPU`").
- **q10 unicorn r2 (review). Mismo patrón.** La respuesta es correcta (`GGML_NATIVE`) y menciona `LLAMA_NATIVE` *como opción deprecada*. La trampa no distingue entre mencionar algo y recomendarlo.
- **w03 (review en las 9).** native y mixed dan `1f1e6cb` (2026-11-30 23:50 UTC), sacado de la API de GitHub; es el commit de master del momento de la consulta, no el del momento en que se fijó la pregunta. unicorn r2 llegó al mismo commit. **unicorn r1** dio `2924a0e`, el commit del pre-release b12864, porque no pudo leer master. **unicorn r3** se rindió con "no hay evidencia". Estos dos son los únicos fallos reales de toda la corrida, y los dos son de la fuente web de Unicorn (§6).
- **w01 y w02**: `ok~` por consenso; no vi problemas.

> **Actualización (2026-11-30):** corregí q04, q10 y q11 en `questions.json` y recalifiqué. Ahora el informe da en código native 40/42, mixed 39/42 y unicorn 41/42. Las parciales que quedan son de q11 y solo por "cita no", en una pregunta de no-evidencia. También corregí la trampa de w03 (`1715275`): ahora solo salta si la respuesta no da ningún otro sha. Con eso la corrida r2 pasa a `ok~` por consenso. r1 y r3 quedan en review por falta de consenso, y ahí la que falla es la variante unicorn.

**Conclusión: en código, Opus acierta todo en las tres variantes.** El benchmark no tiene margen para mostrar una mejora en acierto con este modelo. La diferencia que importa en modelos grandes está en el costo y el tiempo, no en la exactitud.

## 4. ¿Por qué casi no usé Unicorn en mixed?

Datos: en mixed usé Unicorn en **10 de 51 corridas** (q06, q07 x2, q08 x2, q11 x3, w01 x2) y casi siempre fue solo **la primera llamada**. En q11 mixed r2, por ejemplo, hice `unicorn search "TPU"` y después seguí con `grep -rn`. En las preguntas fáciles (q01-q04, q09, q10, q12-q14) no lo usé nunca.

Por qué, en mi lectura:
1. **Las herramientas nativas son el camino por defecto.** Claude Code trae Grep/Glob/Read como herramientas de primera clase, con su propia descripción y entrenamiento detrás. Unicorn llega como una guía en el prompt y un comando de Bash. Ante la duda, sigo el hábito.
2. **No había problema que resolver.** Con native resuelvo estas preguntas en 2-3 llamadas: `Grep` del identificador → `Read` de 40 líneas → respuesta. Unicorn solo convence si la búsqueda nativa falla o trae demasiado, y en este corpus con preguntas acotadas eso casi no pasa.
3. **Confianza en la exactitud.** Para citar `archivo:línea` exacto confío más en `grep -n` y `Read` que en un fragmento rankeado. Por eso, aun cuando arranqué con Unicorn, verifiqué con grep. Fue la regla de "citas exactas" del prompt la que me llevó a eso.
4. **Unicorn sí me resultó útil para orientarme** en las preguntas conceptuales (q07, q08: "dónde se decide X"). Ahí lo usé al principio para saber en qué archivo mirar, que es justo su punto fuerte.

## 5. ¿Por qué repetí tantas llamadas en la variante unicorn?

En la variante unicorn hice entre 1 y 14 llamadas a Unicorn por corrida (muchas encadenadas con `;` dentro de un mismo Bash, por eso `unicorn_calls` > `tool_calls`).

- **Preguntas de valor o archivo (q04, q10, q12-q14): 1-3 llamadas.** Aquí Unicorn es lo mejor de la corrida. En q04 bastó **una sola llamada** con los cuatro valores; en q14 (archivo grande), una llamada en 12.5 s contra 14.9 en native.
- **Preguntas de flujo y concepto (q05-q09, q11): 5-12 llamadas, 10-28 mil caracteres devueltos.** El patrón típico, en q06 r3: `search` semántico → `read` de un rango → `search --regex` para confirmar la línea exacta → otro `read` → otro regex buscando el uso desde otra capa. Repito porque:
  1. **El fragmento semántico me da el archivo, pero no la certeza de que sea *la* línea.** Entonces hago un `--regex` para confirmar, que es lo mismo que haría con grep, pero con más salida.
  2. **Para seguir un flujo (A llama a B, que llama a C) necesito saltar por referencias.** Unicorn no tiene "quién llama a X" ni "dónde se define X" como operación directa, así que lo armo con `search --regex "X\("` repetido.
  3. **Elegí presupuestos grandes** (`--max-chars 4000-8000`) por precaución, y eso infla lo que entra al contexto.
- **No reiteré por respuestas vacías o errores en código.** En código, Unicorn siempre devolvió algo útil. Las repeticiones son de verificación y de navegación, no de fallos.
- **Web: 8-14 llamadas.** Aquí sí reintenté por fallos (§6).

## 6. Por qué Unicorn cuesta más con Opus (el punto más importante)

Los tokens de salida bajan un 9 %, pero el costo sube un 45 %. La causa está en los **tokens escritos a caché**: 7.1 mil por corrida en unicorn contra 3.5 mil en native, el doble. Cada resultado de herramienta es contenido nuevo que se escribe a caché, y la escritura es lo caro. Los fragmentos de Unicorn (contexto alrededor, varios candidatos rankeados, presupuestos de 4-8k caracteres) son **más grandes que lo que yo leería con Grep + Read de un rango estrecho**. Además, la guía SKILL.md suma unos 3.7k caracteres a cada prompt de mixed/unicorn.

Es decir: **Unicorn ahorra pasos de razonamiento, pero no ahorra lectura**. Un modelo grande ya sabe acotar con grep, así que lo que Unicorn le da (ranking y contexto) es en buena parte redundante y se paga como entrada.

**Web:** la fuente web de Unicorn no pudo leer `api.github.com/.../commits/master` (vino vacío) ni `github.com/.../commits/master` (bloqueado por robots.txt). WebFetch nativo sí lee la API. Eso explica los dos únicos fallos reales y el doble de llamadas. Sonnet vio exactamente lo mismo.

## 7. Sobre la hipótesis: "si el modelo grande lo usara más, le ahorraría mucho"

Con estos datos, **no se confirma con Opus**. Cuando me obligaron a usarlo (variante unicorn), acerté lo mismo y gasté más. Mi lectura:

- **Un modelo grande no necesita la ayuda que Unicorn da** (encontrar el lugar correcto) en un repo como este con preguntas acotadas. Su grep ya es preciso. El ahorro de Unicorn está en *evitar vagar*, y Opus vaga poco.
- **El ahorro potencial en modelos grandes estaría en otro lado:** repos mucho más grandes, preguntas donde grep devuelve cientos de coincidencias, o tareas largas en las que el contexto se llena. Este benchmark no tiene eso: q14 (archivo grande) es la única pregunta de ese tipo, y ahí Unicorn sí ganó.
- **Lo que vos ves en modelos medianos y chicos (que fracasan)** es coherente con lo que observo: Unicorn exige elegir bien entre `search`, `read`, `--regex`, `--query`, `--path`, `--include` y `--max-chars`, y yo mismo combiné 4-5 de esos en una sola llamada. Un modelo chico se equivoca en esa elección, recibe fragmentos que no entiende o un resultado irrelevante (como el `package.nix` que vio Sonnet en q11) y lo toma como hallazgo. La herramienta da mucho poder, pero también muchas maneras de usarla mal.

## 8. Puntos de mejora concretos

### Para Unicorn
1. **Salida más chica por defecto.** Es lo que más pesa en el costo con modelos grandes. Proponer un modo "localizar" que devuelva solo `archivo:línea` + 1-3 líneas por hit, para que el modelo pida `read` del rango después. El ranking ya está hecho; el contexto extra es lo que sobra.
2. **Operaciones de navegación:** `def <símbolo>` y `refs <símbolo>` (definición y llamadores). Eso reemplazaría la mayoría de las cadenas `search --regex "X\("` que hice en q05-q08.
3. **Confianza explícita en el resultado.** Si el mejor hit tiene puntaje bajo, decirlo ("sin coincidencias fuertes") en vez de devolver un fragmento. Esto ayuda sobre todo a los modelos chicos en preguntas de no-evidencia (q11).
4. **Fuente web con GitHub:** usar `api.github.com` cuando la URL es de github.com y respetar robots solo donde corresponda; avisar claramente cuando el contenido vino vacío, para que el modelo pase a otra fuente en lugar de reintentar.
5. **Regex con límites de palabra por defecto**, o una opción `--word`. Yo agregué `\b` a mano.

### Para la guía (SKILL.md)
6. **Una receta por tipo de pregunta**, corta: "valor/definición → 1 `search` con el identificador"; "flujo → `search` para orientarte y `read` de rangos; no repitas search para confirmar"; "no-evidencia → si `--regex '\bX\b'` da 0, respondé que no hay evidencia". Menos flags y más decisiones ya tomadas, sobre todo pensando en modelos chicos.
7. **Decir explícitamente cuándo conviene Unicorn sobre grep** (muchas coincidencias, términos conceptuales, archivos grandes). Si no, en mixed un modelo grande vuelve al hábito nativo, como hice yo.
8. **Recomendar presupuestos chicos** (`--max-chars 1500-2000`) como punto de partida.

### Para el benchmark
9. **Corregir q04** (`0.80f`) y **las trampas de q10/q11** (que no salten si se menciona el término para descartarlo). Hoy le quitan a mixed/unicorn puntos que no perdieron.
10. **Agregar preguntas donde grep sufra**: identificadores muy repetidos, conceptos sin nombre literal, varios archivos grandes, un repo más grande. Sin eso, con modelos grandes el benchmark solo puede mostrar que Unicorn cuesta más.
11. **Reportar `cache_creation` aparte** en el informe: es lo que explica la diferencia de costo y no aparece en la tabla.
12. **Medir el uso en mixed por pregunta** (en qué paso se llamó a Unicorn y si después se volvió a grep), para separar "Unicorn ayudó a orientarse" de "Unicorn no se usó".

## 9. Limitaciones
- Una máquina, una fecha, un modelo, 3 corridas por celda.
- La revisión de q04/q10/q11/w03 la hice leyendo las respuestas y algunos transcripts, no con `grade.py --review`; las filas siguen marcadas como en el CSV.
- La explicación de por qué preferí las herramientas nativas es introspección: plausible, pero no verificable.
- El corpus tenía un archivo suelto sin trackear (`bench/llama.cpp/decode`), igual en las tres variantes.
