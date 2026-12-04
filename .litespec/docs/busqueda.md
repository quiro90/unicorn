# Búsqueda y ranking

El motor ordena la salida de la herramienta que corrió la IA (ver [cli.md](cli.md)); `admin eval` lo mide solo.

- **Ruteo** (`query.rs`): `symbol` (1 a 3 identificadores; solo la definición), `mixed` (un identificador exacto más palabras) y `text`. La superficie de herramientas usa `text`; `ARCHIVO#nombre` usa `symbol`.
- **Fragmentos** (`chunk.rs`):
  - Rust, C# y Dart: con tree-sitter (`syntax.rs`), la definición más interna, con su símbolo cualificado;
  - Markdown: por encabezados; el resto: por ventanas de líneas;
  - constantes de nivel superior (`const`/`static`/`#define` sin sangría) con una coincidencia en su línea, en su nombre partido (`TTL_SECS` con `ttl`) o en su comentario de encima: un fragmento propio con nombre, doc y bono de definición (`constant_chunks_at_hits`); el esquema del archivo se calcula una sola vez para los dos fragmentadores;
  - en la ruta `symbol`, las constantes con nombre parecido a la consulta (`constant_chunks`), cualificadas (`Limits.maxItems`) y con hasta 4 vecinas por lado.
- **Tokens** (`tokenize.rs`): partes de `camelCase`/`PascalCase`/`snake_case` más el identificador entero, en minúsculas; letras y números van juntos (`bm25`, `k1`, `gpt2`; `bm25_k1` → bm25, k1). Las marcas combinantes quedan dentro del token (virama del hindi, tonos del tailandés).
- **Escrituras sin espacios** (`unicorn-multilingue`): chino, japonés, tailandés, laosiano, jemer y birmano se parten en palabras con ICU4X (`tokenize::segment`, diccionario y LSTM compilados adentro, +2,4 MB). Un kanji suelto es palabra; lo que es solo hiragana (partículas) no. `--words` sin patrón usa esas palabras desde 2 caracteres (`run/mod.rs::words_search`). Sin eso, una pregunta en japonés era un único término y daba salida vacía.
  - Stopwords en una sola lista, sin detectar el idioma: inglés y español, más chino, tailandés, coreano, italiano, alemán, ruso, árabe e hindi.
  - `fold` (`run/words.rs`) normaliza en cualquier escritura: NFKC (`ＡＰＩ` → `api`), quita acentos solo en latín, griego y cirílico, y en árabe saca harakat, tatweel y variantes de alef. Usa las crates de normalización que ya trae `tokenizers`. El índice y `retrieve` no lo usan, porque el regex de candidatos corre sobre el texto crudo.
  - Se midió y se descartó: bigramas propios, coincidencia parcial (subcadena, prefijo coreano), cortar oraciones en `。！？؟।`, y los 18 stemmers de `rust-stemmers` (sin mejora y 8 veces más lentos). Detalle en [bench-dev/multilingue.md](bench-dev/multilingue.md).
  - Resultado: el juego `bench/multilingue` (11 idiomas) pasó de 39 a 51 de 51 consultas con el archivo correcto primero, de 27 a 37 con la evidencia en los primeros 1.000 caracteres y de 35 a 46 con la evidencia en la salida, sin cambios en español, inglés ni código.
- **Scoring** (`score.rs`, `retrieve.rs`):
  - BM25F por campos (name 3, signature 2, doc 1.5, body 1, path 0.5; k1 1.2, b 0.75), más la cobertura IDF de los términos (0.70) y los bonos de nombre (0.15) y ruta (0.05);
  - bono de definición (0.3) o declaración (0.1) si el fragmento define un identificador de la consulta y ya es de relevancia media;
  - **proximidad:** +0.05 × la fracción de términos (desde el segundo) que aparecen en 2 líneas seguidas de código o de un comentario pegado a algo; solo archivos de código; `Query::proximity` (`admin eval --no-proximity`) la apaga para medirla;
  - tests ×0.6 y ruido (generado, vendorizado, lockfiles) ×0.5;
  - `TRY` propone identificadores reales de los 30 primeros candidatos parecidos a los términos (`suggest.rs`).
- **Relación y omisión** (superficie de herramientas, `run/analyze.rs`): sobre la salida de la herramienta, lo que comparte una palabra de `--words` (o un sinónimo o raíz suya), una zona o palabra de `--weight`, o tiene similitud semántica alta va primero; los archivos sin nada de eso se omiten desde 2 (`-- omitted N files…`), nunca todos. Detalle en [cli.md](cli.md).
- **MMR** (`mmr.rs`, λ 0.7) diversifica; `fuse.rs` es solo RRF (semántica y fusión web).
- **Expansión** (`expand.rs`): sinónimos (`synonyms.rs`) activos; `--stem` y `--prf` solo en `admin eval`.
- **Índice** (`index/`): opcional, `.unicorn/index.db` (SQLite, esquema 6), FTS5 trigram para preseleccionar archivos, incremental; los archivos desactualizados se leen del disco; si el índice es de otra versión, la superficie lee en directo. `UNICORN_INDEX_DIR` cambia su ubicación.
- **Relaciones de código** (`run/related.rs`, `unicorn-blink` paso 05): un anexo `-- related:` después de la etapa alta con las definiciones que llama el código mostrado (mismo lenguaje, no mostradas, relacionadas con la consulta por una palabra o por similitud de `blink-code-16M` ≥ 0,5) y, si la consulta nombra el símbolo del primer resultado, cuántas veces se lo llama y dónde. **No toca el ranking:** el grafo como señal de ranking se midió y se borró (abajo). Cuesta 35–75 ms; plazo propio de 400 ms. Detalle en [cli.md](cli.md).
- **Sin juicio de vigencia:** Unicorn no decide si un doc está desactualizado.

Medido en `unicorn-familiar-tools` (paso 06, sin agentes): llama.cpp 40 → 43 de 62 en el top 3 (MRR 0.591 → 0.622), repo desconocido 16 → 18 de 27; consultas ciegas del modelo 4/9 → 5/9 con `rg` y 0/9 → 4/9 con `--words` solo. El grafo de relaciones (PageRank, familias) se midió y se borró en el paso 01: bajaba la respuesta en 16 consultas y la subía en 7. Detalle en [06-ranking](../archived/2612021401-unicorn-familiar-tools/06-ranking.md) y [01-limpieza](../archived/2612021401-unicorn-familiar-tools/01-limpieza.md).
