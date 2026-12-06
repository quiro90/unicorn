# Documentos y comprimidos: lectura y búsqueda directas

Estado del cambio: **done** (cerrado el 2026-12-06). Iniciado el 2026-12-06. Alcance acordado en la charla del 2026-12-06. Implementación autorizada por el usuario el 2026-12-06 («Sí, aplicá todo», pasos 01–05). Descarga de crates autorizada el mismo día: `zip` 9.9, `quick-xml` 0.42, `tar` 0.4.46 y `sevenz-rust2` 0.27, sin features por defecto.

## Objetivo

Que la IA lea y busque dentro de documentos y comprimidos con los comandos de siempre (`cat`, `rg`, `find`, `ls`…), sin `unzip`, `7z x`, `tar -xf`, Python ni carpetas temporales, y que reciba solo lo relevante.

- **Documentos de Office y ODF** (`docx`, `xlsx`, `pptx`, `odt`, `ods`, `odp`): se convierten a Markdown y siguen el camino de un `.md`: ranking con `--words`, fragmentos, índice y rangos `FILE:A-B` sobre el texto convertido.
- **Comprimidos** (`zip`, `7z`, `tar`, `tar.gz`, `tgz`): se recorren como directorios virtuales. `backup.zip/src/a.rs` es una ruta válida para listar, buscar y leer. Lo de adentro se lee en memoria; nada se extrae a disco.
- **Web:** `unicorn web URL.docx ["pregunta"]` usa el mismo conversor y pasa por `distill` como una página.
- **Fuera:** RAR, PDF, Office binario viejo (`doc`, `xls`, `ppt`), comprimidos anidados de más de un nivel, comprimidos leídos por la web.

## Acuerdo (Explore)

Pedido del usuario: ofrecer lectura de Word, Excel y comprimidos para que la IA no encadene comandos para descomprimir ni busque herramientas del sistema, reusando la extracción por búsqueda que ya existe, **sin duplicar código**, con responsabilidades claras y mejorando el código existente donde haga falta.

El usuario confirmó lo siguiente:
- **Alcance:** fases 1 y 2 de la propuesta: zip, 7z, tar/tar.gz y docx/xlsx/pptx. RAR y PDF quedan fuera («dejamos fuera RAR y PDF»).
- **ODF:** odt/ods/odp entran. Se preguntó si se incluían y el usuario respondió «todo bien además lo que has dicho, entiendo que sí». Si no era eso, se sacan del paso 02 sin afectar al resto.
- **Comportamiento por defecto:** directo en la lectura, sin flags ni comandos nuevos.
- **Comprimidos como directorios:** los listados muestran los nombres de adentro, la búsqueda entra en el contenido y la lectura saca un archivo puntual.
- **Hook y skill:** lo más automático posible. El hook reescribe las formas de solo lectura de `unzip` y `tar`; extraer sigue corriendo tal cual. La skill suma una línea.
- **Código:** sin duplicar, responsabilidades marcadas, y unificar lo existente que esté repetido.

## Decisiones compartidas

- **Un solo módulo nuevo, `crates/unicorn-core/src/content/`** (nuevo): convierte una ruta, real o virtual, en texto. Es lo único que lee bytes de archivos del proyecto.
  - `content::load` → `Loaded::{Large, Binary, Text(FileText)}`. Hoy hay cuatro lectores con su propio chequeo; los reemplaza a todos (paso 01).
  - `content::path`: resuelve una ruta en un archivo real o en una entrada `archivo.ext/interna`. Reemplaza los `cwd.join(x).exists()` / `is_file()` repartidos por `run/mod.rs` y la verificación de raíces de `walk.rs:509`.
  - `content/office/`: bytes → Markdown. No conoce rutas ni red, así que sirve igual para disco, para una entrada de un comprimido y para la web.
  - `content/archive/`: un `enum Archive { Zip, SevenZ, Tar }` (sin trait) con `entries()` y `read(inner)`.
- **Ranking local único:** un documento convertido se fragmenta y rankea como un `.md` (`chunk::markdown_chunks`, `retrieve`, Blink). `distill` sigue siendo de la web y de la memoria de sesiones. Así hay un solo camino local y uno web, y el conversor es común a los dos.
- **Formato por contenido, no por extensión:** `FileText` lleva el formato (texto plano, código o Markdown convertido) y `chunk_file_in` usa ese dato en vez de `is_markdown(path)` cuando el texto viene convertido.
- **Herramienta real o motor interno:** las herramientas reales no ven documentos ni comprimidos.
  - Si un objetivo es un documento, un comprimido o una ruta virtual, se usa el motor interno.
  - En búsquedas y listados de un directorio, la herramienta real corre como hoy y el motor interno **suma** solo los archivos opacos del alcance (documentos y entradas de comprimidos), con los mismos filtros.
- **Topes**, en una sola constante cada uno dentro de `content`:
  - archivo: el `walk::MAX_FILE_BYTES` actual se aplica también a cada entrada y a cada documento convertido;
  - comprimido: tamaño máximo, cantidad máxima de entradas, total descomprimido y proporción de compresión (contra zip bombs). Si se pasa, el comprimido solo da nombres;
  - un nivel: un comprimido dentro de otro se lista, pero no se abre. Un documento dentro de un comprimido sí se convierte.
  - Entrada cifrada: se lista y se marca como no legible.
- **Salida:** una línea en inglés al leer un convertido, por ejemplo `-- converted from xlsx (3 sheets, 1200 rows)`. Las rutas virtuales usan `/` en todas las plataformas.
- **Dependencias nuevas** (permiso antes de bajar). Las features son supuestos a verificar al aplicar:
  - `zip`, solo deflate sobre el `flate2` que ya está en `Cargo.lock`;
  - `quick-xml`, lectura en streaming, porque las hojas de xlsx pueden ser grandes;
  - `tar`;
  - `sevenz-rust2`, con LZMA/LZMA2 y sin cifrado.

## Continuidad

- **new:** `content/` (carga, rutas virtuales, conversores, comprimidos); variantes `Tool::Unzip`, `Tool::Tar` y `Tool::SevenZip` solo para lectura.
- **replace:**
  - `corpus::read_from_disk`, `corpus::is_binary`/`decode`/`is_large`, `run/builtin/mod.rs::is_binary`, `run/builtin/read.rs::read_text`, el bucle de lectura de `run/builtin/search.rs:366-380` y su `MAX_FILE_BYTES` de 20 MB, la lectura de `index/write.rs::read_record` y los `read_to_string` de `run/related.rs:161,264` pasan a `content::load`;
  - `Loaded` se mueve de `corpus.rs` a `content`.
- **extend:** `walk.rs` (entradas virtuales en `SourceFile`), `run/builtin/files.rs` y `search.rs` (archivos opacos), `run/real.rs` (cuándo usar el motor interno), `index/` (filas virtuales y documentos como texto), `sources/web/reader.rs` (documentos por URL), `run/wrap.rs` y `cli/hook.rs`, `skills/unicorn/SKILL.md`.
- **preserve:** salida y flags actuales de todas las herramientas sobre archivos de texto; el test `the_real_tool_and_the_fallback_agree_on_the_fixture`.
- **Compatibilidad:** `breaking-approved` solo para el índice. Sube `SCHEMA_VERSION` y el índice viejo se descarta y se rearma (AGENTS.md: sin migraciones). El resto: not-applicable.
- **Se quitan:** `docx`, `xlsx` y `pptx` de `run/web/mod.rs::DOWNLOAD_EXTS`, porque pasan a leerse; los duplicados de arriba.

## Aceptación global

Con un proyecto de prueba que tiene `informe.docx`, `datos.xlsx`, `backup.zip` (con `src/a.rs` y `docs/manual.docx` adentro), `logs.tar.gz` y `paquete.7z`:

- `unicorn cat informe.docx --words "plazo"` devuelve las secciones que hablan del plazo, en Markdown, con la línea `-- converted from docx`.
- `unicorn rg "factura"` encuentra coincidencias en `datos.xlsx` (la fila, con su hoja) y en `backup.zip/docs/manual.docx`, además de los archivos de texto.
- `unicorn find . -name "*.rs"` y `unicorn ls backup.zip` muestran `backup.zip/src/a.rs`.
- `unicorn cat backup.zip/src/a.rs:10-20` y `unicorn cat paquete.7z/x.txt --words "…"` funcionan.
- Con el hook, `unzip -l backup.zip` y `tar -tzf logs.tar.gz` pasan por unicorn; `unzip backup.zip` corre tal cual.
- Ningún archivo nuevo en disco tras esos comandos, fuera del índice.
- Pasa la verificación de Rust de AGENTS.md: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`. El Manager no cambia.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Una sola carga de archivos (`content::load`), sin duplicados](01-carga-unica.md) | — | done |
| 02 | [Documentos Office y ODF como Markdown en lectura, búsqueda e índice](02-documentos.md) | 01 | done |
| 03 | [Comprimidos como directorios virtuales](03-comprimidos.md) | 01 | done |
| 04 | [Documentos por URL en `unicorn web`](04-web.md) | 02 | done |
| 05 | [Hook y skill: `unzip`, `tar` y `7z` de solo lectura](05-hook-skill.md) | 03 | done |

Los pasos 02 y 03 son independientes entre sí. Un documento dentro de un comprimido se verifica en el paso que cierre último.

**Docs:** cada paso actualiza su nota viva (`cli.md`, `busqueda.md`, `estado.md`, `fuentes.md`, `reduccion.md`, `hook.md`) y, al cerrar, `README.md`/`README.ES.md` con una línea.

## Verificación global (2026-12-06)

- **Rust:**
  - `cargo fmt --all --check` ok;
  - `cargo clippy --workspace --all-targets -- -D warnings` sin avisos;
  - `cargo test --workspace` ok: 22 + 8 + 432 + 17.
- **Go** (el Manager no cambia, pero instala la skill): `gofmt -l .` vacío, `go vet ./...` ok, `go test ./...` ok (incluye `TestRepoSkill`).
- **Frontend:** no se corrió, porque `installer/frontend` no cambió.
- **Aceptación global:**
  - cubierta por `run::tests_tools::documents_are_searched_and_read_like_text` y `archives_are_listed_searched_and_read_like_folders`, que usan un docx, un zip con docx y zip anidados, un tar.gz y un 7z;
  - `--words`, `#nombre`, rangos, `unzip -l` y `tar -xzOf` probados, sin archivos nuevos en disco;
  - la suma interna a las herramientas reales, probada con `rg` y `find` reales.
- **Continuidad:** las salidas sobre texto no cambian (`the_real_tool_and_the_fallback_agree_on_the_fixture` ok). El índice se rearma una vez por `SCHEMA_VERSION` 7. `Cargo.lock` suma `zip`, `quick-xml`, `tar`, `sevenz-rust2` (con `lzma-rust2`) y sus dependencias.
- **Sin verificar, a cargo del usuario:**
  - documentos reales propios (un docx y un xlsx);
  - el hook en una sesión real tras reinstalar;
  - el costo del segundo recorrido con un binario release (en debug, `find .` sobre 41.000 archivos pasó de 0,6 s a 1,1 s).

## Cierre (2026-12-06)

- **Resultado:**
  - documentos de Office y ODF como Markdown en lectura, búsqueda, índice y web;
  - comprimidos zip, 7z y tar(.gz) como carpetas virtuales;
  - un solo lector de archivos (`content/`);
  - formas de solo lectura de `unzip`, `tar` y `7z` en el hook.
- **Verificación:** la global de arriba sigue vigente. Después solo cambiaron docs y registros.
- **Docs:** `cli.md` (sección Documentos y comprimidos), `busqueda.md`, `estado.md`, `fuentes.md`, `reduccion.md`, `hook.md`, `index.md` (fila de cli y pendiente), `README.md`/`README.ES.md` y `AGENTS.md` (mapa).
- **Archivo** autorizado por el usuario el 2026-12-06 («archiva el spec actual»).
- **Pendiente fuera del cambio:**
  - la prueba con archivos reales y el hook, y la medición en release (en el índice);
  - las mejoras que se vieron en la revisión siguen en un spec nuevo: `Read` nativo en el hook, segundo recorrido, duplicación, fechas de Excel, margen de la skill y portabilidad.
