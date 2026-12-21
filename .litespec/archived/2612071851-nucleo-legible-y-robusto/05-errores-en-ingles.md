# 05 · Errores visibles en inglés

**Resultado.** Todo mensaje de error que la CLI imprime al agente (la cadena `-- error: …` con sus `context`) está en inglés, como manda `AGENTS.md`. Los comentarios siguen en español.

**Punto de partida.**
- `NetError::fmt` ([net.rs:67](../../../crates/unicorn-core/src/sources/net.rs)): «no se descarga», «tiempo de espera agotado», «respuesta HTTP», etc.
- Alrededor de 50 mensajes en ~20 archivos usan `bail!`, `anyhow!`, `.context(...)` o `.with_context(...)` en español. Algunos: [index/write.rs](../../../crates/unicorn-core/src/index/write.rs) (`write_gitignore`, raíz que no es directorio), [neural.rs](../../../crates/unicorn-core/src/neural.rs) («falta …»), [exec.rs](../../../crates/unicorn-core/src/run/exec.rs), [engine.rs](../../../crates/unicorn-core/src/engine.rs), [index/schema.rs](../../../crates/unicorn-core/src/index/schema.rs), [keys.rs](../../../crates/unicorn-core/src/sources/keys.rs), [config.rs](../../../crates/unicorn-core/src/config.rs), [admin.rs](../../../crates/unicorn-cli/src/admin.rs).
- La CLI imprime la cadena completa ([main.rs:117](../../../crates/unicorn-cli/src/main.rs)).

**Decisiones.**
- Alcance: mensajes de error y avisos que llegan a la salida de `unicorn` (también los de `unicorn memory`/`admin` que lee el Manager, que los muestra tal cual). No se traducen comentarios, nombres internos ni textos de tests que no comparan mensajes.
- Mensajes cortos y concretos («cannot create {dir}», «missing {file} in {dir}», «timed out», «HTTP {code}», «not text ({mime})»).
- Si el Manager compara algún texto de error de la CLI, se ajusta en el mismo paso (buscar en `installer/`).

**Tareas**

- [x] Recorrer los `bail!`/`anyhow!`/`context`/`with_context`/`write!(f, …)`/`Err(format!(…))` de los dos crates y traducir los que están en español.
- [x] Ajustar los tests que comparan esos textos.
- [x] Revisar `installer/` por comparaciones con textos de error de la CLI.

**Comprobaciones (requeridas).**
- Test de la CLI: `unicorn web` contra un servidor en 127.0.0.1 que responde 500 → el error termina en `HTTP 500`, sin español.
- Una búsqueda (grep) sobre los dos crates sin resultados en español en esos macros, salvo tests y comentarios.

**Hecho (2026-12-07).** ~90 textos en 30 archivos: errores, avisos (`warnings`, notas de página, razones de bloqueo y de salud de fuentes) y el `eprintln` de la caché. Sin tocar: `stats_view` (ya bilingüe para personas), datos multilingües (`synonyms.rs`, listas de ruido de `distill`) y textos de tests que no comparan mensajes. Tests ajustados: `web_sources.rs`, `net_tests.rs`, `sources/tests.rs`, `settings.rs`, `neural.rs`, `server.rs` y `installer/advanced_test.go` (compara el texto de Rust).
Docs: none (AGENTS.md ya fija la regla).
