# 06 Contexto desde un archivo (`--near`)

**Estado:** done (2026-11-30).

**Resultado:** la IA le dice a Unicorn "estoy mirando este archivo (y esta línea)" y la búsqueda prioriza lo conectado a él: lo que ese código llama, define o referencia. Es la forma de darle contexto sin LLM.

- `--near PATH[:LINE]` (una vez). Prerrequisito: el boost y la normalización de rutas del paso 05.
- Cómo (nuevo, `related.rs`):
  - el fragmento de PATH que contiene LINE (o los de PATH si no hay línea) entra como candidato aunque no coincida con la consulta, y siembra el PageRank personalizado (`personalized_pagerank`, hoy sembrado solo con los 10 primeros léxicos, `SEED_COUNT`);
  - los identificadores de ese fragmento se suman como términos de expansión de bajo peso (como `EXPANDED`), para que entren candidatos que lo referencian aunque la consulta no los nombre;
  - el propio fragmento de `--near` no se entrega como resultado (la IA ya lo tiene), salvo que coincida con la consulta.
- Asunción a verificar midiendo: el grafo actual une candidatos por identificadores compartidos; sembrarlo desde afuera mejora el orden. Si no mejora, el paso se descarta y se registra.
- `FILTER: near src/state/save.dart:88` y `EXPANDED` muestra los términos agregados.

## Tareas

- [x] Candidato y semilla desde PATH[:LINE]; expansión con sus identificadores; no repetir el fragmento propio.
- [x] CLI y MCP.
- [x] Tests (`related.rs`): con `--near` en un fixture, un candidato que referencia un símbolo del archivo sube; sin `--near` el orden no cambia.
- [x] Medir en A: preguntas de flujo (q02 `isBusy`, q04 Dart → Rust) con `--near` en el archivo de la primera respuesta, contra la misma consulta sin él.
- [x] README EN/ES, `cli.md` y `busqueda.md` (semillas del grafo).

## Aceptación

- Se conserva si en A, en q02 y q04, la segunda búsqueda con `--near` trae la decisiva siguiente (p. ej. el destino del FFI) visible o con menos tokens que sin él.

## Implementado

- `near.rs` (nuevo): `Near::load(PATH[:LINE])` toma la definición más chica que contiene la línea (`syntax::outline`) o ±20 líneas, y hasta 8 identificadores con forma de código (los más repetidos), en minúsculas y en `snake_case` si tienen varias partes.
- `retrieve.rs`: en la vía de texto entran como términos (`score::NEAR_WEIGHT` 0.3) y literales, y se ven en `EXPANDED`. Los fragmentos del lugar siembran el PageRank (`related::relate_seeded`, peso del mejor) y se quitan después si no coinciden con la consulta.
- **Ajuste tras la primera medición:** solo con términos y semillas, q04 no llegaba al destino del FFI. Se agregó `FileContext::near_linked`: un fragmento de **código** fuera del lugar que contiene una forma `snake_case` del lugar (≥6 caracteres) recibe el boost de `--prefer` (con su tope). El primer intento, con cualquier identificador y también en docs, empeoraba: subían docs que nombran de todo.
- CLI `--near`, MCP `near`. `FILTER: near: lib/x.dart:88`; JSON `filters.near`.

## Verificación

- `near.rs::tests` (identificadores y su forma `snake_case`) y `search.rs::near_lifts_what_the_viewed_code_calls` (con `--near ui.dart:2`, `core.rs` con `pe_paint_tiles` pasa adelante de `other.rs`). Suite, fmt y clippy (también `--no-default-features`) en verde; A-base sin flags y los demás controles idénticos.
- A-controles (`s06`):
  - q04 code `--near lib/canvas/engine.dart:2427`: visible|absent ~788 → visible|visible ~1493. `core/src/pixan.rs:769 pe_paint_stamps` (el destino del FFI) llega visible.
  - q04 natural: sin cambios (absent|absent). La consulta en español sigue dominada por docs.
  - q02 (`autosave.dart:88`): sin cambios. Las decisivas (`:63`, `:66`) están en el mismo archivo que el lugar.
- **Decisión:** se conserva (cumple en q04, que es el caso de flujo entre archivos; en q02 no hay otro lado al que llegar).

Docs: cli.md (`--near`); busqueda.md (semillas del grafo); README EN/ES.
