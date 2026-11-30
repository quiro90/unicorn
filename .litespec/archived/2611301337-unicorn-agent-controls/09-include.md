# 09 `--include` con carpetas y fuera `--only`

**Estado:** done (2026-11-30).

**Acuerdo (usuario, 2026-11-30):** "dejemos solo `--include`, usar alias similares ayuda a la IA a asociar". "No es lo mismo excluir o incluir un directorio que patrones de archivos (importantísimo que esté claro y se distingan bien)". Si se distinguen bien, `--include` y `--exclude` se pueden combinar.

**Resultado:** `--include` y `--exclude` aceptan carpetas, rutas y patrones de archivos con la sintaxis de `.gitignore`, se combinan entre sí y `--only` deja de existir.

## Hallazgo (2026-11-30, binario actual y 14acdd7)

En una carpeta de prueba (`docs/a.md`, `docs/api/b.rs`, `src/docs/c.rs`, archivo `other/docs`, `README.md`):

| Flag | Resultado hoy |
|---|---|
| `--include "*.md"`, `--include "docs/*.md"` | bien |
| `--exclude docs/`, `--exclude docs` | bien (excluye la carpeta entera) |
| `--include docs/`, `--include ./docs`, `--include src/docs` | **nada** |
| `--include docs` | solo el archivo `other/docs`, no la carpeta |
| `--include "docs/**"` | bien (única forma que anda con carpetas) |

Causa: `UserFilter::allows` (`crates/unicorn-core/src/walk.rs`) compara la línea de include contra la ruta del archivo; un patrón de carpeta solo coincide con la carpeta, no con sus archivos. El exclude sí poda la carpeta (`prunes`).

## Contrato

Misma sintaxis en `--include` y `--exclude` (la de `.gitignore`):

| Escribís | Significa |
|---|---|
| `docs/` (barra al final) | carpeta `docs` en cualquier nivel, con todo su contenido |
| `docs` (sin barra ni comodín) | archivo o carpeta con ese nombre, en cualquier nivel |
| `./docs`, `src/docs`, ruta absoluta dentro de la raíz | esa ruta desde la raíz |
| `*.md`, `*explore*` | archivos por patrón, en cualquier nivel |
| `docs/**/*.md` | patrón dentro de una carpeta, recursivo |

- Se combinan: `--include src/ --exclude "*.g.dart"` = lo de `src/` menos los generados. El orden de aplicación es include y después exclude.
- Un patrón sin coincidencias se sigue avisando (paso 01); fuera de la raíz sigue siendo error.
- `--only` se saca de CLI, MCP, `Filters`, `FILTER:` y JSON (`scope.rs`: `Scope`, `Group`). Se conserva lo que usen otros pasos (`Group::matches_path` si `--kind` lo necesita); el resto se borra. El caso `-tests` (tests inline) no tiene reemplazo: el usuario lo prefirió así a mantener grupos.

## Tareas

- [x] `allows` incluye un archivo si coincide él o alguna carpeta que lo contiene (`matched_path_or_any_parents`), igual que el exclude.
- [x] Sacar `--only` (`main.rs`, `mcp.rs`, `model.rs`, `retrieve.rs::apply_scope`, `render.rs`, `scope.rs`, `files.rs`).
- [x] Tests en `crates/unicorn-cli/tests/search.rs`: las filas de la tabla del hallazgo, con `--include` y con `--exclude`, y una combinación include+exclude.
- [x] `cli.md`: tabla de sintaxis de rutas; README EN/ES: sacar `--only`.

## Aceptación

- Con la carpeta de prueba: `--include docs/` → `docs/a.md` y `docs/api/b.rs`; `--include ./docs` → lo mismo; `--include src/docs` → `src/docs/c.rs`; `--include docs` → la carpeta `docs/`, `src/docs/` y el archivo `other/docs`.
- `--include src/ --exclude "*.rs"` → nada de `.rs` y solo de `src/`.
- `--only` da error de flag desconocido.
- A-rutas y A-base sin cambios para los patrones que ya funcionaban.

## Implementado

- `UserFilter::allows` (`walk.rs`) usa `matched_path_or_any_parents`: un archivo entra si coincide él o una carpeta que lo contiene.
- `--only` fuera de CLI, MCP, `Query`, `Filters`, `FILTER:` y `walk.rs`. De `scope.rs` quedan `Terms`, `Kinds` y `is_code_path` (lo usa `--near`).
- Tests `include_takes_folders_names_and_file_patterns` y `include_and_exclude_combine` (`tests/search.rs`).
- **Ajuste frente al contrato:** `docs/` coincide con cualquier carpeta llamada `docs`, también `src/docs/`, como en `.gitignore`. La aceptación decía solo la de la raíz; para eso está `./docs`.

## Verificación

- fmt, clippy (también `--no-default-features`), `cargo test --workspace` (todo en verde) y `go vet`/`go test` en `installer/`.
- A-include (privado): con 14acdd7/`s07`, todas las formas con carpeta dan `empty`. Con r2 dan `visible`, y en q07 `--include` de la carpeta trae **las dos** decisivas visibles (sin filtro: `absent|visible`).
- A-rutas: igual que `s07`.

Docs: cli — sintaxis de `.gitignore` igual en `--include`/`--exclude` (`dir/` en cualquier nivel, `./dir` desde la raíz); `--include` acepta carpetas con `matched_path_or_any_parents`; `--only` se sacó.
