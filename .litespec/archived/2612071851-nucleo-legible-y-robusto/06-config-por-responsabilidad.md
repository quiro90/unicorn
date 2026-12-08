# 06 · `config` dividido por responsabilidad

**Resultado.** La configuración se lee por partes: qué valores hay y sus valores por defecto, cómo se combinan las capas de `unicorn.toml` y qué expone el catálogo al Manager. Sin cambio de comportamiento.

**Punto de partida.** [config.rs](../../../crates/unicorn-core/src/config.rs), 1590 líneas con tres responsabilidades:
- Tipos y valores por defecto (`Output`, `Run`, `Strikes`, `Memory`, `Sessions`, `WebLimits`, `WebConfig`, `Ui`, `Search`, `Recall`, `Semantic`, `Config`), hasta ~395.
- Capas y combinación (`Raw*`, `Layer`, `sessions`/`search`/`semantic`/`secs`, `Config::load` y afines, búsqueda de archivos de proyecto y usuario), ~395–840 y ~1186–1230.
- Catálogo para el Manager (`Bound`, `Setting`, `catalog`, `bound`, `number_text`, `validate_exclude`), ~840–1160, más `save_sessions_args`.

**Decisiones.**
- `config.rs` → `config/mod.rs` (tipos, defaults y la API pública que ya existe), `config/layer.rs` (lo `Raw*`, la combinación y la ubicación de archivos) y `config/catalog.rs` (rangos y ajustes que consume `unicorn admin`). `save_sessions_args` va con el catálogo si solo lo usa `admin`; si no, a `mod.rs`.
- La API pública no cambia (`crate::config::…` sigue igual); los tests de `config` se reparten con su código.
- Solo se mueve código. Si al mover aparece una duplicación obvia entre `Raw*` y los tipos, se anota como pendiente y no se resuelve acá.

**Tareas**

- [x] Partir el archivo y ajustar visibilidades (`pub(super)`) al mínimo.
- [x] Mover los tests junto a su código.
- [x] Actualizar el mapa de `AGENTS.md` y `cli.md` si nombran `config.rs`.

**Comprobaciones (requeridas).** El diff solo mueve código, sin cambios de lógica; `cargo test --workspace` pasa igual; `unicorn admin` (catálogo) devuelve el mismo JSON que antes. Comparar con la salida de `out/` previa (test de la CLI si existe; si no, comparación manual).

**Hecho (2026-12-07).** `config/mod.rs` (tipos y defaults), `config/layer.rs` (capas, fusión, validación, archivos, `save_sessions_args`), `config/catalog.rs` (`numbers`, `Bound`, `BOUNDS`, `Setting`, `catalog`, rangos y exclusiones), `config/tests.rs`. API pública igual (reexportes). Solo se movió código. Pendiente anotado: `Raw*` + `Layer::over` + los `unwrap_or` repiten cada campo tres veces; fusionar las tablas TOML antes de deserializar eliminaría `over` (cambio de lógica, fuera de este paso).
Docs: cli y estado — `config/` con sus tres partes; mapa de AGENTS.md.
