# 02 WSM (motor web propio)

**Estado:** done (2026-12-03).

**Resultado:** `unicorn web "consulta"` busca con el WSM, ordena con potion, descarta lo ajeno y devuelve el top con extracto más sugerencias. Es la salida "sin API".

## Contrato

- **Motores:**
  - de pago, con clave, **uno por vez** en este orden: Brave Search → Perplexity Search (formato del paso 00; Perplexity solo si 00 lo confirma);
  - gratuitos, **en paralelo** y siempre: DuckDuckGo, Wikipedia, Stack Overflow, Hacker News.
  - Si el motor de pago responde, se suma a los gratuitos; si falla (clave inválida, cuota, tiempo), se pasa al siguiente o se sigue sin él.
  - Reutiliza el registro, la consulta en paralelo con tiempo límite, la caché y la salud de cada fuente (`sources/registry.rs`, `merge.rs`, `store.rs`) y la protección de red (`guard.rs`, `robots.rs`).
- **Orden:** candidatos unidos por URL (sin duplicados, con su procedencia) y ordenados por relevancia a la pregunta con potion más léxico (`run/extract.rs::pick_with`, `neural::similarities`). Lo claramente ajeno se descarta; una coincidencia exacta (versión, nombre, mensaje de error) no se descarta por una similitud baja.
- **Salida sin API** (nueva, reemplaza `-- high relevance (N of M results read…)`):
  - top 3 con extracto (las páginas se leen con el lector actual y el resumen del paso 04);
  - hasta 5 sugerencias: URL y una línea;
  - con menos resultados útiles, menos;
  - vacío → `-- no results`, con los strikes como hoy.
- **Contrato para el paso 03:** una función que, dada la consulta y las URLs ya citadas por una API, devuelve el top N con extracto y M sugerencias sin repetir esas URLs. Con API: N = 1, M = 4; sin API: N = 3, M = 5.
- **`unicorn.toml`** (nuevo, en `[web]`): `top` y `suggestions` (con y sin API) y el tope de tokens del WSM (unos 600 sin API, unos 300 con API, a evaluar). Se borran los que ya no apliquen.

## Tareas

- [x] Brave Search y Perplexity Search como motores de pago en cadena; los 4 gratuitos en paralelo.
- [x] Unión, orden con potion y descarte.
- [x] Salida top + sugerencias y la función para el paso 03.
- [x] Claves nuevas de `[web]` en `config.rs`, con valores por defecto y validación.
- [x] Tests en `crates/unicorn-core/tests/web_sources.rs` con respuestas controladas: duplicados, un resultado ajeno descartado, una coincidencia exacta que se queda, Brave con cuota agotada (no corta la búsqueda), topes 3+5 y 1+4.

## Aceptación

- Con 12 URLs útiles simuladas: sin API salen 3 extractos y 5 sugerencias; en modo API, 1 y 4.
- Con Brave Search configurado y caído, el resultado llega de los gratuitos.
- Sin claves no hay ninguna llamada a un motor de pago.

## Hecho

- **Motores** (`sources/web/mod.rs`): `wikipedia`, `stackoverflow`, `hackernews`, `ddg` registrados sueltos y en paralelo; `brave` y `perplexity` (nuevo, `perplexity.rs`, `POST /search` con `Bearer`) solo con clave, dentro de `PaidChain` (registrada como `search-api`): de a uno, el primero con resultados corta; si falla o viene vacío, el siguiente.
- **Cliente** (`sources/net.rs`): `SourceClient::post_json` (caché por URL + hash del cuerpo, sin seguir redirects) y `Policy::robots`. Las API oficiales (`Spec::api`: Wikipedia, Stack Exchange, HN Algolia, Brave, Perplexity) no piden `robots.txt`; DuckDuckGo y las páginas sí. Así Wikipedia vuelve a responder (su `robots.txt` prohíbe `/w/api.php` a los rastreadores).
- **Lector** (`sources/web/reader.rs`): una URL de Stack Overflow o de Stack Exchange se lee por la API oficial (pregunta + 3 respuestas por votos): las páginas devuelven 403 a un cliente que no es navegador.
- **WSM** (`run/web/online.rs`): `wsm()` busca, quita las URLs de `exclude`, ordena con `by_relevance` (posición 0,4 + palabras de la pregunta 0,3 + similitud potion 0,3) y descarta lo que no comparte palabras y tiene similitud < 0,2 (sin potion no descarta). Lee en paralelo `top + 2` páginas y `compose()` arma el top (la primera con el doble de tokens) y las sugerencias. `search()` = `wsm()` sin API + `render_wsm()` (mismas etapas `-- high relevance` / `-- low relevance`, pie y strikes).
- **`unicorn.toml` `[web]`:** `top` 3, `suggestions` 5, `answer_tokens` 1000, `answer_top` 1, `answer_suggestions` 4, `answer_content_tokens` 300 y `[web.models]` (para el paso 03).
- **Tests:** `online::tests` (3+5 y 1+4 con 12 resultados, una página ilegible cede su lugar, menos resultados → menos, URLs citadas excluidas, descarte de lo ajeno con la coincidencia exacta conservada); `web_sources.rs` (Perplexity con POST y `Bearer`, cadena de pago de a uno, Brave con 402 → Perplexity, Brave OK → Perplexity sin llamar, sin claves no hay `search-api`, API sin `robots.txt` y DuckDuckGo con él).
- **Verificación:** clippy y `cargo test --workspace` en verde (263 núcleo, 15 web, 17 + 7 CLI). A mano: `unicorn web "rust borrow checker mutable reference error"` → 3 leídas + 5 sugerencias de Stack Overflow, HN, DuckDuckGo y Wikipedia.

Docs: fuentes (WSM: motores, cadena de pago, `robots.txt` solo para HTML, Stack Exchange por API, orden y descarte, salida top + sugerencias, claves nuevas de `[web]`).
