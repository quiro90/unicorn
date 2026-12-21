# 11 Comando `unicorn files`

**Estado:** done (2026-11-30).

**Acuerdo (usuario, 2026-11-30):** "si busca archivos (solo nombres, sin contenido) es `files`; si busca contenido es `search`". Sacar `search --files`, que "queda ambiguo". Nombres de flags iguales a los de `search` y a herramientas conocidas (`fd`/`find`). No se usan prefijos (`--f-…`): confunden los filtros de dónde buscar con la búsqueda por nombre.

**Resultado:** `unicorn files "*explore*"` lista archivos de cualquier tipo por nombre o ruta, sin leer contenido; `search` vuelve a ser solo contenido.

## Contrato

- `unicorn files PATRÓN [PATRÓN…]`: glob (`*explore*`) o términos, igual que hoy en `files.rs::find` (paso 07).
- Flags: `--path`, `--include`, `--exclude`, `--no-hidden`, `--limit N` (default 50), `--timeout S` (default 30, `0` = sin tope), `--format compact|json`. Sin `--prefer` (no hay ranking de contenido que reordenar; el orden es por coincidencia de nombre).
- Salida: la de hoy para `search --files` sin consulta (`NamesResponse`, `render.rs`), con `STATUS: partial` al vencer el plazo.
- `search`: se sacan `--files`, `--files-limit`, `--files-timeout` y la sección `NAMES:` de la respuesta de contenido (`Response::names`). La consulta (palabras o `--regex`) vuelve a ser obligatoria. `--timeout` de `search` queda (60 s).
- MCP: herramienta nueva `files` (`pattern`, `path`, `include`, `exclude`, `limit`, `timeout`); `search` pierde `files*`.
- JSON de `search` sin `names`: entra en el cambio de `schema_version` a 5 (paso 13).

## Tareas

- [x] Subcomando `Files` (`main.rs`) que llama a `files::find`.
- [x] Sacar `--files*` y `names` de `search` (CLI, MCP, `model.rs`, `render.rs`).
- [x] Herramienta MCP `files` (`mcp.rs`) y su descripción breve.
- [x] Tests: mover los de `--files` de `tests/search.rs` a `unicorn files`; `search --files` da error de flag desconocido; MCP lista `files`.
- [x] `cli.md`, README EN/ES.

## Aceptación

- A-archivos (paso 00): `unicorn files "*7z*" --path "C:/Program Files"` trae `7z.exe` en la primera respuesta, como `search --files` hoy.
- `unicorn files` con `--timeout 0.001` sobre una carpeta grande → `STATUS: partial`.

## Implementado

- Subcomando `Files(FilesArgs)` y `find_files` (`main.rs`): patrones posicionales, `--path`, `--include`, `--exclude`, `--no-hidden`, `--limit` (50), `--timeout` (30), `--max-chars`, `--format`.
- `search` pierde `--files*`, `Response::names` y `Filters::content_only`; sin consulta da error y apunta a `unicorn files`. Cabecera de `files`: `FILES: patrón` (antes `QUERY: --files …`).
- MCP: herramienta `files` (`pattern`, `path`, `include`, `exclude`, `limit`, `timeout`, `format`) con `FILES_GUIDE`.
- Tests movidos a `unicorn files` (`tests/search.rs`); `files_and_regex_match_the_cli` (MCP).

## Verificación

- fmt, clippy (también `--no-default-features`), `cargo test --workspace` (todo en verde) y `go vet`/`go test` en `installer/`.
- A-archivos con r2: `7z.exe` en 187 ms y `git-bash.exe` en 459 ms, en la primera respuesta.

Docs: cli — `unicorn files` reemplaza a `search --files`; mismos flags de dónde buscar; MCP `files`.
