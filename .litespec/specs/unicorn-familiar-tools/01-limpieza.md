# 01 Limpieza

**Estado:** pending.

**Resultado:** queda solo el motor útil (índice, búsqueda, ranking, lector web), sin los comandos, flags y módulos que la superficie nueva no usa. Los pasos siguientes construyen sobre una base chica.

## Contrato

- **Primero un inventario, después se borra.** Por cada módulo de `unicorn-core` y `unicorn-cli`: qué hace, quién lo usa y si la superficie nueva lo necesita. **El usuario confirma la lista antes de eliminar.**
- **Se eliminan** (decidido):
  - comandos `search`, `def`, `refs`, `files`, `read`, `sources` y `map` (los reemplazan los comandos nuevos);
  - la memoria de búsquedas (`memory.rs`, `UNICORN_SESSION`, "same search again", `--offset`, `--fresh`);
  - MCP como fuente (`sources/mcp`, `mcp:<servidor>:<id>`, `[mcp.*]` en la configuración);
  - los flags que no quedan en la superficie final: `--prefer`, `--near`, `--must`, `--not`, `--kind`, `--max-chars`, `--max-fragments`, `--min-score`, `--detail`, `--mode`, `--limit`, `--format`, `--context` y los de desarrollo de modelos en la CLI de la IA.
- **También se eliminan** (decidido con el usuario, 2026-12-01):
  - `near.rs` (`--near`), `scope.rs` (`--must`/`--not`/`--kind`; los reemplazan `-g` y `-t`), `map.rs` (`unicorn map`);
  - el cliente MCP (`sources/mcp`, dependencia `rmcp` como cliente);
  - Qwen y el reranker: `inference.rs`, la dependencia `llama-cpp-2` y la parte de `neural.rs`/`semantic.rs` que los usa. Es lo más pesado y lento del proyecto.
- **Se mantiene** (decidido):
  - motor: índice (`index/`, `walk.rs`, `chunk.rs`, `syntax.rs`, `symbol.rs`), `corpus.rs`, `prefilter.rs`, `query.rs` (identificador o lenguaje natural: base de "código antes que docs");
  - tokenización y sinónimos (`tokenize.rs`, `expand.rs`, `synonyms.rs`);
  - puntaje (`score.rs`, `retrieve.rs`, `context.rs`, `mmr.rs`), definiciones (`definition.rs`);
  - salida: `container.rs` (firma y miembros si una clase no entra en el tope), `suggest.rs` (nombres reales del repo como consejo en el strike débil), señales `STATUS`/`weak`/`empty`;
  - `files.rs`, pero por dentro: lo usan `find` y `rg --files`, no es un comando;
  - potion (`model2vec-rs`) como semántica opcional, con `neural.rs`/`semantic.rs` reducidos a ese motor. Comprobar en el inventario que potion está enchufado de verdad. Si suma, se decide al final (paso 08: con y sin potion);
  - lector y fuentes web (`sources/web`, `net.rs`, `robots.rs`, `guard.rs`, caché), `eval.rs` (en `unicorn admin eval`).
- **Se decide midiendo:** el grafo de relaciones (`graph.rs`, `related.rs`, `fuse.rs`, `family.rs`, `routes.rs`, ~1.100 líneas). Primer acierto con y sin él, en los dos corpus; si no suma, se elimina. La fusión RRF de `fuse.rs` queda si la usa potion.
- **`unicorn admin index|status|eval`** agrupa el mantenimiento; `unicorn mcp` sigue siendo el servidor.
- Los tests de lo eliminado se borran; los del motor se adaptan.
- Sin cambios de ranking en este paso: después de limpiar, el motor devuelve lo mismo que antes para la misma consulta (se compara con el binario de referencia del paso 00, en JSON interno o por test).

## Tareas

- [ ] Inventario de módulos y flags, con uso en el bench y dependencias. Confirmación del usuario de lo que falte.
- [ ] Eliminar comandos, flags, memoria, MCP como fuente, `near`, `scope`, `map`, Qwen y el reranker.
- [ ] Medir el grafo de relaciones con y sin él; decidir.
- [ ] Mover `index`, `status` y `eval` a `unicorn admin`.
- [ ] Ajustar tests; fmt, clippy y tests en verde.
- [ ] Comprobar que el ranking no cambió para las consultas de la línea base.

## Aceptación

- `unicorn --help` muestra solo `admin` y `mcp` (los comandos nuevos se suman en los pasos 03–05).
- Mismo primer acierto que la línea base al llamar al motor directo.
