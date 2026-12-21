# 01 · Config, tabla `web_log`, registro por proveedor y CLI puente

**Cubre:** R1, R2, R3, R4, R5 · **Requiere:** ninguno

## Resultado

Rust expone `[web] log_limit` (`0..=500`, defecto `50`) en la configuración y el catálogo, guarda en `web_log` (`~/.unicorn/tmp/sources.db`) 1 fila por cada proveedor consultado en búsquedas y lecturas de página (sin respuestas ni claves, con recorte automático al tope), y `unicorn apis` expone `--log`, `--log-clear` y `--log-trim` para que el Manager consuma el registro sin abrir SQLite.

## Puntos tocados y diseño local

- **Configuración:**
  - `crates/unicorn-core/src/config/mod.rs`: `WebLimits::log_limit: usize` (defecto `50`).
  - `crates/unicorn-core/src/config/layer.rs`: `RawWeb::log_limit: Option<usize>` y mapeo en `web_limits`.
  - `crates/unicorn-core/src/config/catalog.rs`: `("web.log_limit", n(w.log_limit))` en `Config::numbers()` y `int("web.log_limit", "web", "web", "entries", 0.0, 500.0)` en `BOUNDS` (junto al grupo `web` para mantener los grupos contiguos).
- **Nombre corto del asistente:**
  - `crates/unicorn-core/src/agent.rs`: nueva función `pub fn name() -> Option<String>` que devuelve `"claude"` si existe `CLAUDE_CODE_SESSION_ID` o el nombre normalizado del primer proceso ancestro fuera de `SKIP` (sin PID ni timestamp). En `#[cfg(test)]` o si no hay ancestro, devuelve lo que resuelva `from_env` / árbol (sin tocar estado externo).
- **Tabla y operaciones en `Store`:**
  - `crates/unicorn-core/src/sources/store.rs`:
    - Sube `SCHEMA_VERSION` de `3` a `4`.
    - Agrega tabla `web_log (id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL, agent TEXT NOT NULL, query TEXT NOT NULL, url TEXT NOT NULL, provider TEXT NOT NULL, error TEXT NOT NULL, ms INTEGER NOT NULL, chars INTEGER NOT NULL)` e índice por `id DESC` (implícito en `INTEGER PRIMARY KEY`).
    - Nuevo tipo `pub struct WebLogEntry` (`Serialize`, `Deserialize`) y métodos en `Store`:
      - `record_web_log(&self, entry: &WebLogEntry, limit: usize) -> Result<()>` (en una transacción: si `limit == 0`, no inserta; si `limit > 0`, inserta y borra `WHERE id NOT IN (SELECT id FROM web_log ORDER BY id DESC LIMIT ?1)`).
      - `web_logs(&self, limit: usize) -> Result<Vec<WebLogEntry>>` (devuelve de más nuevo a más viejo).
      - `trim_web_logs(&self, limit: usize) -> Result<()>` (`limit == 0` hace `DELETE FROM web_log`; si no, conserva solo los últimos `limit`).
      - `clear_web_logs(&self) -> Result<()>`.
    - Helper `Store::open_default_existing() -> Result<Option<Self>>` (o comprobar si `temp_state_dir().join("sources.db")` existe) para que `--log` y `--log-clear`/`--log-trim` no creen un archivo vacío cuando todavía no hubo uso web.
- **Instrumentación (1 fila por proveedor):**
  - Nuevo helper liviano en `crates/unicorn-core/src/sources/` (o en `store.rs`) para registrar una fila ignorando errores de escritura (`let _ = store.record_web_log(...)`), asegurando que nunca rompa ni bloquee la salida web.
  - `crates/unicorn-core/src/sources/answers.rs`: en `first_answer_with_penalty`, pasar el contexto de log (`query`, `agent`, `log_limit`) o recibir un callback/logger sobre el mismo `Store`:
    - Si un proveedor ya estaba en pausa antes de llamar (`paused().is_some()`), no se anota (no hubo pedido saliente).
    - Si se intenta llamar: medir duración con `Instant::now()`, y anotar `Ok(ans)` (`error: ""`, `chars: ans.text.chars().count()`) o `Err(e)` (`error: Failure::of(&e, classifier).code()` o resumen corto sin cuerpo de respuesta, `chars: 0`).
  - `crates/unicorn-core/src/sources/web/mod.rs`: en `WebSource::search`, medir duración y anotar 1 fila por cada motor ejecutado (gratuitos y de `PaidChain`):
    - En motores con clave (`self.spec.paid`), omitir el registro si ya estaba en pausa antes de la llamada.
    - En `Ok(hits)`: `chars` = suma de caracteres de `title` y `description` de los `hits` devueltos.
    - En `Err(e)`: `error` = motivo corto (`Failure::of` en pagos; texto corto de `NetError` / `blocked` en gratuitos, nunca el cuerpo ni cabeceras), `chars: 0`.
    - `WebSource` recibe `log_limit: usize` (desde `WebConfig` / `WebLimits`) y el `agent` (resuelto una vez por invocación en `online.rs`, para no recorrer el árbol de procesos por cada hilo en paralelo).
  - `crates/unicorn-core/src/run/web/online.rs`:
    - En `read_url` (cubre `unicorn web URL ["pregunta"]` y `curl`/`wget`/`iwr` capturados como página web): medir duración y anotar 1 fila con `provider = "direct"`, `url`, `query`, `error` (vacío o error corto si `reader.read` falla sin ser `NotText` de descarga) y `chars = doc.content.chars().count()`.
    - Las llamadas a `reader.read` dentro de `gather` (extractos internos de una búsqueda) **no** pasan por `read_url` y no se anotan.
    - En `answer_or_wsm`, compartir una única instancia `Arc<Store>` (en vez de abrir dos veces `store()`) y resolver `agent::name()` una sola vez para pasarlo a la cadena de APIs y al WSM.
- **CLI puente:**
  - `crates/unicorn-cli/src/apis.rs`: extender `ApisArgs` con flags mutuamente excluyentes con `--check` y `--resume`:
    - `--log`: lee `Config::load(&cwd)` (para obtener `web.log_limit` efectivo del usuario; usar `Config::load_user()` o `Config::load` sin proyecto para que el Manager siempre lea `~/.unicorn/unicorn.toml`) y emite JSON `{"limit": <n>, "entries": [...]}`.
    - `--log-clear`: vacía `web_log`.
    - `--log-trim`: recorta `web_log` al `web.log_limit` vigente en `~/.unicorn/unicorn.toml`.
  - Nota de borde: comprobar cómo `crates/unicorn-cli/src/settings.rs` carga la configuración de usuario (`Config::load_user` o equivalente) y reutilizar el mismo patrón para no depender del `cwd` del Manager.

## Tareas

- [x] Agregar `web.log_limit` (`0..=500`, paso `1`, defecto `50`) en `config/mod.rs`, `config/layer.rs` y `config/catalog.rs`, con tests de parseo, límites y catálogo.
- [x] Agregar `agent::name()` en `crates/unicorn-core/src/agent.rs` con tests de variable de sesión y proceso ancestro.
- [x] Subir `SCHEMA_VERSION` a `4` en `crates/unicorn-core/src/sources/store.rs`, agregar tabla `web_log` y métodos `record_web_log`, `web_logs`, `trim_web_logs`, `clear_web_logs`, `open_default_existing`, con tests de retención, recorte, límite `0` y recreación desde versión 3.
- [x] Registrar 1 fila por proveedor en `sources/answers.rs`, `sources/web/mod.rs` y `run/web/online.rs` (sin duplicar llamadas a `agent::name()`, sin anotar pausados previos ni extractos internos de `gather`, y sin exponer respuestas/claves).
- [x] Extender `crates/unicorn-cli/src/apis.rs` con `--log`, `--log-clear` y `--log-trim` usando la configuración de usuario, con tests unitarios/integración aislados con `UNICORN_HOME`.
- [x] Correr `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`.

## Aceptación

- `unicorn settings` incluye `web.log_limit` en `tab: "web"`, `min: 0`, `max: 500`, `step: 1`, `default: 50`; `unicorn settings --check` rechaza `-1` y `501` y acepta `0` y `500`.
- Test con servidores locales en `127.0.0.1` y `UNICORN_HOME` temporal:
  - Una búsqueda con 2 motores en paralelo + 1 API que falla y otra que responde deja 4 filas en `web_log` (una por cada proveedor intentado), sin texto de respuesta ni cabeceras/claves.
  - Un proveedor previamente pausado no genera fila nueva.
  - `read_url` (`web URL` y `curl URL`) deja 1 fila con `provider = "direct"`, `url` y `chars > 0`; una descarga (`curl -O`) no deja fila.
  - Con `log_limit = 2`, al insertar 4 filas quedan solo las 2 más nuevas; `trim_web_logs(0)` borra todas y nuevas consultas no insertan filas.
  - `unicorn apis --log` sin `sources.db` devuelve `{"limit":50,"entries":[]}` y no crea el archivo.
- Verificaciones obligatorias en verde: `cargo fmt`, `cargo clippy`, `cargo test --workspace`.

## Resultado verificado

- `cargo fmt --all --check`: OK.
- `cargo clippy --workspace --all-targets -- -D warnings`: OK (0 warnings).
- `cargo test --workspace`: OK (735 unit + 29 `web_sources` + 1 `syntax_snapshots` + 42 `unicorn-cli` + 19 `cli` = 826 tests en verde).
- Docs: `fuentes.md` y `estado.md` actualizados con `web_log` en `tmp/sources.db`, `[web] log_limit` (`0..=500`, defecto `50`) y las flags `--log`/`--log-clear`/`--log-trim` de `unicorn apis`.
