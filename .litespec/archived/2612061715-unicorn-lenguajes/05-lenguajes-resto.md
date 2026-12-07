# 05 · Consultas del resto de los lenguajes

## Resultado

Todo lenguaje conocido que tenga una gramática usable pasa al nivel A con su consulta y su test. Los que no tienen gramática quedan registrados en la tabla como código y caen en la heurística (paso 06).

## Requiere

- **De 03:** el motor y el vocabulario, incluido `@scope` del paso 04, si ya existe. Si no, este paso lo agrega.

## Lenguajes

Mismo criterio que el paso 04: el inventario del paso 02 dice qué crate se usa. Lo que no tenga gramática que cargue y pase su test queda en B y se anota acá.

| Familia | Lenguajes y extensiones |
|---|---|
| Pedidos por el usuario | Pascal/Delphi (`.pas .pp .dpr .lpr .dfm`†), F# (`.fs .fsi .fsx`), Visual Basic .NET (`.vb`), VBA/VB6 (`.bas .cls .frm`), Fortran (`.f .f90 .f95 .f03 .f08 .for`) |
| .NET y JVM | Groovy (`.groovy .gradle` `Jenkinsfile`), Clojure (`.clj .cljs .cljc .edn`) |
| Funcionales | Haskell (`.hs`), OCaml (`.ml .mli`), Elixir (`.ex .exs`), Erlang (`.erl .hrl`), Elm (`.elm`), Gleam (`.gleam`), Common Lisp (`.lisp .cl`), Scheme y Racket (`.scm .ss .rkt`), Emacs Lisp (`.el`) |
| Sistemas | Zig (`.zig`), Nim (`.nim`), D (`.d`), Ada (`.adb .ads`), Odin (`.odin`), V (`.vv`)‡ |
| Científicos | Julia (`.jl`), R (`.r .R`), MATLAB (`.m` por contenido) |
| Scripting | Perl (`.pl .pm`), Tcl (`.tcl`), AWK (`.awk`) |
| Shaders y hardware | GLSL (`.glsl .vert .frag .comp`), HLSL (`.hlsl`), WGSL (`.wgsl`), Metal (`.metal`, con la gramática de C++), Verilog/SystemVerilog (`.v .sv .svh`), VHDL (`.vhd .vhdl`) |
| UI y componentes | QML (`.qml`), Vala (`.vala`), Vue (`.vue`) y Svelte (`.svelte`) en su bloque de script |
| Datos y otros | SQL (`.sql`: tablas, vistas, funciones y procedimientos), Protobuf (`.proto`), Thrift (`.thrift`), GraphQL (`.graphql .gql`), Solidity (`.sol`), Nix (`.nix`), HCL/Terraform (`.tf .hcl`), CMake (`.cmake` `CMakeLists.txt`), Make (`Makefile .mk`), Dockerfile |

† `.dfm` es el formulario de Delphi en texto: va como código, con `object … end` como bloque.
‡ `.v` es Verilog (paso 02), así que V solo se reconoce por `.vv`.

## Decisiones locales

- **Componentes Vue y Svelte:** se parsea solo el bloque `<script>` con la gramática de JS o TS (`lang="ts"`), y las filas se corren al número de línea real. Si la gramática del componente expone el script como `raw_text`, se usa ese rango.
- **Datos (SQL, Protobuf, GraphQL, Terraform):** las "definiciones" son las declaraciones con nombre: `CREATE TABLE x`, `message X`, `type X`, `resource "a" "b"`.
- **Sin gramática usable** (lo esperado para VB6/VBA, y posiblemente VB.NET, Pascal o Fortran si sus crates fallan): fila con `grammar: None` y el lenguaje va al paso 06. Su test pasa a ser el de la familia de sintaxis que corresponda en ese paso.

## Tareas

- [x] Una consulta y un fixture con su test por cada lenguaje que quedó en A.
- [x] Vue y Svelte: el script con desplazamiento de líneas, con su test (`lang_vue`, `lang_svelte` con `lang="ts"`).
- [x] Anotar qué lenguajes quedaron en B y por qué (abajo).

## Resultado de la aplicación

- **Nivel A (47 consultas):**
  - Pascal/Delphi, F#, firmas de F#, VB.NET, VB6, VBA, Fortran y Groovy;
  - Clojure, Haskell, OCaml e interfaces de OCaml, Elixir, Erlang, Elm y Gleam;
  - Common Lisp, Scheme, Racket, Emacs Lisp, Zig, D, Ada y Odin;
  - Julia, R, MATLAB, Perl, Tcl y AWK;
  - GLSL, HLSL, Verilog, SystemVerilog y VHDL;
  - QML, Vue y Svelte;
  - SQL, Protobuf, GraphQL, Solidity, Nix, HCL, CMake, Make y Dockerfile.
- **Al nivel B al aplicar:** Nim. `tree-sitter-nim 0.1.0` solo reconoce `proc` y `func`, y deja errores en `type` y `method`. Se sacó la crate.
- **Patrones descartados por imposibles en su gramática:** `task_body` y `protected_body` de Ada. Pascal no tiene nodo de `record` propio.
- **Código incrustado (nuevo en el motor):** `@injection.<id>` analiza el nodo con la gramática de ese lenguaje y corre sus filas. Ante dos patrones sobre el mismo nodo gana el primero (`lang="ts"` antes que JS).
- **Reglas genéricas nuevas:**
  - **Contenedores:** `message`, `service`, `contract` y `library` (Protobuf, Solidity).
  - **Atributos:** la firma de tipos (Haskell `signature`, Elm `type_annotation`) se suma al inicio de su función. Una línea `<Atributo>` de VB se salta al buscar la declaración, y `<TestMethod>` y similares marcan test.
- **Cambio de comportamiento en Rust, Dart y C# (aprobado por el usuario el 2026-12-06):** al corregir la fila final de los nodos, el chequeo de "comentario al final de la línea anterior" ya no confunde dos `///` seguidos. Ahora una definición incluye su comentario de documentación completo, como dice el contrato de `Def::start`; antes, con un `///` de varias líneas, empezaba en la declaración.
  - En los 5 archivos reales de la instantánea cambiaron 26 definiciones, todas solo en la fila de inicio (más temprano).
  - Fin, firma, símbolo, tipo y cabeceras quedan idénticos.
  - Las instantáneas se regeneraron con este cambio.
- **Validación de consultas** contra el `node-types.json` de cada gramática: se hizo con un script fuera del repo. El test `every_grammar_loads_and_every_query_compiles` cubre que compilen.

## Aceptación y verificación

- 2026-12-06: `cargo test -p unicorn-core` pasa (449 del núcleo más `syntax_snapshots` con 65 fixtures de lenguajes, ninguno vacío).

Docs: busqueda (lista de lenguajes A y B; `@injection`; firma de tipos pegada a la función; las definiciones incluyen su documentación).