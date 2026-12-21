# 01 · Tavily y Exa en el núcleo

Estado: done. Requiere: —.

## Resultado

Con la key de Tavily o de Exa (almacén seguro o variable de entorno), el WSM los consulta dentro de la cadena de pago, en el orden Brave → Tavily → Exa → Perplexity Search.

## Cambios

- `sources/web/tavily.rs` (nuevo), con el molde de `perplexity.rs`:
  - `base: "https://api.tavily.com"`, `Auth { header: "Authorization", prefix: "Bearer ", key_id: "UNICORN_KEY_TAVILY" }`.
  - `POST /search` con `{"query", "max_results": min(limit, 20), "search_depth": "basic", "auto_parameters": false}`.
  - `parse`: `results` → `Hit(title, content, url)`.
- `sources/web/exa.rs` (nuevo):
  - `base: "https://api.exa.ai"`, `Auth { header: "x-api-key", prefix: "", key_id: "UNICORN_KEY_EXA" }`.
  - `POST /search` con `{"query", "numResults": min(limit, 10), "type": "lite", "contents": {"highlights": true}}`.
  - `parse`: `results` → `Hit(title, highlights unidos con " … ", url)`. Sin `highlights`, descripción vacía.
- `sources/web/mod.rs`: `mod exa; mod tavily;` y `SPECS` (8 fuentes) con el orden `…, ddg, brave, tavily, exa, perplexity-search`.
- `purpose` de cada uno, en inglés y una línea: `General web search via Tavily Search API (needs your API key)` y `Semantic web search via Exa Search API (needs your API key)`.
- `interval`: `Duration::ZERO` y `parallel: 1`, como Perplexity. Ninguno de los dos publica un límite por segundo en el plan gratis que haga falta respetar.

## Decisiones locales

- **`type` de Exa: `lite`.** Según la página de precios de Exa (2026-12-07), `lite` cuesta 4 USD cada 1.000 y `auto`/`fast` 7 USD (`fast` e `instant` quedaron como tipos viejos). En los dos los highlights entran en el precio base, que cubre hasta 10 resultados; cada uno más se cobra aparte. Por eso `numResults` se topa en 10.
- **Unir los `highlights`:** son frases sueltas de la página y alcanza con juntarlas. El ranking (BM25F de título y descripción) las usa como descripción, igual que el `snippet` de Perplexity.
- No se piden fechas, autor ni imágenes: el `Hit` no los usa.

## Tareas

- [x] `tavily.rs` y `exa.rs` con sus `Spec`.
- [x] `SPECS` con el orden nuevo.
- [x] Fixtures `tavily.json` y `exa.json` (`crates/unicorn-core/tests/fixtures/…`, como `perplexity.json`).
- [x] Tests en `tests/web_sources.rs`:
  - cada motor manda su método, ruta, cabecera de key y cuerpo, y lee sus resultados (incluido un resultado sin descripción);
  - `the_presets_…` con la lista nueva;
  - la cadena prueba en el orden nuevo.
- [x] Tests que listan nombres: `unicorn apis` (`crates/unicorn-cli/src/apis.rs`) y `apis.rs` (sección `[tavily]`/`[exa]` solo con `url`; `model` la invalida).

## Aceptación

`cargo test --workspace` y `cargo clippy --workspace --all-targets -- -D warnings`.
