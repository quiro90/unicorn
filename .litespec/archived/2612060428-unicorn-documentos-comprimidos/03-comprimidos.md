# 03 · Comprimidos como directorios virtuales

## Resultado

`zip`, `7z`, `tar`, `tar.gz` y `tgz` se recorren como carpetas. La ruta `backup.zip/src/a.rs` es válida en todos los comandos:

- **Listados:** `unicorn find . -name "*.rs"`, `ls backup.zip`, `tree`, `rg --files` y `Get-ChildItem` muestran las entradas.
- **Búsqueda:** `unicorn rg PAT` busca dentro de los comprimidos del alcance; `unicorn rg PAT backup.zip` busca solo adentro.
- **Lectura:** `unicorn cat backup.zip/src/a.rs:10-20`, `#name`, `--words`, `head` y `Get-Content` leen una entrada en memoria.
- **Ranking:** `--words` y `-- often used with:` aceptan rutas virtuales.
- Nada se escribe en disco salvo el índice.

## Prerrequisito

Del paso 01: `content::load` como única carga. Si el paso 02 ya está hecho, una entrada `.docx` se convierte sola, porque `load` decide por tipo.

## Decisiones locales

- `content/path.rs` (nuevo): `resolve(cwd, &str) -> Target::{File(PathBuf), Entry{archive, inner}, Missing}`. Recorre la ruta y, en el primer componente que es un archivo comprimido, el resto es la entrada. Si hay una carpeta real llamada `x.zip`, gana la carpeta.
  - Reemplaza los `exists()`/`is_file()` de `run/mod.rs` (`shortcut` :631/:635/:646, `read_targets` :122, `query_fingerprint` :140, `words_search` :226) y el chequeo de raíces de `walk.rs:509`.
- `content/archive/` (nuevo): `enum Archive { Zip, SevenZ, Tar { gz: bool } }`, con `open(path)`, `entries() -> Vec<Entry{ name, size, encrypted }>` y `read(inner) -> bytes`.
  - **zip:** la lista sale del directorio central, sin descomprimir.
  - **tar/tar.gz:** no tienen índice, así que listar recorre el stream entero.
  - **7z:** los sólidos obligan a descomprimir el bloque hasta la entrada.
  - Los tres casos caros los cubren los topes de `content` y el índice.
- **Topes** (`content`): tamaño del comprimido, cantidad de entradas, total descomprimido y proporción. Si se pasa, el comprimido solo da nombres, y la búsqueda y la lectura avisan `-- archive too large: names only`. Un nivel: un comprimido adentro se lista, pero no se abre.
- **Un solo expansor, `content::archive::expand(file) -> Vec<virtual entry>`**, usado por los tres recorredores:
  - `walk.rs` (`Scan::accept` o después de `scan_root` en `walk_all`): `SourceFile` gana `entry: Option<…>` (nuevo) y `abs`/`rel` llevan la ruta virtual. Esto cubre corpus, ranking, índice y `related`. `Corpus::process`/`content::load` leen la entrada cuando `entry` está presente.
  - `run/builtin/files.rs` y `search.rs::search_files`: suman las entradas con sus mismos filtros.
  - Herramienta real en un directorio: corre como hoy y el motor interno suma las entradas (mismo mecanismo que el paso 02 para documentos; si 02 ya existe, se extiende `content::opaque_in`, no se duplica).
  - Objetivo virtual o comprimido explícito: motor interno directo.
- **Índice:** una fila por entrada con `path = archivo.ext/interna`, con el `mtime` del comprimido y el tamaño de la entrada. Si el comprimido no cambió (tamaño y `mtime`), sus filas no se releen. `read_record` lee la entrada vía `content`.
- `.gitignore` y las exclusiones actuales aplican al comprimido en sí; adentro no se aplican reglas de ignore (por ejemplo, `node_modules` dentro de un zip se ve).
  - **Supuesto:** se acepta este límite sin pedirlo.

## Tareas

- [x] Agregar `tar` y `sevenz-rust2` a `Cargo.toml`, previo permiso de descarga; `zip` viene del paso 02 o se agrega acá.
- [x] `content/path.rs`, que reemplaza los chequeos de existencia listados.
- [x] `content/archive/` con zip, 7z y tar(+gz), topes y entradas cifradas.
- [x] `SourceFile.entry` y la expansión en `walk.rs`; `content::load` lee entradas.
- [x] Expansión en `builtin/files.rs` y `builtin/search.rs`; suma a las herramientas reales en búsquedas y listados de directorio; motor interno para objetivos virtuales.
- [x] Índice con filas virtuales y relectura solo cuando cambia el comprimido.
- [x] Tests con comprimidos armados en el test (zip con `zip`, tar.gz con `tar`+`flate2`, 7z con `sevenz-rust2` si permite escribir; si no, un 7z mínimo versionado en los fixtures de test): listar, buscar, leer con rango, `--words`, zip bomb (proporción) que solo da nombres, entrada cifrada, carpeta real llamada `x.zip`, un zip dentro de otro que no se abre.
- [x] Test: ningún archivo nuevo en el directorio de trabajo tras leer y buscar.
- [x] Docs: `busqueda.md` (comprimidos como directorios, topes), `cli.md` (rutas virtuales), `estado.md` (filas virtuales del índice).

## Aceptación y verificación

- Los tests de arriba pasan, con la verificación de Rust de AGENTS.md; `the_real_tool_and_the_fallback_agree_on_the_fixture` sigue igual sobre el fixture de texto.
- Manual: `unicorn rg` en un repo grande con un zip chico no tarda notablemente más que hoy. Se mide con un par de corridas antes y después, sin benchmarks largos.

## Resultado de la aplicación (2026-12-06)

- **`content/archive.rs`** (un archivo; no hizo falta una carpeta):
  - `Format`, `list`, `read`, `split` (léxico), `tree` (carpetas a partir de las rutas) y `expands`, la regla única de cuándo se abre un comprimido al recorrer;
  - caché de un solo tar o 7z de hasta 64 MB descomprimido; topes y proporción de compresión contra zip bombs.
- **`content::{resolve, exists, is_file}`** con `Target::{Disk, Entry, Missing}`. `read_text` lee entradas, y para un comprimido responde que se liste con `ls`. `is_opaque` incluye comprimidos y rutas internas.
- **`walk.rs`:**
  - `SourceFile.inside: Option<Inside>`;
  - `expand` suma las entradas de cada comprimido del recorrido con los mismos filtros (`UserFilter::allows`, `is_sensitive_file`);
  - `virtual_root` acepta raíces dentro de un comprimido, lo que hace funcionar `--words` y `#nombre` sobre rutas virtuales;
  - `content::load` y `content::bytes` leen entradas, y las de un comprimido que pasa los topes son `Large`.
- **Respaldo:**
  - `builtin/files.rs` recorre con `Visit` (disco más entradas, con profundidad virtual) y separa `files_in`, `files_opaque` y `files_targets`;
  - `builtin/search.rs` acepta raíces virtuales y expande comprimidos nombrados o del alcance (`archive_files`, `entry_filter` con `--include`, `-g` y `-t`).
- **`real.rs`:** `names_opaque` cubre listados, y `with_opaque` suma entradas a `find`, `ls` y `Get-ChildItem` reales. `tree` y `fd` no tienen motor interno, así que no ven comprimidos.
- **`run/mod.rs`:** `shortcut`, `read_targets`, `query_fingerprint` y `words_search` usan `content::exists` e `is_file`.
- **Desvío:** la regla de expansión al recorrer es por formato y tamaño. Un zip se abre siempre; un tar o 7z, si pesa hasta 8 MB, porque listarlo obliga a descomprimirlo y cada comando es un proceso nuevo. Lo nombrado se abre siempre.
- **Supuesto aceptado:** dentro de un comprimido no se aplican reglas de ignore.
- **Checks:**
  - `cargo test -p unicorn-core`: 428 + 17 ok. Tests nuevos:
    - `content::archive::tests` (4): zip, tar.gz y 7z; zip bomb; `split` y `tree`; rutas virtuales y carpeta real `real.zip`;
    - `run::tests_tools::archives_are_listed_searched_and_read_like_folders`: `find` real y el respaldo; `ls backup.zip`; `rg` en entradas, docx interno y tar.gz; zip anidado sin abrir; `cat` con rango; 7z; `head` de un docx interno; `--words`; `#nombre`; ningún archivo nuevo en disco;
    - `index::write::tests::archive_entries_are_rows_of_their_own`.
  - clippy y fmt ok.
- **Medición manual** (binario de debug, este repo, 41.000 archivos): `find . -name "*.toml"` tardó 0,6 s solo y 1,1 s con unicorn; `unicorn rg -n` tardó unos 0,46 s con el motor ya cargado. La suma interna es un segundo recorrido. Pendiente medir con release.

Docs: cli (comprimidos como carpetas: comandos, despacho, regla de expansión, topes, caché y costo medido), busqueda (`SourceFile.inside` y raíces virtuales), estado (filas por entrada en el índice).
