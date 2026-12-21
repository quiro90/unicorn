# unicorn-stats-calidad

**Estado:** done, archivado (2026-12-03). Sin cambio de versión (sigue **0.2.2**).

Sigue a [unicorn-stats](../2612022130-unicorn-stats/spec.md) (implementado; paso 04 `unicorn admin stats`). Autorización: usuario, 2026-12-03 ("hagamos un lite spec para esto"). Implementación: usuario, 2026-12-03 ("Sí, implementá"). Commit: no (lo hace el usuario).

## Objetivo

Mejorar la calidad del código de estadísticas **sin cambiar el comportamiento ni la salida**:

1. `stats_view.rs` (935 líneas) partido en módulos con una responsabilidad cada uno.
2. `sections()` sin repetición: tabla de secciones y funciones auxiliares.
3. Una sola regla para cerrar una búsqueda y acumular `tries_min`/`tries_max` en `stats.rs`.
4. Decidir, con criterio fijo, si la medición de `page.rs` deja de ser implícita (`thread_local`).
5. Tests claros, sin duplicación, que cubran lo importante.

## Acuerdo (usuario, 2026-12-03)

- **Sin cambios de comportamiento:** misma salida para la IA, mismo `stats.json`, misma ventana (disposición, colores, animación), mismos textos y frases (13 por idioma, solo en el idioma de `[ui] language`).
- **Sin dependencias nuevas.** Comentarios en español, como el resto del repo.
- El punto 4 se hace **solo si no ensucia** las firmas de `page.rs` ni el código de `run/mod.rs`; si no conviene, se deja y se explica por qué (en el paso 04).
- Se actualizan los "Hecho" de los pasos 04 (y 01 si se toca `stats.rs`) de `unicorn-stats` y `.litespec/docs/cli.md` si cambian nombres de archivos o funciones.
- Sin commit; al terminar, resumen de qué cambió, por qué y qué quedó igual.

## Continuidad

- `replace`: `crates/unicorn-cli/src/stats_view.rs` → carpeta `crates/unicorn-cli/src/stats_view/` (paso 01).
- `extend`: `crates/unicorn-core/src/stats.rs` (`Project`: regla de cierre única), tests de `stats.rs`, `run/strikes.rs`, `stats_view` y `tests/cli.rs`.
- `preserve`: `StatsArgs` y el subcomando (`main.rs`/`admin.rs` siguen llamando a `stats_view::run`), `stats::note_page`/`measure` salvo que el paso 04 decida lo contrario, `run::execute_in` por fuera, formato de `stats.json`, salida de búsqueda byte a byte.
- Compatibilidad: ninguna cambia (refactor interno).

## Red de seguridad

Antes de tocar nada (paso 00), se guarda la salida actual de la ventana para datos fijos y se compara al final de cada paso. Es la prueba de "sin cambios"; los tests existentes no alcanzan porque buscan fragmentos (`contains`), no el texto completo.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Foto de la salida actual](00-foto.md) | none | done |
| [01 `stats_view` en módulos](01-modulos.md) | 00 | done |
| [02 `sections()` como tabla](02-secciones.md) | 01 | done |
| [03 Regla única de búsquedas en `stats.rs`](03-cierre-busqueda.md) | 00 | done |
| [04 Medición explícita en `page.rs` (evaluar)](04-medicion-explicita.md) | 00 | done |
| [05 Tests](05-tests.md) | 01, 02, 03 | done |
| [06 Verificación y docs](06-verificacion-docs.md) | 01–05 | done |

01/02 (CLI) y 03/04 (núcleo) no se tocan entre sí.

## Verificación global

- `cargo fmt --all --check`.
- `cargo clippy --workspace --all-targets -- -D warnings`, también con `--no-default-features`.
- `cargo test --workspace`, también con `--no-default-features`.
- La foto del paso 00 coincide byte a byte.
- El aviso del linker "Creando biblioteca unicorn.lib" es previo y se ignora.

## Resultado de la verificación global (2026-12-03)

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` con y sin `--no-default-features`, `cargo test --workspace` (256 del núcleo, 14 web, 10 + 6 del CLI) y con `--no-default-features` (213 + 10 + 6): en verde.
- Foto del paso 00 idéntica byte a byte: 216 vistas de la ventana y la secuencia de `stats.json` con sus totales.
- El paso 04 se evaluó y **no** se hizo (motivo en el paso).
