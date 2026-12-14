# Reducción de una página (`crates/unicorn-core/src/distill/`)

El extractor selecciona los pasajes relevantes y conserva su texto, orden y estructura con el contexto necesario para entenderlos. Cada línea de contenido procede de la fuente. La selección combina ranking léxico, embeddings y centralidad sin invocar un LLM.

El lector usa el extractor al abrir una URL y al leer los resultados de una búsqueda web. La memoria de sesiones también lo usa para acortar respuestas largas del asistente antes de que Gemma redacte las notas. [Fuentes](fuentes.md) · [Memoria de sesiones](memoria.md#memoria-de-sesiones)

## Flujo

- **Formato y reducción separados:** cada extractor escribe **Markdown** (`Document.content`) más las anclas de la página (`Document.anchors`). `Doc::from_markdown` arma el `Doc` tipado (`Block {kind, text, path, anchor}`: párrafo, lista, tabla, código, cita o título, con la ruta de títulos). `distill/` no conoce HTML ni red: un formato nuevo solo necesita su extractor a Markdown, como los documentos de Office y ODF (`content::office`, el mismo conversor de los archivos del proyecto).
- **Limpieza** (`clean.rs`). Se quitan:
  - avisos cortos de relleno (cookies, suscripción, derechos), en inglés y español;
  - notas de enlace ("See also:", "Main article:");
  - etiquetas sueltas de hasta 2 palabras ("Python" sobre una pestaña de código). En escrituras sin espacios se cuentan palabras de ICU4X, así un párrafo japonés no es una etiqueta;
  - secciones de referencias ("References", "External links"…);
  - listas de 6+ enlaces cortos.

  Las dos últimas se quedan si nombran la pregunta; sin esa excepción se cuelan por similitud.
- **Puntaje** (`score.rs`, `mod.rs`): léxico normalizado (BM25 + proximidad + cobertura; 1 = el mejor bloque) + 0,6 × similitud calibrada del multilingüe (similitud / umbral alto) + 0,15 × **TextRank** (`rank.rs`, sobre el grafo de cosenos entre bloques). Los tokens de cada bloque se calculan una vez por página. Sin palabras en común, un bloque necesita similitud calibrada ≥ 0,5. Una pregunta en español elige párrafos en inglés.
- **Selección:** entra lo que llega al 35 % del mejor (`KNEE`) y cabe en el techo indicativo (`output.max_tokens`), que es un máximo: con poco relevante sale menos. Primero el mejor de cada tema (coseno ≥ 0,8), después los demás. Nunca entra un repetido (coseno ≥ 0,95; sin vectores, solapamiento de tokens > 0,8).
  - Un párrafo largo se parte en ventanas de oraciones enteras (acotadas en `40..=350` tokens, independiente de `max_tokens`) **antes** del motor.
  - Después, un párrafo sin señal semántica (similitud calibrada < 0,5) se recorta a las oraciones con la pregunta y sus vecinas. Uno que eligió el motor va entero: la respuesta puede ser una paráfrasis lejos de la palabra.
  - Tablas, listas y código van enteros.
- **Cupo de vectores** (`embedding_indices`, 300): con más candidatos, una ventana por sección y vuelta (la de mejor léxico primero). Con más secciones que cupos, secciones a intervalos uniformes, primera y última incluidas. Los títulos no gastan cupo. Cada vector vuelve a su bloque por un mapa explícito, así un hueco no corre a los siguientes. Es muestreo: no garantiza encontrar cualquier bloque.
- **Presupuesto** (`fits_delivery`): se cuenta lo que se imprime, con la ruta y el ancla de cada sección.
  - Un bloque puede depender de otro: el código, de la oración que lo presenta; un bloque que empieza con anáfora, de la oración anterior (del mismo bloque o del contiguo). Ese bloque entra **con su dependencia o no entra**, así el ejemplo no sale aislado. La dependencia se cobra una vez.
  - Las siglas se definen solo con el lugar que sobra.
- **Contexto** (`context.rs`), como extracto (`… oración`):
  - un bloque que empieza refiriéndose a lo anterior ("This…", "However…", "Sin embargo…") trae la última oración del bloque anterior;
  - un bloque de código trae la oración que lo presenta;
  - una sigla que el bloque usa sin definir (`HTTP`, `ETag`) trae la oración de la página que la define.
- **Reconstrucción:** orden original. Cada sección va con su ruta (sin el título de la página) y su ancla, `## Variants › Eager execution (#Eager_execution)`, para ampliar con `web URL#ancla`. Las demás secciones salen en `-- other sections:` con sus anclas. Si nada responde, sale el índice de secciones y la búsqueda cuenta como débil.
- **Sin pregunta:** si la página limpia entra entera en el techo (`fits_whole`), se entrega completa; si lo supera, el comienzo de cada sección y, si sobra lugar, lo más central por TextRank. `distill::section` limita todo a una sección (`web URL#ancla`); si el ancla no existe, `distill::index` da solo el índice de secciones.

Medición histórica: `blink.md`, sección «Reducción web 2026-12-04» ([resultados antiguos](benchmarks.md#resultados-antiguos)).
