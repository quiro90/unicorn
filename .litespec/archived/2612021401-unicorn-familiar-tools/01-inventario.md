# 01 Inventario (para confirmar antes de borrar)

Parte del [paso 01](01-limpieza.md). Por cada módulo: qué hace, quién lo usa y qué pasa con él. Las filas **a confirmar** no estaban decididas en el spec.

## unicorn-core

| Módulo | Qué hace | Lo usan | Destino |
|---|---|---|---|
| `index/`, `walk.rs`, `chunk.rs`, `syntax.rs`, `symbol.rs`, `corpus.rs`, `prefilter.rs`, `query.rs` | Índice, recorrido, fragmentos, tree-sitter, carga de archivos, ruteo de consulta | motor | **queda** |
| `tokenize.rs`, `expand.rs`, `synonyms.rs` | Tokens, expansión, sinónimos | motor | **queda** |
| `score.rs`, `retrieve.rs`, `context.rs`, `mmr.rs`, `definition.rs` | Puntaje, recuperación, armado del contexto | motor | **queda** (sin `--near`, `--must`, `--not`, `--kind`, `--prefer`, `offset`) |
| `container.rs`, `suggest.rs`, `tokens.rs` | Esquema de clases, `TRY:`, contador de tokens | contexto, salida | **queda** |
| `model.rs` | Tipos de frontera (`Query`, `Candidate`, `Response`…) | todo | **queda**, sin `Origin::Mcp`, `near`, `scope`, `prefer`, `offset`, `Detail` de la CLI vieja |
| `render.rs` | Render de `search` y `files` (`[n] path:a-b`, cabeceras) | CLI | **se reescribe** en el paso 02 (2 niveles) |
| `files.rs` | Búsqueda por nombre (`unicorn files`) | CLI | **queda por dentro** (respaldo de `find`, `ls`, `rg --files`) |
| `eval.rs` | Recall, MRR, nDCG | `unicorn eval` | **queda** en `unicorn admin eval` |
| `memory.rs` | "Same search again", `--offset` | CLI | **se borra** |
| `near.rs` | `--near` | retrieve, CLI | **se borra** |
| `scope.rs` | `--must`, `--not`, `--kind` | retrieve, CLI | **se borra** |
| `map.rs` | `unicorn map` | CLI | **se borra** |
| `inference.rs` | Qwen con llama.cpp (embeddings y reranker) | `neural.rs` | **queda**, opcional (usuario, 2026-12-01) |
| `neural.rs`, `semantic.rs` | Motor semántico opcional (Qwen o potion), caché de vectores, fusión RRF | retrieve vía `LocalSource` | **quedan** (Qwen y potion, los dos opcionales). Potion **sí está enchufado**: feature `embeddings` (`model2vec-rs`), `semantic = "potion"` en `config.toml`; el instalador compila con `--features embeddings` |
| `graph.rs`, `related.rs`, `fuse.rs`, `family.rs`, `routes.rs` | Grafo de relaciones, PageRank, familias, rutas | `retrieve.rs` (`related::relate_seeded`) | **eliminado** tras medirlo (no sumaba); de `fuse.rs` queda RRF |
| `sources/mcp/` | MCP como fuente (`mcp:<servidor>:<id>`) | registry, read | **se borra** (y `rmcp` como cliente, `tokio` con `process`) |
| `sources/config.rs` | `sources.toml` (web, idioma, límites, `[mcp.*]`) | registry, CLI | **se reescribe** como `unicorn.toml` (paso 02); sin `[mcp.*]` |
| `sources/keys.rs` | Keys de API en el almacén del sistema (Brave, tokens MCP) | web, mcp | **queda** solo para Brave (**a confirmar**) |
| `sources/web/*`, `net.rs`, `guard.rs`, `robots.rs`, `extract.rs`, `store.rs` (caché) | Fuentes web, cliente HTTP, defensas, HTML a Markdown, caché | `web` | **queda** |
| `sources/store/documents.rs` | Índice FTS de documentos externos ya traídos (web y MCP), lo usa `read` para buscar en lo leído | read, registry | **a confirmar: se borra**. La superficie nueva no busca en lo que ya se leyó: `web` va a la red con caché |
| `sources/read.rs` | `unicorn read`: archivo, URL o recurso MCP con secciones | CLI | **se borra** como comando; la parte de URL pasa a `web URL` (paso 05) y la de archivo a `cat`/`sed` (paso 04) |
| `sources/registry.rs`, `merge.rs`, `rank.rs`, `local.rs`, `mod.rs` | Orquestador de fuentes (local + web + MCP en una lista) | `search` | **se simplifica**: sin MCP; local deja de ser una "fuente" (lo maneja el motor nuevo), queda el orquestador web |

## unicorn-cli

| Archivo | Destino |
|---|---|
| `main.rs` | **Se reescribe**: `unicorn <comando conocido> …`, `unicorn admin index\|status\|eval`, `unicorn mcp`. Se van `search`, `def`, `refs`, `files`, `read`, `sources`, `map` y todos sus flags |
| `catalog.rs` | `unicorn sources`: **se borra** (la fuente se elige sola en `web`) |
| `mcp.rs` | **Se reescribe** con una sola herramienta `unicorn` (paso 07) |
| `tests/search.rs`, `tests/read.rs`, `tests/mcp.rs`, `tests/mcp_source.rs` | Los de comandos borrados **se borran**; los del motor se rehacen con la superficie nueva |

## Otros

| Qué | Destino |
|---|---|
| `crates/fake-mcp` | Servidor MCP falso para probar MCP como fuente: **se borra** |
| `crates/unicorn-core/tests/mcp_source.rs` | **se borra** |
| Instalador: motor `qwen`, `--rerank`, modelos Qwen | **quedan**, opcionales: `qwen`, `potion` o `none` |
| Instalador: cliente **"Qwen Code"** | **queda**: es un cliente de IA (como Claude Code), no el modelo |
| Instalador: `sources.go` (`sources.toml`) | **se reescribe** para `unicorn.toml` |
| `skills/unicorn/SKILL.md`, `installer/payload/` | **se reescriben** en el paso 07 |

## Confirmado (usuario, 2026-12-01)

- Qwen queda opcional junto a potion.
- `documents.rs` se borra; queda la caché por URL.
- `keys.rs` queda solo para Brave (opcional).
- Web sobrevive (paso 05) y se suma la captura de `curl`/`Invoke-WebRequest`/`iwr` hacia el proceso de `web URL`.

## Preguntas que se hicieron

1. `sources/store/documents.rs`, el índice de lo ya leído de la web: ¿se borra?
2. `sources/keys.rs`: ¿queda solo para la key de Brave?
3. ¿Algo de la tabla que quieras conservar o sacar distinto?
