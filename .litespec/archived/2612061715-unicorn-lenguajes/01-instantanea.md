# 01 · Instantánea del esquema actual de Rust, Dart y C#

## Resultado

Un test congela lo que hoy saca `syntax::outline` de un corpus de Rust, Dart y C#. Después de la migración (paso 03) el mismo test tiene que dar idéntico, o el cambio de comportamiento queda explicado y aprobado en este spec.

## Decisiones locales

- **Corpus:** `crates/unicorn-core/tests/fixtures/syntax/<nombre>.fixture`, que se analiza como `<nombre>`. La extensión `.fixture` evita que las búsquedas lo tomen como código del proyecto.
  - `cases.rs`, `cases.dart`, `cases.cs` y `scoped.cs`: un archivo por clasificador, con todos sus casos.
  - `real_*.rs`: copias de `syntax.rs`, `walk.rs`, `definition.rs`, `chunk.rs` y `engine.rs` del 2026-12-06.
- **Instantánea:** `<nombre>.outline`. Hay una línea por definición, `inicio-fin @decl tipo símbolo | firma | test parent` (filas 1-based), y las cabeceras van como `header a-b`.
- **Fin de línea:** `.gitattributes` fija LF para `*.fixture` y `*.outline`.
- **Rarezas de hoy que quedan congeladas:**
  - Dart no detecta `operator +` ni `static const` como definición.
  - La extensión de Dart sin nombre sale como `extension extension`.
  - Una función anidada dentro de otra (`helper` dentro de `norm`) no es definición.

  Cualquier cambio a estas rarezas tiene que aprobarse aparte.

## Tareas

- [x] Corpus de fixtures (Rust, Dart, C# y reales copiados).
- [x] `crates/unicorn-core/tests/syntax_snapshots.rs::outline_snapshots_match`, con `UNICORN_BLESS=1` para regenerar.
- [x] Instantáneas generadas con el código actual (`05fc12b` más los cambios locales del árbol).

## Aceptación y verificación

- 2026-12-06: con `UNICORN_BLESS=1` y después sin la variable, `cargo test -p unicorn-core --test syntax_snapshots` pasa (1 test).
- Revisadas a mano `cases.rs.outline`, `cases.dart.outline`, `cases.cs.outline` y `scoped.cs.outline`: coinciden con los clasificadores actuales.

Docs: none (herramienta de test; la documenta el paso 07 junto con cómo agregar un lenguaje).
