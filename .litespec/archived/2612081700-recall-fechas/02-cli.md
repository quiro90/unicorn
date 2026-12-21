# 02 — Flags en la CLI (`crates/unicorn-cli/src/recall.rs`)

> **Desvío al aplicar (2026-12-08):** el parseo quedó en el núcleo, como `recall::period(since, until, now)`, y no en la CLI. Así usa `civil_from_days` sin hacer pública una función interna del lector de `.xlsx`, y la conversión queda junto al formato de `notes.at`. La función solo convierte texto en fechas; los flags siguen siendo de la CLI. Formatea con segundos (`…T00:00:00Z`), sin milisegundos, y los tests de fechas están en el núcleo. No hay test de clap para «sin consulta y sin flags»: la CLI no tiene tests de parseo, así que se comprobó a mano.

- `RecallArgs`:
  - `query: Option<String>`;
  - `--since <WHEN>` y `--until <WHEN>`;
  - clap exige la consulta o alguno de los dos flags (`required_unless_present_any`).
- `fn bound(when: &str, now_ms: u64, end: bool) -> Result<String>` resuelve cada valor a ISO 8601 UTC:
  - `YYYY-MM-DD`, con mes y día válidos. `--since` va al inicio de ese día; `--until`, al inicio del día siguiente, así el día cuenta completo.
  - `Nh`, `Nd` y `Nw` con N > 0: `now − N`, al milisegundo.
  - Para convertir usa `agents::iso_from_millis` (que queda `pub` en el núcleo) y `civil_from_days`. No se agrega ningún crate.
- Si `since >= until`, falla con `--since must be before --until`.
- Un formato inválido da `invalid date "<valor>": expected YYYY-MM-DD or Nh/Nd/Nw, e.g. 3d`.
- `now` es el mismo que ya recibe `recall`, y se inyecta en los tests.

Tests de `bound`:
- una fecha y sus límites de inicio y fin;
- el cambio de mes y de año (`2026-12-31` con `end`);
- un año bisiesto (`2028-02-29`), y `2026-02-30` rechazado;
- `0d`, `-3d`, `3x` y `3` rechazados;
- `3d` y `2w` contra un `now` fijo;
- `--since` posterior a `--until` da error;
- sin consulta y sin flags, clap da error.
