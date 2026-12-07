# 02 · Tabla de lenguajes, detección y gramáticas que cargan

## Resultado

`syntax/langs.rs` (nuevo) es la única tabla de lenguajes. Todas las gramáticas del inventario están en `crates/unicorn-core/Cargo.toml` y un test comprueba que cada una carga en el runtime. `lang_for` y `chunk::is_code` salen de la tabla.

## Decisiones locales

- **Fila de la tabla:**
  - `id`;
  - `exts` y `names` (nombres de archivo exactos: `Makefile`, `CMakeLists.txt`, `Dockerfile`, `Rakefile`, `Gemfile`, `Jenkinsfile`…);
  - `shebang` (`python`, `node`, `bash`, `sh`, `ruby`, `perl`, `php`, `pwsh`…);
  - `class`: `Code` o `Config`. Config son JSON, YAML, TOML, INI, XML y `.csproj`: cuentan para `is_code` y el modelo Blink, pero no tienen esquema;
  - `grammar: Option<fn() -> Language>`, `query: Option<&'static str>` y `sep`.
- **Detección en orden:**
  1. nombre exacto;
  2. extensión, en minúsculas y con la última primero (`.d.ts` cuenta como `ts`);
  3. si no hay extensión, el shebang de la primera línea.

  `lang_for` recibe la ruta y, cuando hace falta, la primera línea; las llamadas actuales solo tienen `path` y `text`.
- **Extensiones ambiguas:**
  - `.h`: C++ (su gramática acepta C);
  - `.m`: Objective-C si el texto tiene `@interface`, `@implementation` o `#import`; si no, MATLAB;
  - `.pl`: Perl;
  - `.v`: Verilog;
  - `.inc` y `.pp`: sin lenguaje (C).
- **Inventario:** en este paso se verifica, para cada lenguaje de los pasos 04 y 05, el nombre real de la crate, su versión, la función `LANGUAGE*` que expone, si trae `TAGS_QUERY` y si compila junto al resto con MSVC en Windows. El resultado queda en la tabla de abajo.
  - Un lenguaje sin crate en crates.io usa `git` + `rev`.
  - Si no hay ninguna gramática, o la que hay no compila o no carga (ABI fuera de 13–15), la fila queda con `grammar: None` y ese lenguaje va al nivel B.
- **Revisar antes de agregar:** cada dependencia nueva es una descarga. Antes de correr `cargo` por primera vez con el inventario se le muestra al usuario la lista de crates (nombre, origen y versión), según AGENTS.md.

## Tareas

- [x] Inventario verificado (tabla de abajo) y aprobado por el usuario antes de bajar las crates (2026-12-06: «ajusta todo lo necesario»).
- [x] Dependencias en `crates/unicorn-core/Cargo.toml`, con un comentario por gramática que no venga de crates.io.
- [x] `syntax/langs.rs`; `lang_for` y `chunk::is_code` sobre la tabla; se borra `CODE_EXTS`.
- [x] Test `every_grammar_loads`: `Parser::set_language` funciona para cada fila con gramática y parsea `""`.
- [x] Test de detección: nombres, extensiones, shebang y los casos ambiguos `.h`, `.m`, `.d.ts` y `.inc`.

## Inventario

Relevado el 2026-12-06 con `cargo search` y la API de crates.io (dependencias, licencia, tamaño y repositorio). Todas las crates elegidas dependen solo de `tree-sitter-language ^0.1`. Son 63 crates, unos 42 MB comprimidos en total. Las columnas "carga" y "nivel" se completan después de compilar.

**Elegidas:**
- **Lenguajes principales:** `tree-sitter-c 0.24.2`, `-cpp 0.23.4` (también Metal), `-objc 3.0.2`, `-cuda 0.21.2`, `-java 0.23.5`, `-kotlin-ng 1.1.0`, `-scala 0.26.14`, `-javascript 0.25.0`, `-typescript 0.23.2`, `-python 0.25.0`, `-go 0.25.0`, `-php 0.25.2`, `-ruby 0.23.1`, `-swift 0.7.4`, `-lua 0.5.0`, `-bash 0.25.1` y `-powershell 0.26.6`.
- **Pedidos por el usuario:** `tree-sitter-pascal 0.10.2`, `-fsharp 0.3.13`, `-vbnet 1.0.0` y `-fortran 0.6.0`, más `wicked-estate-tree-sitter-vb6 0.1.2` y `wicked-estate-tree-sitter-vba 0.1.2` (gramáticas copiadas de joannefan/tree-sitter-vb6 y tmepple/tree-sitter-vba).
- **Resto:**
  - JVM y funcionales: `tree-sitter-groovy 0.1.2`, `tree-sitter-clojure-orchard 0.2.9`, `-haskell 0.24.1`, `-ocaml 0.26.0`, `-elixir 0.3.5`, `-erlang 0.22.0`, `-elm 5.9.4`, `-gleam 1.0.0`;
  - Lisp y Scheme: `-commonlisp 0.4.1`, `-scheme 0.25.0`, `-racket 0.25.0`, `-elisp 1.7.2`;
  - sistemas: `-zig 1.1.2`, `-nim 0.1.0`, `-d 0.8.2`, `-ada 0.9.2`, `-odin 1.3.0`;
  - científicos y scripting: `-julia 0.23.1`, `-r 1.3.0`, `-matlab 1.3.4`, `ts-parser-perl 2.1.2`, `bca-tree-sitter-tcl 2.6.0`, `konomanoasa-tree-sitter-awk 0.16.0`;
  - shaders y hardware: `tree-sitter-glsl 0.2.0`, `-hlsl 0.2.0`, `-verilog 1.0.3`, `-systemverilog 0.5.0`, `-vhdl 1.4.0`;
  - UI y componentes: `-qmljs 0.3.1`, `-vue-next 0.1.0`, `-svelte-ng 1.0.2`;
  - datos y construcción: `-sequel 0.3.13` (SQL), `-proto 0.6.1`, `-graphql 0.3.0`, `-solidity 1.2.13`, `-nix 0.3.0`, `-hcl 1.1.0`, `-cmake 0.7.6`, `-make 1.1.1`, `-containerfile 0.9.2` (Dockerfile).

**Descartadas, por eso esos lenguajes van al nivel B:**
- **Dependen de un runtime `tree-sitter` incompatible con 0.27:** cargo no admite dos versiones del runtime, porque las dos enlazan la biblioteca C (`links`).
  - `tree-sitter-wgsl` y `tree-sitter-thrift` (0.20): WGSL y Thrift van a B.
  - `tree-sitter-dockerfile` (0.20): se reemplaza por `-containerfile`.
  - `tree-sitter-clojure` (0.25): se reemplaza por `-clojure-orchard`.
  - `tree-sitter-perl` (0.26): se reemplaza por `ts-parser-perl`.
- **Sin crate:** Vala, VBScript y Assembly van a B.
- **Alternativa no elegida:** `tree-sitter-vb-dotnet 0.1.0` para VB.NET. Se prueba si `-vbnet` falla su test.

**Riesgo:** `konomanoasa-tree-sitter-awk` exige `tree-sitter-language = 0.1.9` exacto. Si choca con otra crate, AWK va a B.

## Aceptación y verificación

- 2026-12-06, Windows (MSVC):
  - `cargo build -p unicorn-core --tests` compila las 63 gramáticas en 1 min 12 s.
  - Revisados los 68 `build.rs`: solo compilan C con `cc`, sin comandos ni red.
- Tests de `syntax::langs` (pasan):
  - `every_grammar_loads_and_every_query_compiles`: todas las gramáticas cargan, así que la columna "carga" del inventario es sí para todas;
  - `detects_by_name_extension_and_shebang`, `ambiguous_m_by_content` y `extensions_are_unique_and_lowercase`.
- `code_is_known_languages_and_configs` sigue pasando con `is_code` desde la tabla.
- Desvíos del plan, decididos al aplicar:
  - `lang_for(path, text)` recibe el texto entero: solo mira la primera línea o, para `.m`, marcadores de Objective-C.
  - `.inc`, `.pp` y `.pro` quedan sin lenguaje (ambiguos; `.pro` es el proyecto de Qt).
  - Herramienta nueva: `examples/syntax_tree.rs` muestra el árbol y el esquema de un archivo, para escribir consultas.

Docs: busqueda (tabla de lenguajes `syntax/langs.rs` como única fuente de `lang_for` e `is_code`; gramáticas compiladas adentro, solo crates sobre `tree-sitter-language`; `examples/syntax_tree.rs`).
