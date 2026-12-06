# Búsqueda y ranking

El motor ordena la salida de la herramienta que corrió la IA ([cli.md](cli.md)); `admin eval` lo mide solo. La parte semántica está en [semantica.md](semantica.md).

## Flujo

1. **Ruteo** (`query.rs`): `symbol` (1 a 3 identificadores; solo la definición), `mixed` (un identificador exacto más palabras) y `text`. La superficie de herramientas usa `text`; `ARCHIVO#nombre` usa `symbol`.
2. **Candidatos y fragmentos:** `walk.rs` recorre (filtros y exclusiones fijas); `corpus.rs` carga los archivos (del disco con `content::load`, que convierte los documentos a Markdown y lee las entradas de comprimidos, o del índice más el disco para los desactualizados). `walk.rs` suma las entradas de cada comprimido como archivos virtuales (`SourceFile.inside`) con los mismos filtros; una raíz puede apuntar dentro de uno (`backup.zip/src`); `prefilter.rs` los preselecciona con el índice sin perder ninguno que el regex aceptaría; `chunk.rs` los parte.
3. **Scoring** léxico (`score.rs`, `retrieve.rs`), más la semántica si corre.
4. **Relación y omisión** sobre la salida de la herramienta (`run/analyze.rs`, abajo).
5. **MMR** (`mmr.rs`, λ 0.7) diversifica; `fuse.rs` es RRF (semántica y fusión web) y el orden estable por puntaje (`sort_by_score`).
6. **Respuesta de `admin eval`** (`context.rs::build_context`): lo que entra en el presupuesto; un contenedor que no cabe sale con firma y miembros (`container.rs`). La superficie de herramientas no lo usa: arma su salida en `run/page.rs`.

## Ranking de la salida de la herramienta (`run/analyze.rs`)

- El motor (`neural::retrieve` en modo texto, con sinónimos) corre sobre hasta `[search] max_files` (300) archivos de la salida; cada línea va al fragmento con nombre que la contiene (antes que al encabezado anónimo) o queda suelta. Rutas cruzadas relativas a `cwd`.
- Puntaje = motor + `--weight` + 0.02·ln(1+coincidencias); docs × `docs_weight` (0.75) si el patrón es regex o identificador. Los globs de `--weight` se compilan una vez por consulta (`Intent::new`).
- **Relación** (`Intent::relates`): comparte una palabra de `--words`, un sinónimo (`expand.rs`) o su raíz (Snowball), o una zona o palabra de `--weight`, o tiene similitud semántica alta. El patrón no cuenta. Sin `--words` ni `--weight`, todo tiene relación.
- **Orden:** con relación primero; después puntaje; a igual puntaje, el orden de la herramienta.
- **Omisión** (`[search] omit_unrelated_from`, 2 por defecto): un archivo sin ninguna parte relacionada se omite si son 2 o más; con menos, va al final. Si nada tiene relación, no se omite nada y la búsqueda cuenta como débil. Igual con rutas (`find`, `-l`, `-c`) y con las partes de una lectura con `--words`. Excepción: la definición exacta del patrón (abajo, "Definición protegida").

## Reglas y excepciones

- **Fragmentos:**
  - Rust, C# y Dart con tree-sitter (`syntax.rs`): la definición más interna, con su símbolo cualificado. Markdown y documentos convertidos (`chunk::is_markdown`) por encabezados; el resto por ventanas de líneas.
  - Constantes de nivel superior (`const`/`static`/`#define` sin sangría) con una coincidencia en su línea, en su nombre partido (`TTL_SECS` con `ttl`) o en su comentario de encima: fragmento propio con nombre, doc y bono de definición (`constant_chunks_at_hits`).
  - En la ruta `symbol`, las constantes con nombre parecido a la consulta (`constant_chunks`), cualificadas (`Limits.maxItems`) y con hasta 4 vecinas por lado.
- **Tokens** (`tokenize.rs`): partes de `camelCase`/`PascalCase`/`snake_case` más el identificador entero, en minúsculas; letras y números juntos (`bm25`, `k1`, `gpt2`; `bm25_k1` → bm25, k1). Las marcas combinantes quedan dentro del token.
- **Escrituras sin espacios:** chino, japonés, tailandés, laosiano, jemer y birmano se parten con ICU4X (`tokenize::segment`). Un kanji suelto es palabra; lo que es solo hiragana no. `--words` sin patrón usa esas palabras desde 2 caracteres (`run/mod.rs::words_search`).
  - Stopwords en una sola lista, sin detectar idioma: inglés, español, chino, tailandés, coreano, italiano, alemán, ruso, árabe e hindi.
  - `fold` (`tokenize.rs`, con `fold_tokens` y `squeeze`): NFKC, quita acentos solo en latín, griego y cirílico; en árabe saca harakat, tatweel y variantes de alef. El índice y `retrieve` no lo usan (el regex de candidatos corre sobre el texto crudo).
  - No se usan (miden peor): bigramas, coincidencia parcial, cortar oraciones en `。！？؟।` y los stemmers de `rust-stemmers` ([bench/dev/multilingue.md](../../bench/dev/multilingue.md)).
- **Scoring:**
  - BM25F por campos (name 3, signature 2, doc 1.5, body 1, path 0.5; k1 1.2, b 0.75), más cobertura IDF (0.70) y bonos de nombre (0.15) y ruta (0.05).
  - Bono de definición (0.3) o declaración (0.1) si el fragmento define un identificador de la consulta y ya es de relevancia media.
  - Proximidad: +0.05 × la fracción de términos (desde el segundo) en 2 líneas seguidas de código o de un comentario pegado a algo; solo código. `admin eval --no-proximity` la apaga y entonces no se calcula.
  - Tests × `test_weight` (0.6) y ruido (generado, vendorizado, lockfiles) × `noise_weight` (0.5), de `[search]` vía `Query::weights`; `admin eval` usa los valores por defecto.
  - `TRY` propone identificadores reales de los 30 primeros candidatos parecidos (`suggest.rs`).
- **Definición protegida** (`rank_lines`, `Intent::set_exact`): si la IA escribió un único patrón que es un identificador completo (no armado con `--words`, ni regex con alternativas, `-v` o `-f`), la línea de un archivo omitido que lo declara con valor o cuerpo (`definition::pattern` + `has_body`) vuelve como bloque de una línea detrás del mejor resultado. Una sola, solo si no hay otra visible, con la sensibilidad a mayúsculas de la herramienta (`builtin::single_pattern`). `OLD_TTL_SECS` no es `TTL_SECS`.
- **Expansión** (`expand.rs`): sinónimos (`synonyms.rs`) activos; `--stem` y `--prf` solo en `admin eval`.
- **Índice** (`index/`): opcional, `.unicorn/index.db` (SQLite, esquema 6), FTS5 trigram para preseleccionar archivos, incremental; lo desactualizado se lee del disco; con otra versión, la superficie lee en directo. `UNICORN_INDEX_DIR` lo mueve.
- **Relaciones de código** (`run/related.rs`): solo el anexo `-- related:` ([cli.md](cli.md)); 35–75 ms con plazo de 400 ms. **No toca el ranking:** el grafo como señal mide peor.
- **Sin juicio de vigencia:** Unicorn no decide si un doc está desactualizado.
