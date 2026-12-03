# 01 Limpieza

**Estado:** done (2026-12-03); la parte del instalador pasó al paso 06.

**Resultado:** se quita todo lo que el acuerdo descarta, antes de construir lo nuevo. El binario queda con potion siempre y sin fuentes ni opciones viejas.

## Contrato

- **SearXNG:** borrar `installer/searxng/`, el job `searxng` de `.github/workflows/release.yml` (y `needs: [package, searxng]` → `needs: package`) y `installer/dist/searxng-*`.
- **Fuentes web:** borrar `sources/web/{github,crates,npm,pypi,arxiv}.rs` como fuentes de búsqueda, su registro en `sources/web/mod.rs`, `auto_sources` (`run/web/online.rs`), la forma `web FUENTE "consulta"` y `[web] sources` en `config.rs`. Se quedan `ddg`, `wikipedia`, `stackoverflow`, `hackernews`, `brave` y `reader.rs`. La lectura de URLs de GitHub por su API (releases, issues, PRs) sigue en el lector: si hoy depende de `github.rs`, se mueve al lector.
- **Qwen y reranker:** borrar el motor Qwen (`llama-cpp-2`), el reranker y su configuración; potion queda como único motor.
- **Embeddings obligatorios:** el feature `embeddings` pasa a ser parte fija (sin feature, o por defecto sin camino alternativo); se borran los caminos y tests `--no-default-features` sin motor, y se quita esa variante del CI.
- **Instalador:** borrar `--scope`, `--project`, `scopeProject`, `--agents-md`, `agents.go` y sus tests, la elección de motor (`engineQwen`, `engineNone`) y `--rerank`.
- **Sin legado:** no se agregan avisos ni limpiezas de lo anterior.

## Tareas

- [x] Borrar el borrador de SearXNG y su job.
- [x] Borrar las fuentes descartadas, `auto_sources`, `web FUENTE` y `[web] sources`; ajustar `web_sources.rs` y los tests de `run::web`.
- [x] Quitar Qwen, el reranker y la variante sin embeddings (código, Cargo, CI).
- [x] Quitar alcance por proyecto, `AGENTS.md` y la elección de motor del instalador: **movido al paso 06**, que reescribe esos mismos archivos (así no se tocan dos veces).

## Aceptación

- `cargo build`, `cargo clippy … -D warnings` y `cargo test --workspace` en verde; `cargo tree -p unicorn-cli` sin `llama-cpp-2`.
- `go vet ./...` y `go test ./...` en verde.
- `unicorn web github "x"` ya no elige una fuente (se trata como texto de búsqueda).
- `grep -ri "qwen\|searxng\|agents-md\|scopeProject"` en `crates/`, `installer/` y `.github/` sin resultados.

## Hecho

- Borrados `installer/searxng/`, `installer/dist/searxng-*` y el job `searxng` de `release.yml` (`release` vuelve a `needs: package`).
- Borradas las fuentes `github`, `crates`, `npm`, `pypi`, `arxiv` (y sus fixtures), `auto_sources`, `web FUENTE` y `[web] sources`. `presets()` solo da nombres. `web "consulta"` busca en todas las fuentes registradas (Brave solo con clave). La lectura de GitHub por su API sigue en `reader.rs::github_api`.
- Borrados `inference.rs` (Qwen con llama.cpp), `RerankEngine`, `Semantic`, `rerank*` y `admin eval --rerank*`. `neural.rs` queda solo con potion: `Potion`, `similarities`, `retrieve`; si falta el modelo, léxico con `SEMANTIC: …`. `config.toml` solo acepta `semantic_candidates` y `semantic_timeout_s`. `admin eval --mode text` es la línea de base léxica.
- Sin features `web` ni `embeddings` (solo `test-loopback`): `ureq`, `scraper`, `quick-xml`, `model2vec-rs` y `tokenizers` siempre; `llama-cpp-2` fuera. Sin `#[cfg(feature = …)]`.
- `build.ps1` y `release.yml` sin cmake, libclang ni clang-cl: el binario es Rust puro.
- Verificación: `cargo fmt`, `cargo clippy --workspace --all-targets --locked -- -D warnings` y `cargo test --workspace --locked` en verde (258 núcleo, 13 web, 17 + 7 CLI). `cargo tree -p unicorn-cli` sin llama. `unicorn web github "x"` busca el texto (antes elegía la fuente).
- **Para el paso 02:** Wikipedia falla siempre: `robots.txt` de `es.wikipedia.org` prohíbe `/w/api.php` y el cliente lo respeta. Hay que decidir cómo consultar su API oficial.

Docs: semantica (solo potion, sin features, sin llama.cpp), fuentes (fuentes que quedan; GitHub solo como lectura de URL).
