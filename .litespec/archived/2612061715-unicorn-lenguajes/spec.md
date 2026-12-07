# Estructura de código para cualquier lenguaje

Estado del cambio: **done**. Archivo autorizado por el usuario el 2026-12-06 («te parece archivar si esta todo? ajustamos a futuro»); archivado el 2026-12-06. Iniciado el 2026-12-06. Explore confirmado el 2026-12-06. Implementación autorizada por el usuario el 2026-12-06 («Sí, aplicalo»: todos los pasos, desde el 01).

## Objetivo

Hoy solo Rust, Dart y C# tienen estructura: una gramática de tree-sitter y un clasificador escrito a mano para cada uno (`syntax.rs::classify_rust`, `classify_dart`, `classify_csharp`). El resto del código cae en un regex de definiciones (`chunk.rs::DEF_RE`) y en ventanas por indentación. Unicorn tiene que entender el código que le mande la IA en cualquier lenguaje, no solo en los del autor.

Resultado: definiciones (función, método, clase, interfaz, módulo, constante…) con su nombre completo, firma, fragmento completo y marca de test para la mayor cantidad de lenguajes posible, con el mismo vocabulario para todos. Hay tres niveles:

- **A. Exacto:** gramática de tree-sitter más una consulta `.scm` por lenguaje que traduce sus nodos a etiquetas generales. Un solo motor genérico lee esas etiquetas. Agregar un lenguaje es agregar datos (una fila de la tabla y una consulta), no código.
- **B. Aproximado:** código de un lenguaje sin gramática usable. Una heurística universal arma el mismo esquema con bloques por llaves, `begin`/`end`, `X … End X` o indentación.
- **C. Texto:** Markdown, documentos, logs, configuraciones y extensiones desconocidas siguen por el camino de hoy.

Cada archivo cae al nivel siguiente si el anterior falla o no encuentra nada, así que nunca sale peor que hoy.

## Acuerdo (Explore)

El usuario pidió, el 2026-12-06:
- **Análisis general de lenguajes:** «tiene que analizar lo que envíe la IA ni más ni menos», con Pascal, C, C++, PHP, F, F#, Visual Basic y código GTK/Qt como ejemplos, porque «importa que el software sea general».
- **Niveles:** confirmó los tres (A, B y C).
- **El spec:** «abarquemos la mayor cantidad de lenguajes posibles conocidos… puedes utilizar helpers o métodos… hagamos el litespec».

Decisiones:
- **Tamaño y compilación:** no son restricción si la ganancia está justificada. El criterio es la **fiabilidad** de la identificación.
- **Un lenguaje entra al nivel A** solo si su gramática compila con el resto, carga en el runtime `tree-sitter 0.27` y pasa su test de identificación. Si no, queda en B hasta que haya una gramática buena.
- **Gramáticas compiladas en el binario:** se descarta `tree-sitter-language-pack`, que descarga los parsers en tiempo de ejecución. Eso contradice «preguntar antes de descargar», funcionar sin red y no ejecutar binarios bajados. Las crates de gramáticas modernas dependen de `tree-sitter-language` y no de una versión del runtime (verificado en lib.rs con `tree-sitter-fsharp` el 2026-12-06).
- **Origen de las gramáticas:** primero crates.io; si no hay crate, dependencia `git` fijada a un commit (`rev`), revisando el contenido de esa versión al agregarla. Sin vendorizar fuentes.
- **Consultas propias, en el repo:** `syntax/queries/<lang>.scm` con `include_str!`. Se toman como base las `TAGS_QUERY` de cada crate cuando existen, pero no se usan en tiempo de ejecución, porque hay que completarlas (cabeceras, tests, nombres) y fijar su comportamiento con tests.
- **Variables:** solo cuentan las de nivel superior o de tipo (constantes, campos y propiedades: cabecera o definición). Las locales no son definiciones, igual que hoy.
- **GTK y Qt** son bibliotecas, no lenguajes: se cubren por C, C++, Python y Vala. Qt suma QML. Los `.ui` son XML y van como texto (C).
- **«F»:** se interpreta como Fortran.

## Diseño compartido

- **Módulo:** `syntax.rs` pasa a ser `syntax/`. Los tipos públicos `Outline`, `Def`, `Structure` y `outline(path, text)` quedan con la misma forma para sus consumidores (`chunk.rs`, `retrieve.rs`, `index/`).
- **Tabla de lenguajes:** `syntax/langs.rs` es la única fuente de qué lenguaje es un archivo. Cada fila tiene id, extensiones, nombres de archivo, intérpretes de shebang, gramática (opcional), consulta (opcional) y separador del símbolo (`::` o `.`). De esa tabla salen `lang_for` y `chunk::is_code`, que también decide el modelo Blink (`neural.rs::Model::of_path`). `CODE_EXTS` desaparece.
- **Vocabulario de la consulta:**
  - `@definition.<tipo>` sobre el nodo completo y `@name` sobre su nombre. Es la convención de `tags.scm`. El tipo es el sufijo tal cual (`fn`, `function`, `class`, `impl`, `property`…).
  - `@header` para imports, using, include, package y constantes de nivel superior.
  - `@test` (opcional) marca la definición como test.
- **Reglas genéricas del motor:** son las de hoy, escritas una sola vez.
  - **Anidamiento por rangos:** el padre es la definición más interna que contiene a otra, y el símbolo se arma con los nombres de los padres y el separador.
  - **Funciones dentro de un tipo** (`class`, `struct`, `interface`, `trait`, `impl`, `enum`, `record`, `mixin`, `extension`, `object`, `union`): `function` o `fn` pasa a `method`.
  - **Definiciones locales:** una definición dentro del cuerpo de una función o método se descarta.
  - **Atributos y comentarios:** los contiguos que preceden a la definición amplían su inicio. Un nodo cuenta como atributo si su tipo contiene `attribute`, `annotation` o `decorator`.
  - **Firma:** la primera línea de la declaración, cortada en `{`, como máximo 100 caracteres.
  - **Nombre:** sin genéricos, punteros ni ruta (`impl<T> a::B<T>` da `B`).
  - **Tests:** ruta de test, marcadores de atributo comunes a todos los lenguajes (`#[test]`, `cfg(test)`, `[Fact]`, `[Test]`, `@Test`, `@pytest…`), la captura `@test`, y una función de nivel superior que llama a `test(`, `group(`, `describe(` o `it(`.
  - **Cabeceras:** las contiguas de nivel superior se agrupan; un nodo de más de 12 líneas no entra.
- **Nivel B:** produce un `Outline` (aproximado) con el mismo contrato, así `FILE#name`, `--mode symbol`, el bono a las definiciones y el índice funcionan igual. Solo se aplica a archivos que la tabla reconoce como código. Lo desconocido sigue en ventanas.

## Continuidad

- **replace:**
  - `syntax.rs` (clasificadores a mano y `lang_for` por `if`) pasa a `syntax/`: tabla, motor por consultas y consultas.
  - `chunk.rs::CODE_EXTS` y `is_code` pasan a la tabla de lenguajes.
- **preserve:**
  - las ventanas de texto y de extensiones desconocidas, con su símbolo por `chunk.rs::DEF_RE` (revisado en el paso 06);
  - lo que hoy se obtiene de Rust, Dart y C# (definiciones, símbolos, tipos, firmas, tests y cabeceras): idéntico, comprobado con la instantánea del paso 01;
  - los tests de `chunk.rs`, `retrieve.rs` y `context/`;
  - el camino de Markdown, documentos y ventanas para texto;
  - la forma de los tipos públicos de `syntax`.
- **extend:** el modelo Blink de código cubre todos los lenguajes de la tabla. Algunas extensiones que hoy van al modelo de texto (`.pas`, `.vb`, `.fs`, `.f90`…) pasan al de código.
- **Compatibilidad:** `breaking-approved` solo para el índice. `SCHEMA_VERSION` sube y el índice se reconstruye, sin migración (AGENTS.md). Los demás contratos (salida de la CLI, `FILE#name`, `--mode symbol`) se preservan.

## Aceptación global

- Para cada lenguaje del nivel A, un archivo de ejemplo chico produce las definiciones esperadas con su símbolo completo, tipo, firma y marca de test. Hay un test por lenguaje, y otro que verifica que todas las gramáticas de la tabla cargan.
- La instantánea de Rust, Dart y C# del paso 01 sale idéntica después del cambio.
- Un archivo de un lenguaje sin gramática, por ejemplo `.xyz` registrado como código en un test, produce definiciones aproximadas con su nombre para cada familia de sintaxis: llaves, `begin`/`end`, `Sub … End Sub` e indentación.
- `unicorn cat archivo.pas#NombreProc` (y lo mismo en `.cpp`, `.php`, `.vb`, `.fs`) devuelve la definición.
- Pasa la verificación de AGENTS.md (Rust; el Manager y el frontend no cambian).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Instantánea del esquema actual de Rust, Dart y C#](01-instantanea.md) | — | done |
| 02 | [Tabla de lenguajes, detección y gramáticas que cargan](02-tabla-lenguajes.md) | — | done |
| 03 | [Motor genérico por consultas; Rust, Dart y C# migrados](03-motor-consultas.md) | 01, 02 | done |
| 04 | [Consultas de los lenguajes principales](04-lenguajes-principales.md) | 03 | done |
| 05 | [Consultas del resto de los lenguajes](05-lenguajes-resto.md) | 03 | done |
| 06 | [Heurística universal para código sin gramática](06-heuristica-universal.md) | 02 | done |
| 07 | [Integración: índice, documentación y medición](07-integracion.md) | 04, 05, 06 | done |

## Verificación global

- 2026-12-06, Windows:
  - `cargo fmt --all --check` y `cargo clippy --workspace --all-targets -- -D warnings` limpios;
  - `cargo test --workspace` pasa: 458 del núcleo, `syntax_snapshots` con 66 lenguajes más Rust, Dart y C#, 20 de `web_sources` y 34 de la CLI.
- La aceptación global se cumple. Las pruebas de punta a punta de `ARCHIVO#nombre` están en `cli.rs` (Pascal, C++, PHP, VB.NET y VBScript por la heurística).
- **Aprobado por el usuario (2026-12-06):** las definiciones de Rust, Dart y C# ahora incluyen todo su comentario `///` de varias líneas (paso 05). Es un cambio de comportamiento: está aplicado y las instantáneas se regeneraron.
- **Pendiente (en `docs/index.md`):** medir con las pruebas automatizadas con agentes cómo se comporta en proyectos reales de otros lenguajes, el tamaño del binario en release y las búsquedas con `bench/`.
- **Árbol compartido:** durante la aplicación, otra sesión editaba `config.rs`, `sources/` e `installer/`. Este spec no tocó esos archivos; el build estuvo roto un rato por esos cambios en curso.
