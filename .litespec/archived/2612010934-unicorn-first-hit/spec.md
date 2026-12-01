# unicorn-first-hit

**Estado:** done (2026-12-01). Resultados en [bench-dev/first-hit](../../docs/bench-dev/first-hit.md): llama.cpp 71 % → 93 %; el repo desconocido 39 % → 56 %, todavía detrás de grep (72 %).

## Objetivo

Que la **primera respuesta** de Unicorn ya traiga la evidencia, en poco texto. Así el agente responde con 1 o 2 llamadas y no con 3 o 4. Es lo que más ahorra: un turno extra relee todo el contexto (unos 30.000 tokens en el bench), y eso cuesta como 6 resultados largos.

El equilibrio se mide con una sola métrica, sin agentes, gratis y en segundos:

> **Primer acierto:** la línea de la evidencia aparece en los 3 primeros resultados de la primera búsqueda, con la salida en ≤ 1.000 caracteres (mediana).

Metas:
- **≥ 85 %** de primer acierto en las consultas reales de los agentes, sin contar las preguntas sin evidencia (hoy 44/58, 76 %, con evidencia en cualquier posición);
- no peor que **grep con los mismos patrones** que usaron los agentes, por consulta y por carácter;
- que se sostenga en un **repo que el modelo no conoce**.

Origen: las conclusiones de [bench-dev/v0.1.3](../../docs/bench-dev/v0.1.3.md) y de la charla del 2026-12-01:
- el costo del bench lo domina el contexto fijo;
- grep es barato porque devuelve poco (unos 550 caracteres por llamada) y el modelo conoce llama.cpp, así que confirma más de lo que descubre;
- la ventaja de Unicorn tiene que ser el ranking, no la brevedad.

Fuera de alcance:
- achicar más la salida (ya está en el orden de grep);
- vectores o embeddings (`unicorn-semantic-recall`);
- la medición general con agentes, que la hace el usuario.

## Acuerdo (usuario, 2026-12-01)

- "afinar un poco más unicorn… un spec para mejorar ese punto q01… con previa medición".
- La duda abierta: "estamos suponiendo que el fuerte es entregar texto para ubicar repos desconocidos, pero ¿si la IA conoce?". Por eso se mide también en un repo que el modelo no conoce, y contra grep con los mismos patrones.
- El equilibrio buscado: cantidad de texto, que la IA no lea de más, resultados esperados y, sobre todo, un ranking oportuno.

## Hallazgos (2026-12-01, binario de `unicorn-lean-output`, léxico)

Evidencia visible en la primera respuesta, por pregunta (`bench/v0.1.3/volume.csv`):

| Pregunta | Acierta | Qué falla |
|---|---|---|
| q01 `llama_decode` | 0/3 | La definición `int32_t llama_decode(` (firma en varias líneas) queda en el índice **sin nombre de símbolo**, así que `--kind fn` la excluye. Sin filtro sale 3.ª, detrás de un README y del header |
| q02 `ggml_tensor` / `GGML_MAX_DIMS` | 2/4 | `#define GGML_MAX_DIMS 4` no aparece: lo superan 8 usos de la macro en `.cu`/`.cpp` |
| q14 Vulkan | 3/6 | nombre de constante aproximado, con `--path` |
| q04 sampling | 3/5 | el modelo filtra con `--include` por el archivo equivocado |
| q05 tokenizer | 3/5 | regex con `\(` y comillas, y `--path` |
| q09 `n_ctx` | 4/6 | conceptos ("default context size") |
| q11 | 0/4 | correcto: no hay evidencia |
| q03, q06–q08, q10, q12, q13 | 100 % | |

Patrón común: **la definición pierde contra los usos.** Para el nombre exacto de una función, tipo, macro o constante, el agente casi siempre busca la definición. Ya existe un patrón de definición independiente del lenguaje (`definition_pattern` en `main.rs`, usado por `def`), pero no participa del ranking.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Medición previa](00-medicion.md) | none | done |
| [01 La definición primero](01-definicion.md) | 00 | done |
| [02 Filtros que dejan afuera la evidencia](02-filtros.md) | 00 | done |
| [03 Consultas por concepto](03-conceptos.md) | 01 | done |
| [04 Repo que el modelo no conoce](04-repo-desconocido.md) | 00 | done |
| [05 Medición final mínima](05-medicion-final.md) | 01, 02, 03, 04 | done |

## Verificación global

**Resultado (2026-12-01):**
- llama.cpp: 93 %, cumplido, sin perder ninguna consulta.
- Repo desconocido: 56 %, **no cumplido**; grep llega a 72 %.
- Mediana: 1176 caracteres en llama.cpp, **por encima** de 1000 (el primer resultado lleva la definición).
- Checks en verde.
- Sonnet (1 corrida, las tres variantes juntas): solo-Unicorn −12 % de costo por mediana contra native (antes +9 %), mismo acierto.

Metas originales:

- Primer acierto ≥ 85 % en llama.cpp y en el repo desconocido, sin perder ninguna consulta que hoy acierta.
- Mediana ≤ 1.000 caracteres.
- Por pregunta, no peor que grep en evidencia por carácter.
- fmt, clippy (también `--no-default-features`), `cargo test --workspace`.

## Mejoras futuras a evaluar (charla del 2026-12-01)

No entran en este spec. Meter muchos cambios juntos no dice cuál ayudó. Se evalúan después, cada una con su propio interruptor y medida contra este spec ("todo prendido" contra "todo menos X"), con la medición sin agentes. Todas se calculan al indexar, así que la búsqueda no se hace más lenta. Hay que vigilar el tamaño y el tiempo del índice.

- **Vocabulario del repo:** al indexar, asociar los textos de ayuda de la CLI, los comentarios sobre declaraciones, los docstrings y los nombres de opciones (CMake, flags) con el identificador de al lado ("context size" ↔ `n_ctx`/`ctx_size`). Se usa como sinónimo con peso, como los actuales (`expand.rs`, `GROUPS`, 0,5), que son una lista fija y genérica. Es lo que más valdría en un repo desconocido.
- **Intención por reglas:** de las palabras de la consulta ("define", "default", "compilar", "quién llama") deducir si se busca una definición, un valor, una configuración o un uso, y subir lo que tenga esa forma. Sin pedirle flags a la IA.
- **Proximidad:** términos juntos en pocas líneas pesan más que dispersos en un fragmento largo.
- **Centralidad liviana:** cuántos archivos nombran cada símbolo o dependen de un archivo, contado al indexar. Desempata a favor de lo central.
- **`--context`:** revisar en los logs si los agentes lo usan. Si no, mejorar cómo lo presenta la guía. Ya existe y pesa 0,3.
- **Pesos calibrados** (las constantes del ranking ajustadas con datos): solo con un repo para ajustar y otro para validar (paso 04). Con un solo repo, la mejora mediría que se aprendieron esas preguntas, no que Unicorn busque mejor.
- **Aprendizaje por proyecto con el uso** (idea del usuario): recordar, en cada proyecto, qué resultados terminó leyendo o citando el agente (`read` después de `search`) y subirlos en las búsquedas siguientes. Así el proyecto se vuelve más efectivo con el uso. Riesgos:
  - que refuerce un resultado equivocado;
  - que el bench, que arranca de cero en cada corrida, no lo muestre. Para medirlo hacen falta secuencias de búsquedas en el mismo proyecto.
