# 03 · Motor genérico por consultas; Rust, Dart y C# migrados

## Resultado

`syntax::outline` arma el esquema de cualquier lenguaje con gramática corriendo su consulta `.scm` y aplicando las reglas genéricas del spec. Rust, Dart y C# pasan a consultas, y los clasificadores a mano se borran. La instantánea del paso 01 sale idéntica.

## Requiere

- **De 01:** el test `outline_snapshots_match` y sus `.outline`.
- **De 02:** `langs::lang_for(path, first_line) -> Option<&'static LangDef>`, con `grammar`, `query` y `sep`.

## Decisiones locales

- **Archivos:**
  - `syntax/mod.rs`: tipos públicos y `outline`, que mantienen su forma actual;
  - `syntax/engine.rs`: corre la consulta (`tree_sitter::Query`, `QueryCursor`) y construye las definiciones;
  - `syntax/queries/{rust,dart,c_sharp}.scm`.
- **Construcción:**
  1. Se juntan las capturas `@definition.*`, cada una con el `@name` y el `@test` de su match.
  2. Se ordenan por inicio y, a igual inicio, por tamaño de mayor a menor. Si dos capturas tienen el mismo nodo, gana el primer patrón de la consulta.
  3. Se apilan por contención de rangos para encontrar el padre.
  4. Se aplican las reglas genéricas del spec: método dentro de un tipo, descarte de las definiciones locales, atributos y comentarios precedentes (la lógica actual de `leading` y `skip_line`), firma, normalización del nombre y tests.
- **`has_children`, `members_of` y el orden en `defs`:** se mantienen (los padres antes que sus hijos).
- **Casos de hoy que pasan a la consulta:**
  - **Rust:** `mod` sin cuerpo es cabecera, no definición; el nombre de `impl` sale del campo `type`, normalizado por la regla genérica.
  - **Dart:** el nombre sale del primer `*_signature`; una extensión sin nombre se llama `extension` (la consulta captura la palabra clave como `@name`).
  - **C#:** el campo de nivel superior es cabecera; namespace y file-scoped namespace no son definiciones, y sus hijos son de nivel superior para las cabeceras.
- **Un caso que una consulta no pueda expresar** se resuelve con una regla genérica nueva, no con código por lenguaje. Si no hay regla genérica posible, se anota acá antes de agregar una excepción.
- **Rendimiento:** la `Query` se compila una vez por lenguaje (`LazyLock` por fila) y el `Parser` se reutiliza por hilo.

## Tareas

- [x] `syntax/` con el motor y las tres consultas; se borran `classify_rust`, `classify_dart`, `classify_csharp`, `dart_sig` y `Class`.
- [x] Reglas genéricas de test, que reemplazan a `CS_TEST_ATTR`, `DART_TEST_CALL` y `attr_test`.
- [x] `outline_snapshots_match` idéntico; los tests de `chunk.rs` con `a.rs`, `a.dart` y `a.cs` sin cambios.
- [x] Anidamiento, método dentro de un tipo y descarte de una función local: los cubre `cases.rs` de la instantánea (`helper` dentro de `norm` no aparece; métodos de `impl` y `trait`; `mod geometry`); `names_drop_generics_pointers_and_paths` cubre la normalización del nombre.

## Resultado de la aplicación

- **Archivos:**
  - `syntax/mod.rs`: tipos públicos, `outline`, y los contenedores `TYPE_KINDS` y `MODULE_KINDS`;
  - `syntax/engine.rs`: consulta → `Raw`, comentarios y atributos previos, cabeceras, `debug_tree`;
  - `syntax/build.rs`: reglas genéricas (anidamiento, `kind_in`, `decl_row`, firma, `TEST_MARKER`, `TEST_CALL`, `is_comment_line`);
  - `queries/{rust,dart,c_sharp}.scm`.
- **Cabeceras:** son las capturas `@header` que no quedan dentro de una definición. Los comentarios cuentan si están en la raíz o al nivel de alguna cabecera. Reemplaza a `collect_top`, que recorría los namespaces de C#.
- **Firma y declaración:** ahora saltan también comentarios de otros estilos (`#`, `--`, `;`, `'`, `%`, `!`, `(*`). Para Rust, Dart y C# no cambia nada (instantánea idéntica).
- **Rendimiento:** la consulta se compila una vez por lenguaje (`OnceLock` por fila). El `Parser` se crea por archivo, como antes.

## Aceptación y verificación

- 2026-12-06: `cargo test -p unicorn-core` pasa: 441 del núcleo, `syntax_snapshots`, 17 de `web_sources`. Las 9 instantáneas son idénticas sin regenerarlas.
- No queda `match node.kind()` por lenguaje en `syntax/`.

Docs: busqueda (vocabulario de las consultas `@definition.<tipo>`, `@name`, `@scope`, `@test` y `@header`; reglas genéricas de `build.rs`; agregar un lenguaje = fila + consulta + fixture).