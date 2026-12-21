# Recall y web: encontrar lo que hay y decir lo que falta

Estado del cambio: **done**: 01–06 aplicados y verificados. 07 quedó excluido y pasó a Pendientes. Archivado el 2026-12-10 a pedido del usuario («Pasarlo y archivar»).

## Pedido y acuerdo (2026-12-10)

Origen: la corrida del bench `2026-12-10_01-25-55Z_opencode_opencode-deepseek-v4.1-flash-free_4qrzkkag` (opencode, deepseek-v4.1-flash-free). Primero se leyó la evidencia sin tocar nada. Después el usuario pidió: «me centraría primero en arreglar unicorn de forma inteligente, analicemos los problemas eso primero, después nos centramos en otros temas de bench». Para las pruebas eligió «Usá el binario aislado» y para el alcance «Recall y web juntos».

Autorizaciones: implementar 01–06, pedido explícito del usuario: «si aplica todo, con buenas practicas de codigo… responsabilidades divididas y claras». Sin commit, archivo ni push.

## Diagnóstico (medido el 2026-12-10, sin cambios en el repo)

Entorno de medición: el binario `0.5.11+dev-log` del perfil del bench, copiado al scratchpad, y una `UNICORN_HOME` aislada para cada prueba. A mitad de la sesión, `~/.unicorn` quedó vacío (desinstalación desde el Manager) y no quedaron claves `unicorn` en el Administrador de credenciales. Por eso las API inteligentes no se probaron: lo cubre el paso 06.

### Recall

Se probó con tres copias: la memoria del bench sin vectores (como la siembra el bench), la misma con vectores Blink (calculados con `memory sessions-edit`) y una copia de la memoria real (724 temas, 6.438 líneas, todas con vector).

- **El umbral absoluto deja afuera aciertos claros.** Similitud Blink de la consulta contra las 4 líneas de la memoria del bench:
  - `lote` → 0,496 con la línea correcta y ≤ 0,03 con las demás. Puntaje 0,7·0,496 = 0,347 < 0,35: no sale.
  - `tamaño de lote` 0,463 y `qué tamaño de lote decidimos` 0,479: tampoco salen.
  - `formato de exportación` 0,547 contra 0,36 (la otra exportación) y ≤ 0,04 el resto.
- **Plurales en palabras cortas:** `same_word` compara por prefijo solo desde 5 letras. Por eso `lote` (4) no coincide con `lotes`, y con ese 0,3 léxico los casos de arriba pasarían.
- **El nombre del tema no lo encuentra:** `recall "Faro"` sale sin vectores, pero con vectores (el caso real) responde «no session memory». La similitud de `Faro` con las líneas es ≈ 0, y el título suma 0,3·0,5 = 0,15.
- **Las palabras de más restan:** el léxico es la fracción de palabras de la consulta que aparecen en la línea. El agente escribe listas al estilo de `--words`, con hipótesis incluidas (`CSV Excel`, `DOCX PDF`, `batch`). Ejemplos:
  - `Faro exportación formato CSV Excel` → 2/5 = 0,4 sin vectores: no sale.
  - En M1, `Faro tamaño de lote batch` no sale ni con vectores (0,7·0,332 + 0,3·0,125 = 0,27).
- **Otro idioma:** `batch size` contra «lotes» da 0,18 con el modelo multilingüe. Se acepta como límite del modelo.
- **En una memoria grande pasa lo contrario: siempre sale algo.** Copia real: `tema oscuro` devuelve «Refactorización de Código» y `Manager Wails` devuelve «Perplexity y Perplexity Search». Con miles de líneas, alguna supera 0,35 por azar.
- **Un tema chico se muestra a medias:** de un tema de 3 líneas se ve 1 y aparece `… 2 more lines in this topic`. En el bench, M2 entró en un loop de `--history`, `--all` y `--help` hasta el timeout, aunque ya tenía la respuesta desde la llamada 8.
- **Sin resultado no hay salida:** `no session memory for this` no le dice al agente qué temas existen, y M1 respondió «No consta».
- **El vector se pierde sin avisar:** si falta `<home>/tmp`, `VectorCache::open` falla (`Connection::open` no crea la carpeta), `neural::embed` devuelve `None` y `sessions-edit` guarda las líneas sin vector.

### Web (solo motores gratuitos: no había claves)

- **DuckDuckGo bloquea al cliente:** responde HTTP 202 con su página de desafío (`anomaly-modal`, 15 KB, sin `div.result`). Unicorn lo reporta como `ddg ✗ unknown format`. Pasó en 7 de 7 búsquedas.
- **Stack Overflow vacío con preguntas naturales:** `search/advanced?q=` exige todas las palabras. `rust tokio spawn_blocking vs block_in_place` devuelve 67 bytes (sin items) por el `vs`.
- **Wikipedia siempre en el idioma del sistema** (`es.wikipedia`), incluso con consultas técnicas en inglés.
- **Resultado:** sin claves, 5 de 7 consultas dieron `-- no results`. Explica el W1 del bench.
- **Anclas de sección:** `extract.rs::heading_id` mira el título y lo que tiene adentro, no el contenedor.
  - En RFC 9110, `#name-retry-after` (dentro del `h4`) funciona.
  - `#section-10.2.3` (el `<section id>` que lo contiene) no se encuentra.
- **Ancla inexistente:** se devuelve el comienzo de la página (Abstract…) sin aviso. En W1 el modelo pidió `#section-15.5.29`, que no existe en RFC 9110 (el 429 está en RFC 6585), y no tuvo cómo saberlo.
- **Páginas de texto preformateado** (RFC viejas, todo en `<pre>`): sin pregunta responden `(no readable text: the page is built with JavaScript or is empty)` y `-- omitted: 10 code blocks`, que son todo el documento.
- **Tope de 1 MB:** RFC 9110 pesa 1,19 MB. Lo que queda después del corte no existe para Unicorn.

## Alcance

| Paso | Qué | Dónde |
|---|---|---|
| 01 | Recall: medir antes y después con un juego fijo de consultas | `memory/sessions/recall.rs` (tests), juego de calibración |
| 02 | Recall: puntaje (título, plurales, palabras de más, umbral relativo), temas chicos enteros y lista de temas cuando no hay resultado | `memory/sessions/recall.rs` |
| 03 | Vectores: la caché crea su carpeta y la skill guía consultas cortas | `semantic.rs`, `skills/unicorn/SKILL.md` |
| 04 | Web: DDG bloqueado se reconoce como bloqueo | `sources/web/ddg.rs`, `sources/web/mod.rs` |
| 05 | Web: Stack Overflow por preguntas parecidas (`similar`) y Wikipedia también en inglés; una petición fallida no tira la fuente | `sources/web/stackoverflow.rs`, `wikipedia.rs`, `mod.rs` |
| 06 | Web: anclas de sección, aviso de ancla inexistente, páginas en `<pre>` y tope de página | `sources/extract.rs`, `run/web/online.rs`, `distill/`, `config/` |
| 07 | Verificación en vivo: `unicorn web` con y sin API inteligentes | sin código; requiere reinstalar con claves |

**Fuera de alcance (va después, con el bench):**
- Que el bench siembre la memoria sin vectores (`bench/general/scenarios.py::seed_memory`).
- El parseo de respuestas con ```json (`run.py::summarize`).
- `python` bloqueado en el sandbox, los falsos positivos de contaminación y la fuga al home real.
- `tree` sin respaldo interno.
- La memoria real que ingirió corridas del bench (`C:\Users\Public\unicorn-bench\corpus\...`).
- La corrida de sesiones colgada (`pid 19092`).

## Decisiones compartidas

- **Continuidad:**
  - `preserve`: el formato de salida de `recall` (`topic: … · tags`, `hint (fecha): …`, marcas) y de `web` (`-- high relevance`, `-- other sections`, `NOTE:`), la base `sessions.db`, `apis.toml` y la caché `sources.db`.
  - `replace`: qué temas y líneas devuelve `recall`, qué consulta mandan Stack Overflow y Wikipedia, qué sección resuelve un ancla, y los textos de error de DDG y de ancla inexistente.
  - Compatibilidad: `not-applicable` (AGENTS.md: sin retrocompatibilidad).
- **Medir antes de fijar números:** todo umbral nuevo sale del juego de calibración del paso 01 y queda anotado con sus números en el paso y en `memoria.md`. Nada de valores a ojo.
- **Datos privados:** la copia de la memoria real se usa solo localmente. En el repo quedan números agregados, nunca textos ni títulos de temas reales.
- **Bloqueos anti-bot:** Unicorn no intenta esquivarlos (sin cambiar user-agent ni imitar navegadores). Los reconoce, los informa y usa otras fuentes.
- **Borrar antes que acumular:** constantes y ramas reemplazadas se van en el mismo paso.
- **Orden:**
  - Recall: 01 → 02 → 03.
  - Web: 04, 05 y 06 son independientes entre sí y de recall.
  - 07 va al final y depende de que el usuario reinstale con claves.

## Aceptación general

- Requeridos, sin errores ni avisos:
  - `cargo fmt --all --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`, también con `--features unicorn-core/dev-log`
  - `cargo test --workspace`
- Calibración (paso 01): la tabla «antes/después» completa, con todos los casos esperados del bench acertados y sin falsos positivos nuevos en la copia real.
- Web: los comandos de reproducción de cada paso dan la salida esperada contra la red real. Los tests usan servidores en 127.0.0.1.
- Docs al día en el mismo cambio: `memoria.md` (recall), `fuentes.md` (DDG, Stack Overflow, Wikipedia), `reduccion.md` (anclas, `<pre>`), `cli.md` si cambia `page_bytes`, y la skill (test de < 450 tokens).

## Pasos

| Paso | Requiere | Estado |
|---|---|---|
| [01 Recall: juego de calibración y medición de base](01-recall-calibracion.md) | — | done |
| [02 Recall: encontrar el tema y decir qué hay](02-recall-puntaje.md) | 01 | done |
| [03 Vectores sin carpeta y skill de recall](03-vectores-y-skill.md) | 02 | done |
| [04 Web: DDG bloqueado como bloqueo](04-ddg-bloqueo.md) | — | done |
| [05 Web: Stack Overflow parecidas y Wikipedia en dos idiomas](05-consultas-gratuitas.md) | — | done |
| [06 Web: anclas, `<pre>` y tope de página](06-paginas-anclas.md) | — | done |
| [07 Verificación en vivo con y sin API inteligentes](07-verificacion-apis.md) | 04, 05, 06 | excluido |

## Cierre (2026-12-10)

- 07 queda fuera del alcance por decisión del usuario y pasa a «Pendientes abiertos» de `docs/index.md`, en el punto «Modelos de las API», con su batería.
- Docs, ya escritas en el mismo cambio: `memoria.md` (puntaje de recall, tema chico, sin resultado), `semantica.md` (la caché crea su carpeta), `fuentes.md` (DDG como bloqueo, Stack Overflow, Wikipedia en dos idiomas, alias de ancla, `pre`, `page_bytes` 4 MB) y `reduccion.md` (ancla inexistente con el índice). `cli.md` no repite `page_bytes`: remite `[web]` a `fuentes.md`.
- La línea de recall de la skill la reemplazó después el spec `2612101355-recall-y-ruta-del-hook`.
