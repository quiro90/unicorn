# 06 · Heurística universal para código sin gramática

## Resultado

Un archivo que la tabla reconoce como código pero no tiene gramática usable produce un `Outline` aproximado: definiciones con nombre, tipo general, rango del bloque, firma, anidamiento y marca de test. `FILE#name`, `--mode symbol`, el bono a las definiciones y el índice lo usan igual que el de tree-sitter.

## Requiere

- **De 02:** la tabla, con `class: Code` y `grammar: None`.

El nivel B no depende de los pasos 03 a 05: produce el mismo `Outline` público.

## Decisiones locales

- **Archivo nuevo:** `syntax/heuristic.rs`. `syntax::outline` lo usa cuando el lenguaje no tiene gramática, o cuando la consulta no encontró nada en un archivo de código.
- **Línea de definición:** una línea es candidata si cumple una de estas reglas. No se distinguen mayúsculas de minúsculas, porque Pascal, VB, Fortran y SQL no las distinguen.
  1. Una palabra clave de definición seguida de un identificador. La lista es universal y se puede ampliar: `function`, `func`, `fn`, `def`, `sub`, `procedure`, `method`, `class`, `struct`, `interface`, `trait`, `enum`, `type`, `module`, `namespace`, `package`, `unit`, `program`, `subroutine`, `object`, `record`, `impl`, `macro`, `property`, `constructor`, `proc`, `template`, `actor`, `protocol`, `extension` y `union`. `let` y `const` quedan afuera, porque son valores (revisado al aplicar). Antes pueden ir modificadores (`public`, `private`, `static`, `export`, `async`, `pub`, `override`, `virtual`, `abstract`, `partial`, `friend`, `shared`…).
  2. Un identificador seguido de `(` que abre un bloque en esa línea o en la siguiente (`{`, `:` al final, `=` al final, `begin`, `then`, `do`). Cubre `int foo(...) {` en C y similares. Se excluyen las palabras de control (`if`, `for`, `while`, `switch`, `catch`, `return`…).
- **Fin del bloque:** el primero de estos criterios que aplique.
  - **Llaves:** balance de `{}`, ignorando strings y comentarios de una línea comunes (`//`, `#`, `--`, `'` para VB).
  - **Cierre por palabra:** `begin … end`, `X … End X` o `end X` (VB, Fortran, Ada, Ruby, Lua), apareando aperturas y cierres anidados.
  - **Indentación:** la siguiente línea no vacía con indentación menor o igual que la de la definición.
- **Tipo general:** sale de la palabra clave; se normalizan `sub`, `procedure` y `subroutine` a `function`, `unit` y `package` a `module`, y así. Una función dentro de un tipo es `method` (regla genérica del spec).
- **Fuera de B:** extensiones desconocidas, texto y configuración siguen en `window_chunks`, con su símbolo aproximado de hoy (`chunk.rs::DEF_RE`, sin cambios). Revisado al aplicar: el plan era darles la lista de B, pero B no distingue mayúsculas y suma `package`, `unit`, `program` y `type`. En prosa (`.txt`, logs) eso daría símbolos falsos ("Package delivered"), así que B queda solo para archivos que la tabla reconoce como código.

## Tareas

- [x] `syntax/heuristic.rs` con las reglas de línea y de bloque.
- [x] `syntax::outline` cae a B cuando el lenguaje no tiene gramática o la consulta no encontró nada. `DEF_RE` sigue solo en las ventanas (ver la revisión de arriba); no hay código duplicado.
- [x] Los tests actuales que usan `a.kt` como "extensión sin gramática" (`heuristic_window_expands_to_impl_and_names_symbol`, `symbol_fallback_upwards`) pasan a una extensión sin lenguaje o a una fila de prueba sin gramática. Lo que verifican no cambia.
- [x] Un test por familia, con un lenguaje de prueba sin gramática:
  - llaves (estilo C, con `int foo(int a) {`);
  - `begin`/`end` (estilo Pascal);
  - `Sub … End Sub` y `Function … End Function` (estilo VB);
  - `subroutine … end subroutine` (estilo Fortran);
  - indentación (estilo Python o F#);
  - anidamiento (método dentro de clase en cada familia que lo permite).

## Aceptación

- **Ejemplo:** en un lenguaje sin gramática (VB6 ya tiene; se prueba con la heurística directa), `Public Function Total(x As Integer) As Integer … End Function` dentro de `Class Factura … End Class` da `Factura.Total` con tipo `method`, su rango completo y la firma `Public Function Total(x As Integer) As Integer`.

## Resultado de la aplicación

- **`syntax/heuristic.rs`:**
  - **Detección de la línea:** `KEYWORD_DEF` (palabra clave con modificadores, sin distinguir mayúsculas) y `CALL_DEF` (estilo C, solo si abre `{` en la línea o en la siguiente; `NOT_DEF` excluye `if`/`return`…).
  - **Fin del bloque:** `brace_end` (llaves, sin contar strings ni `//`) o `word_or_indent_end` (`end…` a la misma indentación; `CONTINUES` deja pasar `var`/`begin`/`else`…).
  - **Comentarios previos** con `skip_line`, y cabeceras de importación de nivel superior.
  - **Calificador:** `A::f` lo usa como `@scope`.
- **Tests (en `heuristic.rs`):**
  - `braces_c_style`, `braces_with_nesting`, `begin_end_pascal_style`, `end_sub_vb_style_with_class` (el ejemplo de aceptación: `Factura.Total`, `method`, con su firma), `end_keyword_fortran_style` e `indentation_python_style`;
  - `local_functions_are_not_definitions` y `calls_and_control_flow_are_not_definitions`.
- **Fixture real de B:** `lang_nim.nim`, que da `add`, `square`, `draw` y `twice`. Límite conocido: `type X* = object` en otra línea no se reconoce, y un pragma `{.base.}` corta el bloque en esa línea.

## Aceptación y verificación

- 2026-12-06: `cargo test -p unicorn-core` pasa (457 del núcleo, `syntax_snapshots` con Nim, 20 de `web_sources`).

Docs: busqueda (nivel B: qué reconoce, cómo cierra bloques, límites; las ventanas de texto conservan `DEF_RE`).