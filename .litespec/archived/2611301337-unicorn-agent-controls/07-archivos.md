# 07 Búsqueda por nombre de archivo (`--files`)

**Estado:** done (2026-11-30); **el contrato de CLI/MCP se reemplaza en [11](11-files-comando.md)** (`search --files` → comando `unicorn files`). La búsqueda (`files.rs`) se conserva.

**Acuerdo (usuario, 2026-11-30):** diseño aceptado ("tu propuesta en general me parece bien"). Default: contenido, como hoy. Un flag propio y no un valor de `--mode`. Timeouts separados para archivos y contenido ("lista decenas de miles de archivos en segundos y luego el contenido tiende a ser más lento"). Guía en la skill y el MCP, agrandada lo menos posible. **Autorización de implementación:** sí (2026-11-30).

**Resultado:** la IA encuentra archivos de cualquier tipo (binarios, ejecutables, archivos grandes) por nombre o ruta, sin leer contenido, sola o en la misma llamada que una búsqueda de contenido. Ejemplo: "¿dónde está el programa X?" → `--files "*explore*"`.

Hoy no existe (ver Hallazgos en spec.md). `--mode` ya existe (`text|regex|symbol|semantic|hybrid`, `ModeArg` en `main.rs`): dice cómo se busca en el contenido, por eso no se usa para esto. `--max-files` también existe: es el máximo de archivos distintos en los resultados de contenido.

## Contrato

- `--files PATRÓN` (repetible o con coma). La consulta de contenido (`query`) pasa a ser **opcional**:

  | Llamada | Qué hace |
  |---|---|
  | `search "q"` | contenido (igual que hoy) |
  | `search --files P` | solo archivos por nombre |
  | `search "q" --files P` | contenido + sección `FILES:` |
  | `search` sin ambos | error: hace falta una consulta o `--files` |

- **Patrón:** con `*`, `?` o `[` es un glob sobre el nombre o la ruta relativa, sin distinguir mayúsculas. Si no, son términos partidos como identificadores (`file explorer` → `FileExplorer.exe`, `file_explorer/`). El nombre pesa más que los directorios. Coinciden también directorios (`dir/ · N archivos`).
- **Opciones de universo, valen para las dos búsquedas:** `--path`, `--include`, `--exclude`, `--only` (en archivos solo la parte por ruta: los tests inline no aplican), `--no-hidden`, y `--prefer` (reordena).
- **Opciones solo de contenido:** `--mode`, `--kind`, `--must`/`--not`, `--near`, `--context`, expansión, `--max-files`, `--max-fragment*`, `--detail`, `--offset`, `--min-score`. Usadas sin consulta, no dan error: `FILTER` dice `solo contenido: --kind` para que la IA vea que no se aplicaron.
- **Siempre excluidos:** los sensibles (`is_sensitive_file`) y `.git/`/`.unicorn/`, igual que hoy (`walk.rs`). `walk` ya devuelve binarios y archivos grandes; los descartaba `corpus.rs`, que `--files` no usa.
- **Solo local:** `--files` con `--web`/`--mcp` y sin `--path` → error claro.
- **Límites:**
  - `--files-limit N`: archivos listados, default 50. También corta el presupuesto de tokens: `MORE: N más · afiná con --include o subí --files-limit`.
  - `--files-timeout S`: default 30 s para el recorrido de `--files`.
  - `--timeout S`: default 60 s para la búsqueda de contenido (nuevo; hoy no hay). Asunción: 60 porque el contenido es más lento; fijarlo midiendo en A-tiempo.
  - Al vencer cualquiera de los dos: `STATUS: partial` con lo recorrido (`FILES partial: 41 230 archivos recorridos en 30 s`; en contenido, archivos leídos de los encontrados).
  - Sin tope de cantidad de archivos recorridos: el timeout cubre los árboles enormes.
  - En los nombres de los flags, todo lo de archivos empieza con `--files`.
- **Salida compact:** una línea por archivo, `ruta · tamaño · fecha · text|binary|large`, ordenada por relevancia. **JSON:** `files: {items:[{path,size,mtime,kind}], walked, partial}`. `query` opcional en la respuesta JSON → `schema_version` 4 (compatibilidad libre, acuerdo 2026-11-30).
- **MCP:** misma herramienta `search`; `query` deja de ser obligatorio; parámetros `files`, `files_limit`, `files_timeout`, `timeout` (convertidos a argv como el resto, `mcp.rs`).
- **Guía:** una línea en la skill y en `SEARCH_GUIDE`, por ejemplo `Find files by name, any type incl. binaries: --files '*explore*'` (redacción final en el paso 08).

## Tareas

- [x] `query` opcional y validación; coincidencia por glob y por términos; recorrido sin leer contenido.
- [x] `--files-limit`, `--files-timeout`, `--timeout` (contenido) con `STATUS: partial`.
- [x] Render compact y JSON (schema 4); sección `FILES:` junto al contenido; `FILTER` con las opciones que no aplican.
- [x] CLI y MCP.
- [x] Tests: `*explore*` trae un `.exe` de fixture; los términos traen `FileExplorer.exe`; los sensibles nunca aparecen; `--include`/`--exclude` se aplican; `--kind` sin consulta avisa; un timeout corto da `partial`; sin consulta ni `--files` da error.
- [x] Medir A-archivos (paso 00) antes y después, y el tiempo de recorrido de Program Files para fijar los defaults.
- [x] README EN/ES y `cli.md`.

## Aceptación

- En A-archivos la ruta del ejecutable aparece en la primera respuesta; en la base no aparece.
- `search "q"` sin `--files` da los mismos resultados que antes del paso (sacando `schema_version` en JSON).

## Implementado

- `files.rs` (nuevo): `find` (glob o términos sobre nombre y ruta, directorios incluidos), `human_size`, `ymd`. `walk.rs::walk_all` con plazo (`WalkState::Quit`), conteo de entradas y `partial`; `walk_filtered` queda como envoltorio.
- CLI: `query` opcional, `--files`, `--files-limit` (50), `--files-timeout` (30 s), `--timeout` (60 s, contenido; `Query::deadline`, `Outcome::Late`). Los dos plazos aceptan fracciones y `0` = sin tope. `Status::Partial`. MCP: `files`, `files_limit`, `files_timeout`, `timeout`; `query` deja de ser obligatorio.
- **Cambios frente al contrato:**
  - La sección se llama `NAMES:`, porque `FILES:` ya es el conteo de la búsqueda de contenido.
  - Para clasificar `text`/`binary` se leen 8 KB, solo de los archivos listados.
  - Se agregó el tipo `unreadable`: en este equipo el antivirus bloquea la lectura de archivos nuevos que empiezan con `MZ` (comprobado también con Python).
  - El JSON pasa a `schema_version` 4.
- Opciones solo de contenido sin consulta: `FILTER: content only, not applied: --kind`.

## Verificación

- `files.rs::tests` (3) y `search.rs`: glob con binarios y sin sensibles, `--exclude` aplicado, términos con el nombre primero y JSON, combinado con contenido, `--files-limit` con `MORE`, `--files-timeout 0.000001` → `partial`, `--kind` sin consulta avisa, sin consulta ni `--files` → error, `--timeout 0.000001` → `partial`. `mcp.rs` con los parámetros nuevos; el test de `schema_version` pasa a 4. Suite completa, fmt y clippy (también `--no-default-features`) en verde.
- A (`s07`): A-base y A-controles idénticos a `s06`. A-archivos:
  - a1: `--files "7z*.exe"` en `C:/Program Files/7-Zip` → `7z.exe` en 34 ms y ~47 tokens; con contenido, nada.
  - a2: `--files "*git-bash*"` en `C:/Program Files/Git` (10 441 entradas) → `git-bash.exe` en 152 ms y ~82 tokens; con contenido, nada.
  - a3 (contenido): sin cambios; `etc/gitconfig` sale primero con `--files gitconfig` junto a la consulta.
- Tiempos intercalados base/`s07` (mediana de 7): iguales (7-Zip 103/106 ms, Git 2147/2165 ms, corpus 401/408 ms): el plazo no cuesta.
- **Decisión:** se conserva.

Docs: cli.md (`--files`, plazos, `schema_version` 4); README EN/ES.
