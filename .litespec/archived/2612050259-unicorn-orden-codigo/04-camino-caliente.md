# 04 · Trabajo repetido en el camino caliente

**Resultado:** las búsquedas hacen menos trabajo repetido (tokenizar, clonar, recorrer en cuadrático, leer config) y devuelven exactamente lo mismo.

Requiere del paso 02: `tokenize::fold_tokens`, `rank::order_by_score` compartido.

Regla: cada cambio debe dar el mismo orden y los mismos bytes. Si un cambio no se puede probar igual (por ejemplo, porque cambia el orden de empates), se descarta y se anota.

## Tareas

**Búsqueda local**
- [~] `run/analyze.rs::rank_lines` (388-582): archivos sin repetir con `HashSet` (389-394); `key()` precalculado por archivo (427) y en `Engine::is_similar` (334-339); líneas de contexto sin recorrer todas las unidades (472-475); `query_text()` una vez (408, 502).
- [~] `Intent` (242-261): `relates()` y `weight_bonus` tokenizan el texto una vez; `zone_matches` usa globs compilados en `Intent::new`.
- [~] `context.rs::build_context`: se va el `assemble` inicial que siempre se descarta (99) y los `render_compact` repetidos por vuelta (104-106); `label` siempre `LimitKind::Chars` se inlinea (93, 700); índices de líneas comunes a `fit_locate`/`fit_excerpt` (457-459, 503-505); guarda repetida (454 vs 419).
- [~] `retrieve.rs`: `proximity` solo si `q.proximity` (749 vs 479); `line_tokens` sin `Vec<Vec<String>>` por fragmento (784-792) si se puede con `&str`.
- [x] `neural.rs`: `Config::load()` una vez por búsqueda (444 y `Engines::installed`, 350) pasando `&Config`; `Model::of_path` una vez por fila y ventana (571).
- [~] `run/page.rs` y afines (falta `content_words` con el `header` común): cuenta de caracteres acumulada en lugar de recontar todo el cuerpo en cada `fits` (43-45; usos 343-351, 396-403, 575-582, `direct` 168, `content_plain` 424). `content_words` reutiliza el `header` de 504-509.
- [~] `run/mod.rs:479-488` y `analyze.rs:307`: «ya visto» con `HashSet`. `run/mod.rs:214,306,316`: argv se recorre una vez.

**Reducción y web**
- [x] `distill`: tokens de cada bloque una vez en `pick_with`, pasados a `scores`, `select` y `answered` (`score.rs:50`, `mod.rs:155,308`).
- [~] `distill/mod.rs:321`: `select` sin clonar `delivery` por candidato (insertar y deshacer si no entra). Riesgo medio: la entrada de contexto con `or_insert_with` solo se deshace si era nueva; los tests actuales lo cubren.
- [x] `sources/rank.rs:98`: `presence` sobre `docs[i]` ya tokenizado.
- [~] `run/web/online.rs`: `summarize` devuelve solo `Picked` (133-173); un `Store` por búsqueda, creado en `search` con `Store::open_default` y pasado a `gather` (112-117, 377, 598).
- [~] `net.rs`: `fetch` sin clonar el cuerpo para `Cached` (378-382); `call` arma auth y timeout una vez para GET y POST (526-551).
- [x] `sources/web/stackoverflow.rs`: la respuesta se parsea una vez (37, 52).
- [~] `memory/store.rs`: `by_query` con parámetros `?N` en vez de `format!` (530-537); `list` sin N+1 de `neighbors` (624-628).

## Aceptación

- Requerido: línea base igual; fmt, clippy, tests.
- Medición barata: el tiempo de la línea base (suma de los comandos de búsqueda local) no empeora; se anota antes/después en Resultado. Sin benchmarks largos.

## Resultado

Estado: **done** (2026-12-05). `[~]` = hecho en parte; lo que falta y por qué va abajo.

- Hecho:
  - `rank_lines`: archivos con `HashSet`; clave de cada archivo una vez; `query_text()` una vez; la línea de contexto solo mira las unidades de su archivo (`range_mut` sobre el mapa ordenado).
  - `Intent`: los globs de `--weight` se compilan en `new` (`zone_globs`).
  - `unrelated_files` y `memory_line` con `HashSet`.
  - `build_context`: sin el `assemble` inicial descartado; `settle_used_chars` evita el tercer render cuando la segunda pasada no cambió el número.
  - `retrieve`: la proximidad solo se calcula si `Query::proximity`.
  - `neural`: `Engines::installed(&cfg)`, sin leer `config.toml` de nuevo; el modelo de cada fila una vez por ventana.
  - `distill`: los tokens de cada bloque una vez (`scores`, `select` y `answered`).
  - `sources/rank`: `presence_in` sobre los campos ya tokenizados.
  - `summarize` devuelve solo `Picked`.
  - `online::store` sin la segunda caída a memoria (ya está en `Store::open_default`).
  - `net::fetch` mueve el cuerpo a la caché sin copiarlo.
  - Stack Overflow parsea una vez (`util::hits_at`).
  - `memory::store::list` sin N+1 (`neighbors_of` por id, `prepare_cached`).
  - `Page` lleva `body_chars`, así `fits` no recuenta todo el cuerpo; `direct`, `content_plain` y `online::footer` llevan la cuenta de lo que escribieron (`used`) en lugar de recontar la salida en cada línea.
- No se hizo:
  - `Engine::is_similar` con claves precalculadas: los tests arman `Engine` a mano y la lista es corta.
  - Los índices comunes de `fit_locate`/`fit_excerpt` y el `label` de `build_context`: cambio cosmético en el borde.
  - `line_tokens` con `&str`.
  - `argv` en una pasada (`run/mod.rs`).
  - `Intent::relates` + `weight_bonus` con una sola tokenización, y `content_words` con el `header` común: piden cambiar firmas públicas del módulo para una ganancia chica.
  - `select` sin clonar `delivery`: riesgo medio por la entrada de contexto con `or_insert_with`, para pocas decenas de bloques.
  - Un solo `Store` por búsqueda web: `Store` es un `Mutex<Connection>` y las respuestas y la búsqueda corren en hilos paralelos; compartirlo los serializaría.
  - `call()` de `net.rs` genérico sobre GET y POST: los builders de `ureq` tienen tipos distintos y quedaría más complicado.
  - `by_query` con parámetros: la lista `IN` varía igual, así que no hay caché de sentencia que ganar, y los enteros no son un riesgo.
  - Normas en `score_texts` (ver paso 02).
- Checks: fmt, clippy `-D warnings` y `cargo test --workspace` (385 + 19 + 17 + 8) ok. Línea base `IGUAL`.
  - `run::related::tests::a_definition_query_counts_its_callers` falló 2 de 4 veces al correr `run::` en paralelo y pasa solo. Usa un plazo fijo de 400 ms (`related.rs:24`) que vence con la máquina cargada. Este cambio no lo tocó; es una fragilidad de antes.
- Medición (build debug, 10 comandos de la línea base sobre el corpus; el binario de antes se compiló de `023ed0d`): antes 16,1 s, después 13,3 s. La consulta `rg --words "how are web results ranked and merged"` sin patrón bajó de 13,2 s a 10,6 s; el resto, igual. Script: `bench/dev/orden.local.time.sh [binario]`.

Docs: busqueda: los globs de `--weight` se compilan una vez por consulta; la proximidad solo corre con `Query::proximity`.
