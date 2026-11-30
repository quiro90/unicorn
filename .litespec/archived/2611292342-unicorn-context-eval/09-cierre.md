# 09 Cierre: documentación, limpieza y CI

**Resultado:** la documentación refleja lo medido y lo conservado, el código tocado queda prolijo y el paso clang-cl del CI queda reducido.

- Documentación: `bench/BENCHMARKS.md` (sección nueva, sin código privado), `.litespec/docs/benchmarks.md`, `cli.md` (COVERAGE, tokens, extractos, `TRY`, `defs`), `semantica.md`: por qué no hay índice de vectores (Qwen sobre todo puchiapp: ~90 min estimados, 2.9 M tokens, 1.35 s por fragmento; cancelado a los 19 min) y la evidencia de recall de este cambio. `index.md`: próximo cambio `unicorn-semantic-recall` (índice de vectores con potion, incremental; medir primero el tiempo de indexación).
- Limpieza (proponer antes qué se toca y esperar OK): código de este cambio y vecinos (`sources/`, `context.rs`, `render.rs`, `mcp.rs`, `installer/`): duplicación, funciones largas, nombres, responsabilidades. Cambios chicos sostenidos por tests; lo grande, como cambio LiteSpec propio.
- CI: en `.github/workflows/release.yml`, paso "Compilador clang-cl (Windows ARM)": exportar a `GITHUB_ENV` solo `PATH`, `INCLUDE`, `LIB` y `LIBPATH`; quitar `CFLAGS`/`CXXFLAGS` con `--target` si el clang del runner ya es ARM nativo. No se puede verificar sin push: queda como user-run check.

## Tareas

- [x] Documentación de arriba.
- [x] Propuesta de limpieza → OK (2026-11-29) → aplicada: el extracto sale de `fit_fragment` a `fit_excerpt` (`context.rs`), sin cambio de comportamiento. `assemble` (199 líneas, previo a este cambio) queda para un cambio propio; `render_compact` se deja (lista de cabeceras).
- [x] Recorte del paso clang-cl (solo `PATH`/`INCLUDE`/`LIB`/`LIBPATH`; `--target` solo si `clang-cl --version` no dice `aarch64`; sin verificar hasta el push).
- [x] Verificación completa (2026-11-29, en verde): fmt, clippy (también `--no-default-features`; con embeddings si se tocó `neural`/`semantic`), `cargo test --workspace`; `go vet`/`go test` en `installer/` si se tocó.
- [x] Prueba opcional de keys contra el Credential Manager (autorizada por el usuario el 2026-11-29, "incluyendo si es que hay pruebas"): `go-keyring Set("unicorn", "UNICORN_KEY_EVALTEST", valor de prueba)` → `OsKeyStore` (vía `default_store()` sin `UNICORN_HOME`) la lee igual; tras `Delete`, `None`. Programas temporales borrados. Con `UNICORN_HOME` la CLI usa a propósito el almacén en memoria, así que la prueba de punta a punta con `unicorn sources` no aplica con un home de prueba.

## Aceptación

- Checks completos en verde; docs sin fragmentos de pixan_art; CI de windows-arm64 verificado por el usuario después del push.

Docs: cli, busqueda, semantica, index — contrato final (tokens/2.4, COVERAGE visible, extractos, `TRY`, constantes), por qué no hay índice de vectores y próximos cambios; `release.yml` exporta solo `PATH`/`INCLUDE`/`LIB`/`LIBPATH` y agrega `--target` solo si el clang-cl no es ARM.
