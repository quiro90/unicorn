# 03 Semántica por ventanas

**Estado:** done (2026-12-02): implementado y medido. Potion no sumó en el bench, pero el usuario decidió dejarlo activo y que el instalador lo proponga (opción 1 de "Bloqueo" y paso [06](06-potion-propuesto.md)). Prerrequisito: 02.

**Resultado:** con potion o Qwen instalados, el motor semántico mejora lo que ve la IA en la etapa alta y evita omitir archivos que dicen lo mismo con otras palabras, sin sumar espera cuando no aporta.

## Contrato

- **Cuándo se activa** (`run/analyze.rs::engine`, `neural.rs::retrieve`): solo si `--words` trae al menos 2 palabras conceptuales (no identificadores: sin `_`, sin CamelCase, sin `::`). Con regex puras o identificadores no corre (hoy corre siempre que haya modelo, ~300 ms por consulta sin beneficio medido).
- **Ventanas** (`neural.rs::apply_embeddings`, hoy `k = DEFAULT_CANDIDATES = 30`):
  1. Vectoriza y fusiona los primeros 30 candidatos léxicos (como hoy).
  2. Si no hay suficientes con similitud alta para llenar la etapa alta (`max_candidates`, tope de `content_tokens`), sigue con los 30 siguientes; como máximo 2 ventanas más (hasta 90).
  3. Corta antes si vence el plazo (`cfg.timeout()`): queda lo ya fusionado y el resto en orden léxico.
  - "Similitud alta": umbral a calibrar en este paso con el bench (se anota el valor y por qué).
- **Texto que se vectoriza** (`semantic.rs::candidate_text`): además de ruta, símbolo y firma, las líneas **alrededor de las coincidencias** de la herramienta (no solo las primeras `BODY_LINES`). En Markdown y prosa, el párrafo que contiene la coincidencia.
- **Consulta**: las palabras de `--words` en el orden en que las escribió la IA (más cerca de una frase), no la bolsa `Intent::query_text`.
- **Relación para omitir** (paso 02): un archivo sin palabras en común pero con similitud alta no se omite. Lo que no entró en ninguna ventana no se omite por semántica (no se midió).
- `cat --words` en prosa y `web URL "pregunta"`: la elección de partes y párrafos usa la misma similitud como señal extra (hoy la web elige solo con BM25, proximidad y cobertura en `run/extract.rs::pick`). Si el binario no tiene `embeddings`, todo sigue léxico.

## Tareas

- [x] Medir primero cuánto de los 385 ms de potion es carga del modelo y cuánto por candidato (decide si las ventanas extra son casi gratis).
- [x] Activación por palabras conceptuales.
- [x] Ventanas de 30 (máx. 3) con corte por "suficientes" y por plazo.
- [x] Texto alrededor de las coincidencias y consulta en orden.
- [x] Similitud como relación en la omisión y como señal en `cat --words` y web.
- [x] Tests con un motor falso (`EmbedEngine`) que cuente ventanas: 1 ventana si alcanza, 3 como máximo, ninguna si no hay palabras conceptuales.
- [x] Medición sin agentes con y sin potion: `volume.py` en los dos corpus (código) y 7 preguntas conceptuales sobre el README de Unicorn (prosa). Resumen en `.litespec/docs/bench-dev/v0.2.1.md`.

Excluido (usuario, 2026-12-02: "en spec no queden pruebas pendientes de benchmark porque debo ajustar y hacerlas de 0 con la nueva versión... si no queda nada pendiente archivamos"): costo de Qwen por ventana y w01–w03 (web) con potion. No se midieron; van al bench nuevo.

## Aceptación

- Sin `embeddings` o sin palabras conceptuales: mismos resultados y tiempos que el paso 02.
- Con potion en las preguntas conceptuales: el párrafo que responde entra en la etapa alta al menos tantas veces como sin potion; si no suma, queda anotado y la activación se deja apagada por defecto.
- Ninguna consulta supera el plazo semántico configurado.

Requiere compilar con `embeddings` (ver [semantica.md](../../docs/semantica.md): `installer/scripts/build.ps1 -CMakeDir … -LibClangPath …`) y el modelo en `bench/work/models/` (fuera de git).

## Hecho

- `neural.rs`: `NeuralOptions::{lexical_only, semantic_query, fill}`; `apply_embeddings` por ventanas de `k` hasta `MAX_WINDOWS = 3` mientras falten `fill` candidatos con similitud ≥ `HIGH_SIMILARITY = 0.5`, corte por plazo (timeout en la 1.ª ventana = léxico + aviso; después, lo ya medido); `Retrieved::similar` (nuevo campo, `model.rs`); `neural::similarities` (motor configurado, caché en `index::temp_state_dir`, `None` sin motor o sin `embeddings`). `admin eval` sigue con una ventana (`..Default::default()` en `crates/unicorn-cli/src/admin.rs`).
- `semantic.rs::candidate_text`: primera línea + líneas alrededor de los términos coincidentes (±1, `AROUND_CHARS = 320`); sin coincidencias en el cuerpo, como antes.
- `run/analyze.rs`: `Intent::{phrase, fill, conceptual}` (2+ palabras de 3+ letras, solo letras, sin CamelCase); `engine` → `Engine {ranked, similar}`; la similitud alta cuenta como relación en `rank_lines` y `rank_content`. `run/mod.rs` toma `fill` de `[output] max_candidates`.
- `run/extract.rs::pick_with` (web): los 60 mejores bloques pasan por `neural::similarities` si la pregunta tiene 2+ términos; un bloque ≥ `HIGH_SIMILARITY` suma `0,5 × similitud × mejor puntaje léxico`.

Checks: `neural::tests::windows_continue_until_enough_high_candidates` (1 ventana sin `fill` o si ya alcanza, 2 si el alto está en la 2.ª, máximo 3), `semantic::tests::candidate_text_takes_the_lines_around_the_matches`, `analyze::tests::semantics_only_for_conceptual_words`, `high_similarity_counts_as_relation`, `extract::tests::a_paragraph_that_says_it_with_other_words_enters_by_similarity`; `cargo test --workspace` 246 ok y 203 sin features por defecto; build `--features embeddings` (target/emb) compila.

Medición (detalle en [bench-dev/v0.2.1.md](../../docs/bench-dev/v0.2.1.md#salida-por-etapas-2026-12-02)): tiempo conceptual 1,0 s → 2,3 s en frío y ~1,1 s con caché; identificadores sin costo (no se activa). Primer acierto con potion: llama 43/58 (léxico 44), repo desconocido 12/18 (=), sin sesgo 5/9 y 5/9 (=); prosa `cat README.md --words` 0/7 con y sin potion (el límite es el fragmento: Markdown se parte por secciones enteras). Calibración: con 0,5 la punta de cada consulta es "alta" (0,42–0,76 según la consulta); se deja así por conservador. Web con potion: no medido (requiere red).

## Bloqueo

La aceptación dice: "si no suma, queda anotado y la activación se deja apagada por defecto". No sumó. Opciones para el usuario:
1. Dejarla como está (solo con 2+ palabras conceptuales, +~0,1–0,2 s con caché, +1,3 s la primera vez) mientras se ataca el fragmento de prosa en otro cambio.
2. Apagarla por defecto en la superficie de herramientas (potion seguiría en `admin eval` y en la web).

Decisión (usuario, 2026-12-02): opción 1, y además potion pasa a ser la opción propuesta del instalador ("debe sumar seguramente... no creo que reste"). Reemplaza la regla de la aceptación de apagarlo si no suma. Paso [06](06-potion-propuesto.md).

Docs: semantica.md — ventanas, activación por palabras conceptuales, texto alrededor de coincidencias, similitud como relación y en la web, y lo medido.
