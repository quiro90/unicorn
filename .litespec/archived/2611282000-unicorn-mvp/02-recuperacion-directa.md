# 02 — Recuperación directa y clasificación BM25

Estado: done · Prerrequisitos: 01
Execution: medium | review: exclusión de sensibles y fórmula de score

## Resultado

`unicorn search` encuentra y clasifica fragmentos reales en cualquier directorio, sin índice, en modos `text` y `regex`, con filtros y protecciones. Rellena `Retrieved` (interfaz del paso 01) sin tocar `build_context`.

## Archivos (nuevos, en `crates/unicorn-core/src/`)

- `walk.rs` — enumeración de archivos. `ignore::WalkBuilder` con `require_git(false)` (respeta `.gitignore` aunque no haya repo), ocultos excluidos, `--include`/`--exclude` vía `ignore::overrides::OverrideBuilder`; varios `--path`.
- `tokenize.rs` — tokenizador de código.
- `chunk.rs` — fragmentación simple.
- `retrieve.rs` — `pub fn retrieve(q: &Query) -> anyhow::Result<Retrieved>`.
- `score.rs` — BM25 y señales.
- Dependencias nuevas: `ignore`, `regex`, `rayon`.

Decisión local: se usa `regex` sobre el contenido leído (archivos ≤ 1 MB) en lugar de `grep-searcher`; más simple y suficiente. Revisar solo si un benchmark lo exige.

## Reglas

**Contrato heredado de 01**: con `detail=full`, el retriever pone el archivo completo en `Candidate.content` (`start_line=1`, `end_line`=última) del candidato de mayor score de cada archivo; `build_context` entrega una vez por archivo. `--mode` solo `text|regex`.


**Exclusiones fijas** (siempre, antes de overrides del usuario): `.git/`, `.unicorn/`, `.env`, `.env.*`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa*`, `id_ed25519*`, `credentials*`, `*.keystore`. Binarios: byte NUL en los primeros 8 KB. Tamaño > 1 MB (`MAX_FILE_BYTES`): omitido y contado en `warnings` (`skipped: n large, m binary`). No hay flag para desactivar las exclusiones sensibles en esta fase.

**Tokenizador**: separa por no-alfanumérico, luego `camelCase`/`PascalCase`/`snake_case`/dígitos; minúsculas; emite también el identificador completo (`setOpacity` → `setopacity`, `set`, `opacity`). Stopwords mínimas (en+es, ~30 palabras). Tokens de 1 carácter descartados.

**Modo text**: términos = tokens de la consulta; términos de `--context` con peso 0.3. Un archivo es candidato si contiene algún término (regex case-insensitive de alternancia de términos escapados). Archivos en paralelo con `rayon`.

**Modo regex**: patrón del usuario tal cual (error → exit 2 con mensaje). `matches` = textos coincidentes distintos (máx. 5).

**Fragmentación**:
- `.md`/`.mdx`: secciones por encabezado ATX; `symbol` = ruta de encabezados (`Instalación > Windows`), `kind = "section"`. Se seleccionan las secciones con coincidencias.
- Resto: ventana por cada línea coincidente; hacia arriba hasta una línea de indentación 0 no vacía (incluida) o 40 líneas; hacia abajo hasta una línea en blanco seguida de indentación 0, o 40 líneas. Ventanas solapadas o contiguas del mismo archivo se fusionan; tope interno 120 líneas.
- `symbol` heurístico: la línea más cercana por encima con menor indentación que case `\b(fn|struct|enum|trait|impl|mod|class|def|function|interface|type|const|let|var|func)\b\s+([A-Za-z_][\w]*)` → identificador; `kind` = palabra clave.

**Score** (estimación, documentada en código):
- BM25 por fragmento (k1 = 1.2, b = 0.75) sobre el conjunto de fragmentos candidatos; IDF con `N` = total de fragmentos candidatos.
- `coverage` = fracción de términos de la consulta presentes en el fragmento.
- `path_bonus` = 0.1 si algún término aparece en la ruta.
- `score = min(1, 0.6 * bm25/bm25_max + 0.4 * coverage + path_bonus)`. Modo regex: `bm25` sustituido por nº de coincidencias.
- `low_confidence = true` si la mejor `coverage` < 0.5 (modo text).
- Tope interno de 500 fragmentos candidatos antes de `build_context`.
- Rutas relativas a la raíz de búsqueda con `/` (también en Windows).

## Fixtures

`tests/fixtures/basic/` (nuevo): ~10 archivos pequeños: Rust con `fn set_opacity` y `struct Layer`, un `.ts`, un `README.md` con secciones, `.env` con `API_KEY=...`, `secret.pem`, un binario con NUL, `generated/` excluible, archivo listado en `.gitignore`, un archivo > 1 MB generado en el test (no versionado).

## Tareas

- [x] `walk.rs` con exclusiones, overrides y `require_git(false)`.
- [x] `tokenize.rs` con tests (`setOpacity`, `layer_opacity`, `HTTPServer2`).
- [x] `chunk.rs` markdown + ventanas + símbolo heurístico, con tests.
- [x] `score.rs` BM25 + combinación, con tests.
- [x] `retrieve.rs` y conexión en `main.rs` (reemplaza el retriever vacío).
- [x] Fixtures + tests de integración (`assert_cmd` como dev-dependency).

## Aceptación

- `unicorn search "layer opacity" --path tests/fixtures/basic` → top-1 es el fragmento con `set_opacity` (`Symbol: set_opacity`), rango coherente (empieza en la línea `fn`/`impl`).
- `unicorn search "API_KEY"` sobre los fixtures → `.env` y `secret.pem` nunca aparecen; el archivo de `.gitignore` y `generated/` (con `--exclude "generated/**"`) tampoco.
- `--include "*.md"` → solo fragmentos de `README.md`, `Symbol` con la ruta de encabezados.
- `--mode regex "fn\s+set_\w+"` → coincidencias con `matches` correctos; regex inválida → exit 2.
- Búsqueda sin coincidencias → `STATUS: empty`, exit 0.
- `cargo test` pasa en Windows.

## Evidencia (ejecución)

- `cargo test --workspace`: 29 tests core (incl. tokenize, chunk, score, walk, context de 01) + 15 de integración (`crates/unicorn-cli/tests/search.rs`) pasan en Windows; `cargo clippy --workspace --all-targets` sin warnings.
- Aceptación verificada por tests: top-1 `layer opacity` = `src/layer.rs:8-21` `Symbol: set_opacity` (arranca en `impl Layer {`); `API_KEY` nunca devuelve `.env`, `secret.pem`, `ignored.txt` (gitignore), `blob.bin` (binario, contado en `skipped: 0 large, 1 binary`) ni `generated/` con `--exclude "generated/**"`; `--include "*.md"` solo `README.md` con `Demo > Capas`; regex `fn\s+set_\w+` -> `matches: ["fn set_opacity"]`; regex inválida y ruta inexistente -> exit 2; sin coincidencias -> `STATUS: empty`, exit 0; archivo > 1 MB generado en el test -> `skipped: 1 large`; `--detail full` entrega el archivo completo una vez.
- Decisiones locales: (1) `--include`/`--exclude` se evalúan con `ignore::overrides::Override` pero fuera del `WalkBuilder` (un override whitelist dentro del walker reactivaría archivos ignorados por `.gitignore`); las exclusiones sensibles se aplican antes. (2) `symbol`: primero la línea de definición del fragmento con más términos de la consulta en común (empate: la más indentada), luego la heurística "hacia arriba" del spec; necesario para que un `impl` con `set_opacity` dé `set_opacity` y no `Layer`. (3) Los términos de `--context` solo pesan en BM25; el matcher y `coverage` usan solo los términos de la consulta. (4) Regex mode: coincidencia por línea; `coverage=1`, sin `path_bonus`. (5) Consulta solo de stopwords: se usan las palabras tal cual. (6) IDF = ln(1 + (N-df+0.5)/(df+0.5)).
- Sin cambios en `context.rs`/`render.rs`/`model.rs`. Dependencias: `ignore`, `regex`, `rayon`, `anyhow` (core); `assert_cmd` (dev, cli).

Executed: executor; corrections: 0
Verificación (principal, 2026-11-28): `cargo test --workspace` → 29 core + 15 integración passed. Release: `search "layer opacity"` sobre fixtures → top-1 `src/layer.rs:8-21 set_opacity`; `--include ".env"` → empty (sensibles no reincluibles); sobre el repo `search "build_context budget"` → top-1 `context.rs build_context`, 43 ms.
Docs: retrieval — include/exclude se aplican tras el walk para no anular `.gitignore` ni exclusiones sensibles; score = 0.6·bm25_norm + 0.4·coverage + 0.1 ruta; símbolo = definición del fragmento con más términos de la consulta.
