# 01: Medir crudo por tipo en el núcleo

## Resultado

`stats.json` `v: 2` guarda, por proyecto y por tipo, las llamadas, el crudo y el entregado. Se mide con lo que cada salida ya tiene en memoria. La salida para la IA no cambia.

## Diseño

El diseño común está en `spec.md` § Diseño. Acá van solo los detalles locales.

- **`Kind`**: `Search`, `List`, `Read`, `Document`, `Web`, `Other`, `Hook`.
  - Se serializa en minúsculas y es la clave del mapa en JSON.
  - `Kind::ALL` da el orden de las vistas.
  - `Kind::is_query()` es falso solo para `Hook`.
- **`Found::raw_chars()`**: lo que habría impreso la herramienta.

| Variante | Por cada elemento |
|---|---|
| `Lines` | `ruta:línea:texto\n` (también las líneas de contexto) |
| `Files` | `ruta\n` |
| `Counts` | `ruta:n\n` |
| `Content` | `línea\n` |

- **`note_found`** (en `run/mod.rs`):
  - `Lines` → `Search`;
  - `Files` y `Counts` → `List`;
  - `Content` → `Document` si `content::is_opaque(path)` (documentos y rutas dentro de comprimidos) y `Read` si no.
  - Las anotaciones fuera de `measure` no hacen nada, así que la salida de comandos ya corridos (`after.rs`) no se cuenta dos veces.
- **`Sample`**: se va `top_bytes`; entran `kind: Kind` y `raw_chars: usize`. Si nadie anotó, `measure` usa `Other` con `raw_chars = chars_out`.
- **`Project::track_search(same, raw) -> u64`** reúne en un solo lugar los intentos y el crudo de la búsqueda en curso:
  - Búsqueda nueva: cierra la anterior, `searches += 1`, `tries_cur = 1`, `raw_cur = raw` y devuelve `raw`.
  - Misma búsqueda: `tries_cur += 1` y devuelve `raw − raw_cur` si es mayor (y actualiza `raw_cur`); si no, 0.
- **`Usage`**:
  - `record(raw, out)` suma una llamada.
  - `add(&Usage)` suma otro.
  - `saved() = raw.saturating_sub(out)`.
  - `saved_pct()` redondeado.
  - `Project::usage()` suma todos los tipos y `Project::queries_usage()` todos menos `Hook`.

## Tareas

- [x] `stats.rs` → `stats/{mod,project,usage,measure,fingerprint,store}.rs`, cada test junto a lo que prueba.
- [x] `usage.rs`: `Kind`, `Usage`, `RAW_CAP_TOKENS`.
- [x] `project.rs`: `kinds`, `raw_cur` y `track_search`, sin campos de tokens sueltos. `add` suma `kinds`.
- [x] `store.rs`: lock con `try_lock`, descarte de otra versión y `VERSION = 2`.
- [x] `measure.rs`: `note_page(files, parts)`, `note_raw(kind, chars)` y el `Sample` nuevo, sin `metadata()`.
- [x] `run/found.rs`: `raw_chars()` con test.
- [x] `run/mod.rs`: `note_found` en `local`.
- [x] `run/page.rs`: actualizar las tres llamadas a `note_page`.
- [x] `run/web/online.rs`: `read_url` anota y `Wsm.raw_chars` se suma en `compose`, que se anota en `answer_or_wsm`.
- [x] `unicorn-cli/src/hook.rs`: `record_reduced(&root, before, after)`.
- [x] Tests:
  - `project`: dos intentos suman el crudo mayor una vez y los dos entregados;
  - `usage`: tope, ahorro y %;
  - `store`: otra versión se descarta y con el lock tomado no se escribe;
  - `tests_tools`: `rg` es `search` con crudo anotado; `cat` es `read` con crudo = el archivo; un error es `other` con crudo = entregado;
  - `found`: `raw_chars` de cada variante;
  - `tests/cli.rs`: el hook escribe `"hook":{"calls":1`.
- [x] Docs: `.litespec/docs/cli.md` § Estadísticas y `.litespec/docs/estado.md` (`stats.json` `v: 2`, `stats.lock`).

## Aceptación

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` limpios.
- Los tests de salida existentes no cambian.

## Hecho

Hecho (2026-12-08).

- **Checks:** `cargo fmt --all --check`, `clippy -D warnings` y `cargo test --workspace` limpios (554 core, 30 + 13 CLI, 23 web, 1 sintaxis).
- **Fuera de lo previsto:**
  - `Kind::Other` cubre las consultas sin salida medible.
  - La respuesta de una API inteligente entra en el crudo web tal cual.
  - El test de web es unitario (`compose`: `raw_chars` = las páginas con extracto) en vez de usar un servidor.
- **Prueba real** con `UNICORN_HOME` temporal: `read` ahorra ~94 %. Un `rg` chico entrega más que el crudo (los bloques de contexto) y da 0 %, que es el dato de "en qué no ahorra".
- **Docs:** `cli.md` § Estadísticas (módulos de `stats/`, crudo por tipo, regla de búsqueda, tope y bloqueo); `estado.md` (`stats.json` `v: 2` y `stats.lock`).
