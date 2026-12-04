# 04 Reducción web

**Estado:** done (2026-12-04).

**Resultado:** de una página o una búsqueda, Unicorn entrega una versión reducida, limpia, relevante y **fiel** del contenido original: texto original, en su orden, con su estructura y con el contexto necesario para entenderlo, aunque ese contexto no nombre la pregunta. No es un resumen: no redacta ni altera datos.

## Contrato

- **Prerrequisitos:** `Doc` con rutas de títulos y anclas, y `distill/` sin formato (paso 03); `blink-multilingual-64M` para toda la web, con sus umbrales (paso 01).
- **Principio:** calidad y utilidad antes que tokens. El tope de `[web]` (`content_tokens`, `answer_content_tokens`) sigue siendo el máximo, pero no se recorta información importante solo para llegar a menos.

### 1. Limpieza

- Publicidad, navegación, etiquetas sin contenido, avisos y pies: a las frases fijas de hoy (`is_noise`, `BOILERPLATE`, en inglés y español) se suma la **densidad de enlaces** (texto dentro de enlaces / texto del bloque) y la **densidad de texto**, que no dependen del idioma.
- **Repetidos dentro de la página:** bloques iguales o casi iguales (hoy `DUPLICATE` por solapamiento de tokens) se quedan una vez.
- **Repetidos entre páginas** de una misma búsqueda (WSM): un párrafo que aparece en varios resultados se muestra una vez.

### 2. Estructura

- Títulos, secciones, párrafos, tablas, listas y bloques de código se reconocen en el `Doc` (paso 03) y se respetan: tablas con su encabezado, código entero con el párrafo que lo explica, listas enteras o recortadas por elemento.

### 3. Importancia general y relevancia para la pregunta

- **Relevancia:** BM25 + proximidad + cobertura (hoy en `run/extract.rs::scores`) y la similitud con multilingual, combinadas por RRF o pesos calibrados con el paso 00.
- **Importancia general:** **TextRank** sobre el grafo de similitud entre bloques (vectores multilingual; con ~200 bloques de 256 dimensiones el costo es despreciable). Sirve como señal de fondo con pregunta y como orden principal sin pregunta (mejora `outline`/`lead`).

### 4. Redundancia y temas

- **MMR por vectores** en vez de solapamiento de tokens (`mmr.rs`, λ 0,7 a recalibrar).
- **Agrupación temática:** grupos de bloques con coseno sobre un umbral; se elige el mejor de cada grupo relevante, para cubrir los temas sin repetir.

### 5. Dependencias de contexto (no omitir lo necesario)

Reglas deterministas al elegir un bloque o una oración:

- la ruta de títulos de su sección va siempre;
- si una oración empieza con una referencia a lo anterior ("This", "These", "It", "However", "Esto", "Sin embargo"…), entra la oración anterior;
- si usa un término o una sigla definidos en otro bloque de la página ("X es…", "X (sigla)", primera aparición en negrita o en una lista de definiciones), entra la definición;
- una fila de tabla va con el encabezado; un bloque de código, con el párrafo que lo presenta;
- un dato numérico o una referencia (nota, cita, enlace) va con la oración que lo explica.

### 6. Selección y reconstrucción

- Orden original; los títulos como esqueleto; `…` donde se cortó, con la cantidad omitida cuando sirva.
- **Corte por caída del puntaje:** se agregan bloques mientras el puntaje no caiga fuerte respecto al anterior (el "codo"), dentro del tope. Una página con mucho relevante usa más del tope de hoy hasta el máximo; una con poco, menos.
- **Trazabilidad:** cada sección entregada muestra su ancla, para que el agente amplíe con `web URL#ancla` (leer solo esa sección; nuevo). El pie `-- other sections:` existente lista las secciones no entregadas.
- **Sin pregunta:** índice de secciones ordenado por TextRank dentro de cada sección, en orden original.

### Algoritmos

Los del pedido que entran: BM25 (existe), MMR (existe, pasa a vectores), RRF (existe), similitud semántica (Blink), TextRank y agrupación (nuevos, sobre vectores Blink), heurísticas estructurales (las de arriba). Sin modelos nuevos (XProvence descartado).

## Tareas

- [x] Densidad de enlaces y de texto en la limpieza; repetidos dentro de la página y entre páginas de una búsqueda.
- [x] Estructura respetada al elegir (tablas, código, listas).
- [x] Relevancia combinada con multilingual; TextRank como importancia general.
- [x] MMR por vectores y agrupación temática.
- [x] Reglas de dependencias de contexto, con un test por regla.
- [x] Reconstrucción: ruta de títulos, anclas, corte por caída del puntaje, `web URL#ancla`.
- [x] Salida sin pregunta por TextRank.
- [x] Skill y `run::guide()`: mencionar `web URL#ancla` si se suma (inglés, < 450 tokens, LF).
- [x] Repetir la parte web del paso 00 y anotar en `bench-dev/blink.md` (sección "web"): hechos presentes, tokens, tiempo.

## Aceptación

- En las 4 páginas del juego: todos los hechos clave presentes (o más que en la base) y menos ruido; tokens iguales o menores salvo donde se ganaron hechos, anotado.
- Test: una oración que empieza con "This" trae la anterior; una sigla trae su definición; una fila de tabla trae el encabezado; un párrafo repetido en dos resultados sale una vez.
- `web URL#ancla` devuelve solo esa sección.
- Todo el texto entregado existe tal cual en la fuente (test: cada línea de la salida, sin las marcas de Unicorn, aparece en el `Doc`).

## Hecho

- `distill/` en módulos: `clean.rs` (relleno, notas de enlace, etiquetas de hasta 2 palabras, secciones de referencias salvo que nombren la pregunta, listas de enlaces), `score.rs` (BM25 + proximidad + cobertura, sin cambios), `rank.rs` (TextRank sobre vectores, coseno), `context.rs` (dependencias), `mod.rs` (`pick_with`, `select`, `with_context`, `outline`, `render`, `section`, `whole`).
- **Puntaje:** léxico normalizado (1 = el mejor bloque) + 0,6 × similitud calibrada (similitud / umbral alto del modelo de texto) + 0,15 × TextRank. Sin palabras en común, un bloque necesita similitud calibrada ≥ 0,5.
- **Selección:** entra lo que llega al 35 % del mejor (`KNEE`) y cabe en el tope; primero el mejor de cada tema (coseno ≥ 0,8 = mismo tema), después los demás del tema; nunca un repetido (coseno ≥ 0,95; sin vectores, solapamiento de tokens > 0,8, como antes).
- **Contexto:** oración anterior para un bloque que empieza con "This/These/However/Esto/Sin embargo…" o para un bloque de código; definición de una sigla (`HTTP`, `ETag`) que el bloque usa sin definir. Van como extracto (`… oración`). Tablas enteras y oraciones vecinas: ya los daba el corte.
- **Reconstrucción:** orden original; cada sección con su ruta (sin el título de la página) y su ancla, `## Variants › Eager execution (#Eager_execution)`; `-- other sections:` con anclas. Si nada responde, el índice de secciones (antes, el aviso equivocado de "página armada con JavaScript") y la búsqueda cuenta como débil.
- **Sin pregunta:** el comienzo de cada sección y, con lugar, lo más central por TextRank.
- `web URL#ancla`: solo esa sección (entera sin pregunta; con pregunta, lo que responde dentro de ella). El lector guarda el ancla en `Document.url`.
- **Búsqueda:** un párrafo que ya salió en un resultado no se repite en los siguientes (`compose`).
- `neural::embed` y `semantic::Scored.vectors`: vectores de norma 1 además de la similitud.
- Skill: `web URL` muestra el `(#anchor)` y `web URL#anchor` lee esa sección (test de tokens en verde).
- **Decisión:** el tope de `[web]` es el máximo y el corte por caída deja menos cuando hay poco relevante; no hay un segundo tope mayor.
- Tests: `references_notes_and_labels_are_noise`, `the_block_most_like_the_rest_is_the_most_central`, `a_block_that_refers_back_brings_the_previous_sentence`, `an_acronym_brings_its_definition_and_code_its_introduction`, `a_block_that_refers_back_brings_the_sentence_it_needs`, `nothing_that_answers_gives_the_outline_and_is_not_answered`, `a_section_is_read_alone_and_whole`, `every_line_delivered_is_original_text`, `a_paragraph_already_shown_is_not_repeated_in_the_next_result`; los anteriores, con el formato nuevo de las secciones.
- Medición en [bench-dev/blink.md](../../docs/bench-dev/blink.md#reducción-web-2026-12-04-paso-04): 5/9 → 7/9 hechos.
- Checks: `cargo clippy -D warnings` limpio, `cargo test --workspace` (294 del núcleo) en verde.

Docs: fuentes (proceso de reducción: limpieza, puntaje, TextRank, temas, contexto, rutas y anclas, `web URL#ancla`, repetidos entre resultados; motivo de cada umbral).
