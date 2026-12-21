# 01 Limpieza

**Estado:** done (2026-12-01). Inventario confirmado en [01-inventario.md](01-inventario.md).

**Resultado:** queda solo el motor útil (índice, búsqueda, ranking, lector web), sin los comandos, flags y módulos que la superficie nueva no usa. Los pasos siguientes construyen sobre una base chica.

## Contrato

- **Sin retrocompatibilidad** (ver [Reglas](spec.md#reglas-para-quien-implemente-leer-antes-de-empezar)): se borra y se reescribe; nada de alias, migraciones ni código legacy.

- **Primero un inventario, después se borra.** Por cada módulo de `unicorn-core` y `unicorn-cli`: qué hace, quién lo usa y si la superficie nueva lo necesita. **El usuario confirma la lista antes de eliminar.**
- **Se eliminan** (decidido):
  - comandos `search`, `def`, `refs`, `files`, `read`, `sources` y `map` (los reemplazan los comandos nuevos);
  - la memoria de búsquedas (`memory.rs`, `UNICORN_SESSION`, "same search again", `--offset`, `--fresh`);
  - MCP como fuente (`sources/mcp`, `mcp:<servidor>:<id>`, `[mcp.*]` en la configuración);
  - los flags que no quedan en la superficie final: `--prefer`, `--near`, `--must`, `--not`, `--kind`, `--max-chars`, `--max-fragments`, `--min-score`, `--detail`, `--mode`, `--limit`, `--format`, `--context` y los de desarrollo de modelos en la CLI de la IA.
- **También se eliminan** (decidido con el usuario, 2026-12-01):
  - `near.rs` (`--near`), `scope.rs` (`--must`/`--not`/`--kind`; los reemplazan `-g` y `-t`), `map.rs` (`unicorn map`);
  - el cliente MCP (`sources/mcp`, dependencia `rmcp` como cliente);
  - ~~Qwen y el reranker~~: **se mantienen** (usuario, 2026-12-01: "dejalo que sobreviva opcional, máquinas potentes lo mueven sin problema"). Siguen siendo opcionales, igual que potion: el instalador ofrece `qwen`, `potion` o `none`.
- **Se mantiene** (decidido):
  - motor: índice (`index/`, `walk.rs`, `chunk.rs`, `syntax.rs`, `symbol.rs`), `corpus.rs`, `prefilter.rs`, `query.rs` (identificador o lenguaje natural: base de "código antes que docs");
  - tokenización y sinónimos (`tokenize.rs`, `expand.rs`, `synonyms.rs`);
  - puntaje (`score.rs`, `retrieve.rs`, `context.rs`, `mmr.rs`), definiciones (`definition.rs`);
  - salida: `container.rs` (firma y miembros si una clase no entra en el tope), `suggest.rs` (nombres reales del repo como consejo en el strike débil), señales `STATUS`/`weak`/`empty`;
  - `files.rs`, pero por dentro: lo usan `find` y `rg --files`, no es un comando;
  - la semántica opcional: potion (`model2vec-rs`) y Qwen (`inference.rs`, `llama-cpp-2`, reranker), con `neural.rs`/`semantic.rs`. Comprobar en el inventario que potion está enchufado de verdad. Si suma, se decide al final (paso 08: con y sin potion);
  - lector y fuentes web (`sources/web`, `net.rs`, `robots.rs`, `guard.rs`, caché), `eval.rs` (en `unicorn admin eval`).
- **Medido y eliminado** (usuario, 2026-12-01): el grafo de relaciones (`graph.rs`, `related.rs`, `fuse.rs`, `family.rs`, `routes.rs`, ~1.100 líneas). Con grafo, top 3 en 42/62 (llama.cpp) y 15/27 (repo desconocido); sin grafo, 40/62 y 16/27. Bajaba la respuesta en 16 consultas y la subía en 7: PageRank premia lo conectado y la respuesta suele ser una constante suelta. Los tokens no cambiaban (la salida tiene tope). Se borraron `graph.rs`, `related.rs`, `family.rs`, `routes.rs`, las familias (`FAMILY:`) y la segunda pasada por familia; de `fuse.rs` queda solo RRF (la usan la semántica y la fusión web).
- **`unicorn admin index|status|eval`** agrupa el mantenimiento; `unicorn mcp` sigue siendo el servidor.
- Los tests de lo eliminado se borran; los del motor se adaptan.
- Sin cambios de ranking en este paso: después de limpiar, el motor devuelve lo mismo que antes para la misma consulta (se compara con el binario de referencia del paso 00, en JSON interno o por test).

## Tareas

- [x] Inventario de módulos y flags, con uso en el bench y dependencias. Confirmación del usuario de lo que falte.
- [x] Eliminar comandos, flags, memoria, MCP como fuente, `near`, `scope` y `map`.
- [x] Medir el grafo de relaciones con y sin él; decidir.
- [x] Mover `index`, `status` y `eval` a `unicorn admin`.
- [x] Ajustar tests; fmt, clippy y tests en verde.
- [x] Comprobar que el ranking no cambió para las consultas de la línea base.

## Aceptación

- `unicorn --help` muestra solo `admin` y `mcp` (los comandos nuevos se suman en los pasos 03–05).
- Mismo primer acierto que la línea base al llamar al motor directo.
