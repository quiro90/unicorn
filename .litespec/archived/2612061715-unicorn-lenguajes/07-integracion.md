# 07 · Integración: índice, documentación y medición

## Resultado

El índice se reconstruye con los esquemas nuevos, la documentación describe los tres niveles y la lista de lenguajes, y la CLI devuelve definiciones de punta a punta en lenguajes nuevos.

## Requiere

- **De 04, 05 y 06:** todos los lenguajes en A o en B, con sus tests.

## Decisiones locales

- **Índice:** `index/schema.rs::SCHEMA_VERSION` sube de 7 a 8. El índice viejo se borra y se rearma (`open_for_update`), sin migración. La tabla `chunks` no cambia de forma.
- **Lista de lenguajes:** un test compara la sección de lenguajes de `.litespec/docs/busqueda.md` con `langs.rs` (nivel A o B por lenguaje), para que no se desactualice.

## Tareas

- [x] `SCHEMA_VERSION` = 8.
- [x] Test de punta a punta en la CLI (`cli.rs::definitions_by_name_in_any_language`, sobre `tests/fixtures/langs/`, con `factura.vbs` por la heurística): `unicorn cat X#Nombre` en `.pas`, `.cpp`, `.php` y `.vb` (del paso 04), y `unicorn rg` con `--words` sobre un `.cpp`, devuelven la definición con su símbolo.
- [x] Docs (más `AGENTS.md`: `syntax/` en el mapa):
  - `.litespec/docs/busqueda.md`: niveles A, B y C, tabla de lenguajes, cómo agregar uno (fila + consulta + fixture);
  - `.litespec/docs/semantica.md`: `is_code` desde la tabla;
  - `README.md` y `README.ES.md`: la frase de «símbolos (tree-sitter para Rust, C# y Dart)» pasa a «más de N lenguajes con tree-sitter y una heurística para el resto».
- [x] Verificación completa de AGENTS.md (Rust).
- [ ] Medición de tamaño del binario en release, antes y después (dato, no criterio): pendiente; la compilación en release tarda más de un minuto y no se pidió.

## Aceptación y verificación

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` pasan.
- Un índice de esquema 7 se reconstruye solo al abrirlo para actualizar.
- Opcional, solo si el usuario lo pide: kit de `bench/` antes y después.

## Resultado de la aplicación

- **Índice:** `SCHEMA_VERSION` 8; `busqueda.md` decía "esquema 6" y se corrigió.
- **Lista de lenguajes:** `langs.rs::the_docs_list_every_language_by_level` compara las dos listas de `busqueda.md` (con gramática y con heurística) con la tabla.
- **Docs:**
  - `busqueda.md`: sección "Estructura del código (`syntax/`)" con los niveles, el vocabulario, las reglas genéricas, la tabla y cómo agregar un lenguaje;
  - `semantica.md`: `is_code` desde la tabla;
  - `README.md` y `README.ES.md`: "68 lenguajes … más una heurística universal".
- **Límite visto en la prueba de punta a punta:** con dos definiciones del mismo nombre, `ARCHIVO#nombre` devuelve la primera. En Pascal es la declaración de la sección `interface` y no la implementación. No se cambió.

## Verificación

- 2026-12-06, Windows:
  - `cargo fmt --all --check` limpio;
  - `cargo clippy --workspace --all-targets -- -D warnings` limpio;
  - `cargo test --workspace` pasa: 458 del núcleo, `syntax_snapshots` (28 s en debug), 20 de `web_sources` y 25 + 9 de la CLI.
- El Manager y el frontend no cambiaron por este spec.

Docs: busqueda, semantica, README y AGENTS.md actualizados en este paso.