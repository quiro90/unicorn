# Primer acierto: `unicorn-first-hit` (2026-12-01)

> **Estado:** datos de desarrollo, no definitivos, y no van a los README. Es la medición del spec [`unicorn-first-hit`](../../archived/2612010934-unicorn-first-hit/spec.md). Se hizo sin agentes y sin gastar cuota.

**Métrica.** El "primer acierto" es que la línea de la evidencia esté en uno de los 3 primeros resultados de la primera búsqueda. Para grep se mide si la evidencia aparece en cualquier parte de su salida (hasta 250 líneas, como la herramienta Grep de Claude Code), porque grep no ordena por relevancia. Las preguntas sin evidencia (q11, u10) no se cuentan.

**Corpus:**
- **llama.cpp:** 62 consultas reales de Unicorn y 72 Grep nativos, tomados de las corridas de v0.1.2. El modelo conoce este repo.
- **Unicorn en `8871e4362d53`:** un repo que ningún modelo conoce. Son 10 preguntas propias ([`bench/first-hit-unicorn.json`](../../../bench/first-hit-unicorn.json)): 20 consultas de Unicorn y 19 de grep, escritas como las escribiría un modelo que no conoce el repo.

Datos: [`bench/v0.1.3/`](../../../bench/v0.1.3/README.md).

## Resultados

| | Unicorn antes | Unicorn después | grep (mismos patrones) |
|---|---|---|---|
| llama.cpp: acierto | 41/58 (71 %) | **54/58 (93 %)** | 65/68 (96 %) en cualquier parte |
| llama.cpp: mediana de caracteres | 936 | 1176 | 654 |
| Unicorn: acierto | 7/18 (39 %) | **10/18 (56 %)** | 13/18 (72 %) en cualquier parte |
| Unicorn: mediana de caracteres | 1049 | 1090 | 346 |

Por paso, en llama.cpp: 71 % → 86 % (definición primero) → 88 % (palabras junto con `--regex`) → 93 % (términos compuestos). Ninguna consulta que acertaba dejó de acertar.

## Qué cambió

1. **La definición primero.** Si la consulta nombra un identificador, el fragmento que lo declara (con cuerpo o valor) recibe un bono de 0,3; la sola declaración (un prototipo de header) recibe 0,1. Solo aplica si el fragmento ya tiene relevancia media.
   - El bono no mueve el corte por salto de score: el corte se mide sin él.
   - `--kind fn|type|const` deja pasar una definición aunque el índice no le haya puesto nombre. Era el caso de q01: la firma de `llama_decode` ocupa varias líneas.
2. **Constantes nombradas con las palabras de la consulta.** En una consulta de palabras sueltas, `page bytes default` encuentra `DEFAULT_PAGE_BYTES`. Exige que coincidan todas las partes del nombre, o todas menos una; compartir un prefijo como `GGML_MAX_…` no alcanza.
3. **Términos compuestos:** `nodes_per_submit` coincide dentro de `max_nodes_per_submit` (q14 pasó de 3/6 a 6/6).
4. **Filtros que dejan afuera la evidencia.** Si con `--path`, `--include`, `--exclude` o `--kind` el resultado sale débil o vacío, pero sin ellos hay coincidencias fuertes, se agrega una línea `NOTE: outside the filters: N strong hits, best path:a-b → drop --include`.
5. **Menos llamadas perdidas por la CLI:**
   - palabras sin comillas (`unicorn search temp top_k`) ya no dan error;
   - palabras junto con `--regex`: se usa el regex y una `NOTE` avisa qué palabras se ignoraron. Antes era un error, y costaba otra llamada (q01).
6. **Corte más suave al ubicar** (0,7 en lugar de 0,9): un solo resultado le quitaba al agente alternativas.
7. **Los avisos `NOTE:` se ven en la salida compacta.** Antes solo salían en JSON; también el de "same search again" del arreglo de memoria.

## Lo que no se logró o hay que mirar con cuidado

- **En el repo desconocido grep sigue ganando:** 72 % contra 56 %, y con un tercio del texto. Unicorn falla con preguntas por concepto cuyo valor vive en una constante de poca cobertura (u04 "high relevance threshold": `HIGH_SCORE` no llega a relevancia media) o cuando ganan las docs y los specs del repo (`.litespec/`).
- **La comparación con grep no es pareja:**
  - grep cuenta "en cualquier parte" de una salida de hasta 250 líneas, y Unicorn cuenta los 3 primeros;
  - en llama.cpp los patrones de grep son de modelos que ya conocen el repo;
  - en Unicorn, los escribí yo conociéndolo, y algunos (`fn combine`, `Relevance::High`) usan ese conocimiento.
- **Mediana de caracteres en llama.cpp:** 1176, por encima de la meta de 1000. Crece porque el primer resultado ahora suele ser la definición con su código, que es la respuesta y ahorra un `read`.
- **q11 ("TPU"):** con "TPU Google backend ggml" la salida dice `STATUS: ok` aunque `tpu ✗`. Ya pasaba antes. Debería ser `weak`.

## Con un agente: Sonnet 5.5 (2026-12-01)

Una corrida por caso, con las tres variantes en la misma tanda para que la caché del prompt sea comparable. Datos: [`bench/v0.1.3/first-hit-sonnet.csv`](../../../bench/v0.1.3/first-hit-sonnet.csv) · [informe](../../../bench/v0.1.3/first-hit-sonnet.md).

| Código (14 preguntas) | native | mixed | unicorn |
|---|---|---|---|
| Acierto | 14/14 | 13/14 + q11 | 13/14 + q11 |
| Costo (mediana) | $0,0308 | $0,0283 (−8 %) | $0,0272 (−12 %) |
| Costo (media) | $0,0310 | $0,0313 (+1 %) | $0,0295 (−5 %) |
| Turnos (media) | 4,21 | 3,21 | 3,07 |
| Herramientas por pregunta | 3,21 | 2,21 | 2,07 |
| Duración (mediana) | 11,6 s | 11,5 s | 13,1 s |
| Caracteres por llamada a Unicorn | — | 1116 | 1225 |

- **Contra v0.1.2,** también con native en la misma corrida: solo-Unicorn costaba **+9 %** por mediana ($0,0291 contra $0,0267) y ahora cuesta **−12 %**. El ahorro de un turno por pregunta ya existía (4,4 → 3,4); lo que cambió es que la salida dejó de comérselo.
- **Dónde gana y dónde pierde:**
  - Unicorn gana en las preguntas donde native da vueltas: q05 (native 6 herramientas, unicorn 3), q06 (7 contra 3), q08, q09 y q11.
  - Pierde por poco en las simples, donde native resuelve con 2 greps baratos: q02, q03, q04 y q12.
  - Es lo que predecía el análisis de costo: un turno de más pesa más que el largo de la salida.
- **q11 "partial"** en mixed y unicorn: la respuesta es correcta ("no hay evidencia"), pero no trae cita.
- **Web:** w01 y w03 salen bien en las tres variantes y w02 queda en "review" en las tres (el dato de la pregunta está desactualizado). Unicorn cuesta más en web: $0,169 contra $0,092 de native en las 3 preguntas.
- **Cautela:** es una sola corrida. La media de mixed es pareja con native por un caso caro (q07). Con 3 corridas se sabría si el −12 % se sostiene.
