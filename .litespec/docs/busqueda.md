# Búsqueda y ranking

El motor ordena la salida de la herramienta que corrió la IA ([cli.md](cli.md)); `admin eval` lo mide solo. La parte semántica está en [semantica.md](semantica.md).

## Flujo

1. **Ruteo** (`query.rs`): `symbol` (1 a 3 identificadores; solo la definición), `mixed` (un identificador exacto más palabras) y `text`. La superficie de herramientas usa `text`; `ARCHIVO#nombre` usa `symbol`.
2. **Candidatos y fragmentos:** `walk.rs` recorre (filtros y [exclusiones](cli.md#salida-por-etapas-runpage-budgetrs)); `corpus.rs` carga los archivos (del disco con `content::load`, que convierte los documentos a Markdown y lee las entradas de comprimidos, o del índice más el disco para los desactualizados). `walk.rs` suma las entradas de cada comprimido como archivos virtuales (`SourceFile.inside`) con los mismos filtros; una raíz puede apuntar dentro de uno (`backup.zip/src`); `prefilter.rs` los preselecciona con el índice sin perder ninguno que el regex aceptaría; `chunk.rs` los parte.
3. **Scoring** léxico (`score.rs`, `retrieve.rs`), más la semántica si corre.
4. **Relación y omisión** sobre la salida de la herramienta (`run/analyze.rs`, abajo).
5. **MMR** (`mmr.rs`, λ 0.7) diversifica; `fuse.rs` es RRF (léxica y semántica) y el orden estable por puntaje (`sort_by_score`).
6. **Respuesta de `admin eval`** (`context.rs::build_context`): lo que entra en el presupuesto; un contenedor que no cabe sale con firma y miembros (`container.rs`). La superficie de herramientas no lo usa: arma su salida en `run/page/`.

## Ranking de la salida de la herramienta (`run/analyze.rs`)

- El motor (`neural::retrieve` en modo texto, con sinónimos) corre sobre hasta `[search] max_files` (300) archivos de la salida; si hay más, pasan los que más prometen (`Intent::promise`: la fracción de `--words` en su ruta y sus líneas encontradas, más `--weight`) y, sin `--words` ni `--weight`, los primeros. Cada línea va al fragmento con nombre que la contiene (antes que al encabezado anónimo) o queda suelta. Rutas cruzadas relativas a `cwd`.
- Puntaje = motor + `--weight` + 0.02·ln(1+coincidencias); docs × `docs_weight` (0.75) si el patrón es regex o identificador. Los globs de `--weight` se compilan una vez por consulta (`Intent::new`).
- **Relación** (`Intent::relates`): comparte una palabra de `--words`, un sinónimo (`expand.rs`) o su raíz (Snowball), o una zona o palabra de `--weight`, o tiene similitud semántica alta. El patrón no cuenta. Sin `--words` ni `--weight`, todo tiene relación.
- **Orden:** con relación primero; después puntaje; a igual puntaje, el orden de la herramienta.
- **Omisión** (`[search] omit_unrelated_from`, 2 por defecto): un archivo sin ninguna parte relacionada se omite si son 2 o más; con menos, va al final. Si nada tiene relación, no se omite nada y la búsqueda cuenta como débil. Igual con rutas (`find`, `-l`, `-c`) y con las partes de una lectura con `--words`. Excepción: la definición exacta del patrón (abajo, "Definición protegida").

## Reglas y excepciones

- **Fragmentos:**
  - Código con esquema (`syntax/`, abajo): la definición más interna, con su símbolo cualificado. Markdown y documentos convertidos (`chunk::is_markdown`) por encabezados; el resto (texto, configuración, extensiones desconocidas) por ventanas de líneas, con el símbolo aproximado de `chunk.rs::DEF_RE`.
  - Constantes de nivel superior (`const`/`static`/`#define` sin sangría) con una coincidencia en su línea, en su nombre partido (`TTL_SECS` con `ttl`) o en su comentario de encima: fragmento propio con nombre, doc y bono de definición (`constant_chunks_at_hits`).
  - En la ruta `symbol`, las constantes con nombre parecido a la consulta (`constant_chunks`), cualificadas (`Limits.maxItems`) y con hasta 4 vecinas por lado.
- **Tokens** (`tokenize.rs`): partes de `camelCase`/`PascalCase`/`snake_case` más el identificador entero, en minúsculas; letras y números juntos (`bm25`, `k1`, `gpt2`; `bm25_k1` → bm25, k1). Las marcas combinantes quedan dentro del token.
- **Escrituras sin espacios:** chino, japonés, tailandés, laosiano, jemer y birmano se parten con ICU4X (`tokenize::segment`). Un kanji suelto es palabra; lo que es solo hiragana no. `--words` sin patrón usa esas palabras desde 2 caracteres (`run/mod.rs::words_search`).
  - Stopwords en una sola lista, sin detectar idioma: inglés, español, chino, tailandés, coreano, italiano, alemán, ruso, árabe e hindi.
  - `fold` (`tokenize.rs`, con `fold_tokens` y `squeeze`): NFKC, quita acentos solo en latín, griego y cirílico; en árabe saca harakat, tatweel y variantes de alef. El índice y `retrieve` no lo usan (el regex de candidatos corre sobre el texto crudo).
  - No se usan (miden peor): bigramas, coincidencia parcial, cortar oraciones en `。！？؟।` y los stemmers de `rust-stemmers` ([resultados antiguos](benchmarks.md#resultados-antiguos)).
- **Scoring:**
  - BM25F por campos (name 3, signature 2, doc 1.5, body 1, path 0.5; k1 1.2, b 0.75), más cobertura IDF (0.70) y bonos de nombre (0.15) y ruta (0.05).
  - Bono de definición (0.3) o declaración (0.1) si el fragmento define un identificador de la consulta y ya es de relevancia media.
  - Proximidad: +0.05 × la fracción de términos (desde el segundo) en 2 líneas seguidas de código o de un comentario pegado a algo; solo código. `admin eval --no-proximity` la apaga y entonces no se calcula.
  - Tests × `test_weight` (0.6) y ruido (generado, vendorizado, lockfiles) × `noise_weight` (0.5), de `[search]` vía `Query::weights`; `admin eval` usa los valores por defecto.
  - `TRY` propone identificadores reales de los 30 primeros candidatos parecidos (`suggest.rs`).
- **Definición protegida** (`rank_lines`, `Intent::set_exact`): si la IA escribió un único patrón que es un identificador completo (no armado con `--words`, ni regex con alternativas, `-v` o `-f`), la línea de un archivo omitido que lo declara con valor o cuerpo (`definition::pattern` + `has_body`) vuelve como bloque de una línea detrás del mejor resultado. Una sola, solo si no hay otra visible, con la sensibilidad a mayúsculas de la herramienta (`builtin::single_pattern`). `OLD_TTL_SECS` no es `TTL_SECS`.
- **Patrón escrito** (`run/builtin/search.rs::written`): la única lectura de dónde está el patrón en `rg`, `grep`, `git grep`, `Select-String` y `findstr` (`-e`/`-Pattern`/`/c:`, primer posicional, `-f`/`/g:` o ninguno con `rg --files`). La usan el ranking (`run::patterns`), `words_search`, el motor interno con su alcance y `parse_findstr`. Con `-f` las rutas siguen siendo el alcance y el motor interno responde con un error, porque no lee el archivo de patrones.
- **Expansión** (`expand.rs`): sinónimos (`synonyms.rs`) activos; `--stem` y `--prf` solo en `admin eval`.
- **Índice** (`index/`): opcional, `.unicorn/index.db` (SQLite, esquema 8), FTS5 trigram para preseleccionar archivos, incremental (tamaño y fecha; un archivo que no se pudo leer se reintenta en cada actualización); lo desactualizado se lee del disco; con otra versión, la superficie lee en directo. `UNICORN_INDEX_DIR` lo mueve.
- **Relaciones de código** (`run/related.rs`): solo el anexo `-- related:` ([cli.md](cli.md)); 35–75 ms con plazo de 400 ms. **No toca el ranking:** el grafo como señal mide peor.
- **Sin juicio de vigencia:** Unicorn no decide si un doc está desactualizado.

## Estructura del código (`syntax/`)

`syntax::outline(ruta, texto)` da las definiciones de un archivo de código (nombre, símbolo cualificado, tipo, firma, filas con su documentación, test) y sus bloques de cabecera. Lo usan los fragmentos, `ARCHIVO#nombre`, la ruta `symbol`, el bono de definición y el índice. Hay tres niveles, y cada archivo cae al siguiente si el anterior no encuentra nada:

1. **Gramática + consulta** (`engine.rs`): tree-sitter arma el árbol y `queries/<id>.scm` marca las definiciones con un vocabulario común:
   - `@definition.<tipo>` sobre el nodo completo y `@name` sobre su nombre;
   - `@scope` para un calificador escrito en la definición (`A::f`, el receptor de Go);
   - `@test` sobre una definición que es test;
   - `@header` sobre imports y constantes de nivel superior;
   - `@injection.<id>` para código de otro lenguaje (el `<script>` de Vue y Svelte).
2. **Heurística universal** (`heuristic.rs`), para el código sin gramática:
   - **Línea de definición:** una palabra clave de definición, sin distinguir mayúsculas, o la forma `tipo nombre(…) {` de C.
   - **Fin del bloque:** llaves, `end…` a la misma indentación, o el final de la indentación.
   - **Límites:** no reconoce una definición cuyo nombre esté en otra línea, y un `{` que no abre el cuerpo (los pragmas de Nim) corta el bloque.
3. **Sin esquema:** texto y configuración van por ventanas.

**Reglas genéricas** (`build.rs`), las mismas para todos los lenguajes:
- **Anidamiento:** el anidamiento por rangos da el símbolo (`Clase.metodo`, `Tipo::fn` con el separador de la fila).
- **Métodos:** una función dentro de un tipo (`TYPE_KINDS`) es `method`.
- **Locales:** lo que está dentro de algo que no es contenedor (el cuerpo de una función) no cuenta.
- **Envoltorios:** con el mismo nombre y tipo (`export class X`, decoradores, `template <…>`) dejan una sola definición.
- **Inicio de la definición:** incluye comentarios, atributos y la firma de tipos pegada (Haskell, Elm).
- **Firma:** la primera línea de la declaración, hasta la `{` del cuerpo.
- **Tests:** atributos comunes (`#[test]`, `[Fact]`, `<TestMethod>`, `@Test`, `@pytest`) o una función de nivel superior que arma una suite (`test(`, `describe(`).

**Tabla de lenguajes** (`langs.rs`): es la única fuente de qué lenguaje es un archivo (nombre exacto, extensión o shebang; `.m` por contenido) y de `chunk::is_code`, que elige el modelo Blink. Las gramáticas van compiladas en el binario, y solo entran crates que dependen de `tree-sitter-language`: cargo no admite dos runtimes de tree-sitter.
- **Con gramática (68):** `rust`, `c_sharp`, `dart`, `c`, `cpp`, `objc`, `cuda`, `java`, `kotlin`, `scala`, `javascript`, `typescript`, `tsx`, `python`, `go`, `php`, `ruby`, `swift`, `lua`, `bash`, `powershell`, `pascal`, `fsharp`, `fsharp_signature`, `vbnet`, `vb6`, `vba`, `fortran`, `groovy`, `clojure`, `haskell`, `ocaml`, `ocaml_interface`, `elixir`, `erlang`, `elm`, `gleam`, `commonlisp`, `scheme`, `racket`, `elisp`, `zig`, `d`, `ada`, `odin`, `julia`, `r`, `matlab`, `perl`, `tcl`, `awk`, `glsl`, `hlsl`, `verilog`, `systemverilog`, `vhdl`, `qml`, `vue`, `svelte`, `sql`, `proto`, `graphql`, `solidity`, `nix`, `hcl`, `cmake`, `make`, `dockerfile`.
- **Con heurística (24):** `nim`, `wgsl`, `thrift`, `vala`, `vbscript`, `asm`, `cobol`, `batch`, `crystal`, `haxe`, `coffeescript`, `purescript`, `reason`, `raku`, `hack`, `fish`, `autohotkey`, `abap`, `plsql`, `smalltalk`, `prolog`, `apex`, `just`, `delphi_form`. Hay dos motivos: no hay gramática que cargue en el runtime (WGSL y Thrift piden uno viejo), o la que hay no pasa su test (Nim).

**Agregar un lenguaje:**
1. Una fila en `langs.rs`.
2. La consulta en `queries/<id>.scm`, partiendo de la `TAGS_QUERY` de su crate si la trae.
3. Un ejemplo `crates/unicorn-core/tests/fixtures/syntax/lang_<id>.<ext>.fixture`.
4. Mirar el árbol y la salida con `cargo run -p unicorn-core --example syntax_tree -- ARCHIVO --tree`.
5. Guardar la instantánea con `UNICORN_BLESS=1 cargo test -p unicorn-core --test syntax_snapshots`, revisarla y versionarla.

`every_grammar_loads_and_every_query_compiles` verifica que todas las gramáticas carguen y todas las consultas compilen. `outline_snapshots_match` compara el esquema de cada ejemplo con su instantánea.
