# 04 · Consultas de los lenguajes principales

## Resultado

Los lenguajes más usados pasan al nivel A: cada uno tiene su consulta y un test de identificación sobre un archivo de ejemplo.

## Requiere

- **De 03:** el motor genérico y el vocabulario (`@definition.<tipo>`, `@name`, `@header`, `@test`). Agregar un lenguaje es escribir `syntax/queries/<id>.scm` y completar `query` en su fila.

## Lenguajes

Las crates salen del inventario del paso 02. Un lenguaje que allí quedó sin gramática pasa a B y se anota acá.

| Lenguaje | Extensiones | Definiciones mínimas del test |
|---|---|---|
| C | `.c` | función, struct, enum, typedef, macro de función; `#include` como cabecera |
| C++ | `.cpp .cc .cxx .hpp .hh .h .inl` | clase, método dentro y fuera de la clase (`A::f`), namespace, template, constructor |
| Objective-C | `.m .mm` | `@interface`, `@implementation`, método `-`/`+` |
| CUDA | `.cu .cuh` | `__global__` como función |
| Java | `.java` | clase, interfaz, enum, record, método, constructor; `@Test` |
| Kotlin | `.kt .kts` | clase, object, función, extensión, propiedad; `@Test` |
| Scala | `.scala .sc` | class, object, trait, def |
| C# | (paso 03) | — |
| JavaScript | `.js .jsx .mjs .cjs` | function, class, método, `const f = () =>`, `describe`/`it` como test |
| TypeScript | `.ts .tsx .mts .cts` | interfaz, type, enum, clase, función, namespace |
| Python | `.py .pyi` | def, class, método, decorador incluido en el inicio, `test_*` y `pytest` |
| Go | `.go` | func, método con receptor (`T.M`), type struct/interface; `Test*` |
| Rust | (paso 03) | — |
| PHP | `.php .phtml` | clase, interfaz, trait, función, método, namespace; HTML alrededor ignorado |
| Ruby | `.rb .rake` `Rakefile` `Gemfile` | class, module, def, `def self.x` |
| Swift | `.swift` | class, struct, protocol, extension, func |
| Lua | `.lua` | `function a.b()`, `local function` de nivel superior |
| Bash | `.sh .bash .zsh` | función |
| PowerShell | `.ps1 .psm1` | function, class |
| Dart | (paso 03) | — |

## Decisiones locales

- **Método fuera de la clase** (C++ `void A::f()`, Go `func (t *T) M()`): el símbolo es `A::f` o `T.M`, sacado del nombre calificado o del receptor que captura la consulta, aunque no haya anidamiento por rangos. La consulta captura el calificador como `@scope` (nuevo en el vocabulario, opcional); el motor lo antepone con el separador.
- **Funciones como valor** (`const f = () =>`, `f = function()`): son definiciones solo en el nivel superior o como miembro de una clase u objeto exportado.
- **TSX:** usa la variante `LANGUAGE_TSX`; `.ts` usa `LANGUAGE_TYPESCRIPT`.

## Tareas

- [x] Una consulta por lenguaje de la tabla, partiendo de su `TAGS_QUERY` cuando existe.
- [x] `@scope` en el motor (`build.rs`), cubierto por `lang_cpp` (`Canvas::zoom`), `lang_go` (receptor) y `lang_lua` (`M.add`).
- [x] Un fixture y un test por lenguaje: `tests/fixtures/syntax/lang_<id>.<ext>.fixture` y su `.outline`, revisados a mano y comparados por `outline_snapshots_match`.

## Resultado de la aplicación

- **Consultas:** `queries/{c,cpp,objc,cuda,java,kotlin,scala,javascript,typescript,tsx,python,go,php,ruby,swift,lua,bash,powershell}.scm`.
- **Reglas genéricas nuevas** (`build.rs` y `engine.rs`), que sirven a todos los lenguajes:
  - **Envoltorio con el mismo nombre y tipo:** `export class X`, `template <…> f` y los decoradores de Python quedan como una sola definición.
  - **Firma:** se corta en la primera `{` fuera de paréntesis (`Header({ title }: Props) {`), y las líneas `template <…>` se saltan.
  - **Comentario `#`:** solo si no sigue una letra; `#define` y `#include` no son comentarios.
  - **Fila final:** un nodo que termina en la columna 0 (incluye el salto de línea) termina en la fila anterior.
- **Tests por convención de nombre**, vía `@test` en la consulta:
  - `test_*` y `Test*` en Python;
  - `Test*`, `Benchmark*`, `Example*` y `Fuzz*` en Go;
  - `test*` en PHP, Swift y Scala, y `test_*` en Ruby;
  - `TEST(...)` de Google Test en C++.

## Aceptación y verificación

- El test de `FILE#name` de punta a punta para `.cpp` y `.php` pasó al paso 07.
- 2026-12-06: `cargo test -p unicorn-core` pasa (449 del núcleo más `syntax_snapshots`), con 18 fixtures de este paso.

Docs: busqueda (lista de lenguajes con gramática; reglas genéricas: envoltorio con el mismo nombre, firma, `@scope`, tests por nombre).