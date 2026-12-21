# 01 — Workspace, contrato y constructor de contexto

Estado: done · Prerrequisitos: ninguno
Execution: medium | review: reglas de límites en `build_context`

## Resultado

Existe el binario `unicorn` con el contrato público de `search` (flags, formatos `compact`/`json`) y un constructor de contexto que respeta presupuestos. Sin recuperación real todavía: `search` usa un retriever vacío y responde `STATUS: empty`. Las fases siguientes solo enchufan candidatos.

## Archivos (todos nuevos)

- `Cargo.toml` — workspace (`resolver = "3"`, edition 2024), `crates/*`.
- `crates/unicorn-core/` (lib): `model.rs`, `context.rs`, `render.rs`, `tokens.rs`, `lib.rs`.
- `crates/unicorn-cli/` (bin `unicorn`): `main.rs` con `clap` derive.
- `.gitignore` (`/target`, `.unicorn/`).
- Dependencias: `clap` (derive), `serde`, `serde_json`, `anyhow` (solo CLI). Nada más en este paso.

## Interfaces (las consumen los pasos 02 y 03)

```rust
pub enum Mode { Text, Regex }
pub enum Detail { Refs, Fragments, Full }
pub struct Limits { max_files: usize /*10*/, max_fragments: usize /*20*/,
    max_fragment_lines: usize /*80*/, max_tokens: usize /*4000*/,
    max_chars: Option<usize>, min_score: Option<f32>, detail: Detail }
pub struct Query { text: String, mode: Mode, paths: Vec<PathBuf> /*["."]*/,
    include: Vec<String>, exclude: Vec<String>, context: Option<String>, limits: Limits }
pub struct Candidate { path: String /*relativa, separador '/'*/, start_line: u32, end_line: u32 /*1-based, inclusivo*/,
    content: String, symbol: Option<String>, kind: Option<String>, matches: Vec<String> }
pub struct Ranked { candidate: Candidate, score: f32 /*0..=1*/, relevance: Relevance }
pub enum Relevance { High /*>=0.66*/, Medium /*>=0.33*/, Low }
pub struct Retrieved { ranked: Vec<Ranked> /*ordenado desc*/, files_found: usize, low_confidence: bool, warnings: Vec<String> }
pub fn build_context(q: &Query, r: Retrieved) -> Response;
pub fn render_compact(r: &Response) -> String;   // json: serde_json de Response
pub fn estimate_tokens(s: &str) -> usize;        // ceil(chars/4)
```

`Response`: `schema_version: 1`, `query`, `status` (`ok|truncated|empty|low_confidence`), `files {delivered, found}`, `fragments {delivered, found}`, `tokens {used, budget}`, `limit: Option<files|fragments|tokens|chars>`, `fragments: Vec<Fragment>` (path, lines, symbol, kind, score, relevance, matches, truncated, content opcional), `omitted: Vec<String>` (máx. 5 refs `path:a-b Symbol`), `omitted_count`, `warnings`.

## Reglas de `build_context` (decisiones)

Recorre `ranked` en orden:
1. `score < min_score` → descartar (no cuenta como omitido).
2. `fragments == max_fragments` → parar; `limit = fragments`.
3. Archivo nuevo con `files == max_files` → omitir y seguir (puede haber más fragmentos de archivos ya incluidos); `limit = files`.
4. Contenido > `max_fragment_lines` → cortar en límite de línea, `truncated = true`.
5. Coste = tokens estimados de cabecera + contenido renderizado. Si supera lo restante (`max_tokens` y `max_chars`, el más restrictivo): recortar líneas hasta caber; si caben < 3 líneas, parar con `limit = tokens|chars`.
6. `detail=refs`: sin contenido (solo cabecera). `detail=full`: contenido = archivo completo (una vez por archivo), sujeto a las mismas reglas.
Estado: `empty` si no hay candidatos; `low_confidence` si `Retrieved.low_confidence`; `truncated` si hubo `limit` o algún fragmento truncado; si no, `ok`. El total del bloque renderizado nunca supera `max_tokens`/`max_chars` (incluye cabecera global).

## CLI

`unicorn search <QUERY>` con todos los flags de `Limits`/`Query` (`--path`, `--include`, `--exclude` repetibles; `--mode`, `--context`, `--max-*`, `--min-score`, `--detail`, `--format compact|json`). Código de salida: `0` con o sin resultados; `2` en error (mensaje en stderr). Formato compact según "Formato de respuesta" de spec.md (sin `[n]` de referencias cruzadas en esta fase).

## Tareas

- [x] Workspace y dos crates compilando en Windows.
- [x] Tipos de `model.rs` con `serde::Serialize`.
- [x] `build_context` + `estimate_tokens` con tests unitarios de cada regla (candidatos sintéticos).
- [x] `render_compact` y salida JSON; test de snapshot simple (string esperado) para compact.
- [x] `main.rs`: parseo de flags → `Query`; retriever vacío; `--help` legible.

## Aceptación

- `cargo test` pasa; incluye: 30 candidatos de 50 líneas con `--max-tokens 1000` → salida ≤ 1000 tokens estimados, `LIMIT: tokens`, `omitted_count` correcto; `max_files 2` con 3 archivos → fragmentos solo de 2 archivos, `limit=files`; fragmento de 200 líneas con `max_fragment_lines 80` → 80 líneas, `truncated`.
- `cargo run -p unicorn-cli -- search "x" --format json` → JSON válido con `"status":"empty"`, `schema_version: 1`, exit 0.
- `cargo run -p unicorn-cli -- search` (sin query) → exit 2.

## Evidencia y continuación (ejecutor, intento 1)

- `cargo test --workspace`: 11 tests OK (core: cada regla de `build_context`, 30x50 con `--max-tokens 1000`, max_files 2/3, 200 líneas -> 80 truncated, snapshot compact). `cargo build`: 0 warnings.
- `unicorn search "x" --format json` -> JSON válido, `"status":"empty"`, `schema_version:1`, exit 0. `unicorn search` sin query -> exit 2 (clap); query vacía -> exit 2 con mensaje en stderr.
- Desviaciones/decisiones para el paso 02 y el padre:
  - JSON: `Response.fragments` es la lista; los contadores de fragmentos van en `fragments_count {delivered, found}` (el spec nombraba ambos `fragments`). `lines` es `[inicio, fin]`.
  - `--mode` expone solo `text|regex` (symbol/hybrid no existen aún; coherente con "no exponer hasta implementar").
  - `detail=full`: `build_context` no lee archivos; usa `Candidate.content` tal cual y entrega un fragmento por archivo (los demás del mismo archivo se fusionan, no cuentan como omitidos). El retriever (paso 02) debe poner el archivo completo en `content` cuando `detail=full`; `max_fragment_lines` sigue aplicando.
  - Presupuesto: se aplica a toda la salida renderizada en caracteres (min(`max_tokens*4`, `max_chars`)), iterando la reserva de cabecera/OMITTED/WARN; `LIMIT: none` cuando no hay límite. `status=empty` también si todo se descarta por `min_score`. Precedencia: `empty` > `low_confidence` > `truncated` > `ok`.
  - Un parada dura (fragments/tokens/chars) prevalece sobre `limit=files`.

Executed: executor; corrections: 0
Verificación (principal, 2026-11-28): `cargo test --workspace` → 11 passed; `search "x" --format json` → status empty, exit 0; `search` sin query → exit 2. Revisión de `context.rs` (boundary de límites): presupuesto global iterativo correcto.
Docs: cli-contract — JSON usa `fragments` (lista) y `fragments_count`; presupuesto = min(max_tokens*4, max_chars) en caracteres sobre el render completo; precedencia de estado empty > low_confidence > truncated > ok.
