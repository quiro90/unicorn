# 01 · Una sola carga de archivos (`content::load`), sin duplicados

## Resultado

Toda lectura de archivos del proyecto pasa por una sola función, `content::load`. El comportamiento visible no cambia: es la base donde los pasos 02 y 03 enchufan documentos y comprimidos en un solo lugar.

Hoy hay cuatro lectores, cada uno con su propio chequeo:
- `corpus.rs:250 read_from_disk` (tope de 1 MB, binario, `decode` sin copia);
- `index/write.rs:199 read_record` (lo mismo, más el hash);
- `run/builtin/read.rs:197 read_text` (binario, sin tope, `from_utf8_lossy` con copia);
- el bucle de `run/builtin/search.rs:366-380` (tope propio de 20 MB, `search.rs:19`).

Además hay dos `is_binary` (`corpus.rs:26`, `run/builtin/mod.rs:61`), y `run/related.rs:161,264` usa `read_to_string`, que descarta en silencio lo que no es UTF-8.

## Decisiones locales

- `content/mod.rs` (nuevo): `Loaded`, `FileText`, `load(&Path) -> Option<Loaded>` (`None` si no se puede leer) y `load_bytes(bytes) -> Loaded` para quien ya tiene los bytes (el índice, que además calcula el hash).
- **Un solo tope:** `walk::MAX_FILE_BYTES` (1 MB) pasa a `content`. Para las lecturas explícitas (`cat`, `head`, `sed`) se usa un tope mayor y propio, porque hoy `read_text` no tiene ninguno y un `cat` de un archivo de 3 MB debe seguir funcionando. El `MAX_FILE_BYTES` de `search.rs` se borra.
  - **Supuesto a confirmar al aplicar:** que el tope de 20 MB de la búsqueda interna sea el valor correcto para las lecturas explícitas.
- **Sin releer el archivo solo para contar líneas:** `real.rs:241` y `run/mod.rs:675` llaman a `read_text` otra vez solo para `total_lines`. Pasa a usarse el texto que ya se tiene donde sea directo; si no lo es, queda como está y se anota.
- Los tres recorredores (`walk.rs::scan_root`, `builtin/files.rs::files`, `builtin/search.rs::search_files`) **no** se unifican: imitan reglas distintas de cada herramienta (`find -name`, `rg -g`, profundidad, ocultos). Comparten la carga, y en el paso 03 compartirán la expansión de comprimidos.

## Tareas

- [x] Crear `content/mod.rs` con `Loaded`, `FileText`, `load`, `load_bytes`, los topes, `is_binary` y `decode`. Mover `Loaded` y `FileText` desde `corpus.rs`.
- [x] `corpus::read_from_disk` y `Corpus::whole_text` (que hoy no chequea binario ni tope) usan `content::load`.
- [x] `index/write.rs::read_record` usa `content::load_bytes` después de calcular el hash.
- [x] `run/builtin/read.rs::read_text` usa `content::load` y conserva el error `binary file` en la salida.
- [x] `run/builtin/search.rs` usa `content::load`. Se borran su `MAX_FILE_BYTES` y `run/builtin/mod.rs::is_binary`.
- [x] `run/related.rs:161,264` usa `content::load`.
- [x] Quitar las relecturas para `total_lines` donde el texto ya está.
- [x] Tests unitarios en `content`: texto, binario, grande, UTF-8 inválido con decodificación con pérdida.

## Aceptación y verificación

- `cargo test --workspace` sin cambios en las salidas existentes. En especial `the_real_tool_and_the_fallback_agree_on_the_fixture` (`run/tests_tools.rs:44`) y los tests de `index`.
- `rg -n "fn is_binary|from_utf8_lossy|read_to_string" crates/unicorn-core/src` no encuentra lectores de archivos del proyecto fuera de `content/` (sí quedan los de red, eventos y sesiones, que no leen el proyecto).
- `cargo clippy --workspace --all-targets -- -D warnings` y `cargo fmt --all --check` pasan.

## Resultado de la aplicación (2026-12-06)

- Nuevo `content/mod.rs`:
  - `load(&SourceFile)` lee los archivos del recorrido (tope de 1 MB, `MAX_FILE_BYTES`);
  - `bytes` para el índice, que además calcula el hash;
  - `classify(bytes)`;
  - `read_text(&Path)` para lecturas nombradas y el respaldo de `rg` (tope de 20 MB, `MAX_READ_BYTES`; responde `binary file` o `file too large`).
- `Loaded` y `FileText` se mudaron desde `corpus.rs`. Se borraron `corpus::{is_large, is_binary, decode, read_from_disk}`, `walk::MAX_FILE_BYTES`, `builtin::is_binary`, `builtin::read_text` y el `MAX_FILE_BYTES` de `search.rs`.
- `index/write.rs::read_record`: si el hash y el tamaño coinciden con lo guardado, no reprocesa; si no, usa `classify`.
- `run/related.rs` usa `read_text`. Antes descartaba los archivos que no eran UTF-8; ahora los decodifica con pérdida.
- Las relecturas para `total_lines` (`real.rs`, `run/mod.rs::definition`) **se quedan**: la salida del `cat` real puede ser parcial y `retrieve` no devuelve el total. No había un texto ya leído para reusar.
- Checks:
  - `cargo test -p unicorn-core`: 414 + 17 ok (3 tests nuevos en `content`);
  - `cargo clippy -p unicorn-core --all-targets -- -D warnings` ok;
  - `cargo fmt --all --check` ok;
  - `rg` de lectores sueltos: solo quedan los que no leen el proyecto (`exec`, `strikes`, tests).

Docs: estado. Toda lectura de archivos del proyecto pasa por `content` (`load` con tope de 1 MB para búsqueda e índice; `read_text` con 20 MB para lecturas nombradas y el respaldo de `rg`).
