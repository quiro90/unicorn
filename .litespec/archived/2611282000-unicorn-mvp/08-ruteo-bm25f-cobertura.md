# 08 — Ruteo de consulta, BM25F e informe de cobertura

Estado: done · Prerrequisitos: 07c
Execution: medium | review: que el ruteo no empeore las consultas en lenguaje natural

## Motivo (07c)

- **F3:** las búsquedas puntuales cuestan un 40 % más que con Grep, porque el agente hace llamadas de más.
- **F5:** el agente no sabe qué cubrió y cierra flujos a medias.
- **Precisión:** hoy todo el texto de un fragmento pesa igual.

## Decisiones

- **Ruteo de consulta** (`query.rs`, nuevo):
  - **Identificador:** la consulta tiene 1–3 tokens, alguno con camelCase, PascalCase, snake_case, `.` o `::`, y no tiene stopwords.
    - Va primero por la vía de símbolo exacto (`Mode::Symbol`).
    - Si hay coincidencia exacta, entrega solo esa definición y sus refs directas, en ≤ 300 tokens, con `ROUTE: symbol`.
    - Si no, sigue por la vía `text`.
  - **Lenguaje natural:** el flujo actual, al que se suman los pasos 09 y 10. Muestra `ROUTE: text`.
  - `--mode` explícito anula el ruteo.
- **BM25F:** BM25 por campos con pesos iniciales `name` 3.0, `signature` 2.0, `doc` (comentario de documentación pegado a la definición) 1.5, `body` 1.0 y `path` 0.5. Se calibran con `eval` y se registran.
  - Reemplaza al término BM25 de la fórmula de 07b; la cobertura IDF se mantiene.
  - En archivos sin tree-sitter, `name` y `signature` quedan vacíos.
- **Informe de cobertura:** una línea en la cabecera, `COVERAGE: t1 ✓n · t2 ✓n · t3 ✗`, con los términos de la consulta y la cantidad de fragmentos entregados que los contienen. Reemplaza a `missing:` (un ✗ equivale a un faltante). En JSON va como `coverage: [{term, delivered, candidates}]`.

## Tareas

- [x] `query.rs`: clasificación y ruteo, con tests de ejemplos positivos y negativos.
- [x] BM25F en `score.rs`, con los campos extraídos desde `syntax.rs` y `chunk.rs`, y tests.
- [x] `COVERAGE` en `context.rs`, `render.rs` y JSON, con tests.
- [x] Calibrar con `eval` en fixtures y puchiapp, y registrar los pesos.
- [x] Actualizar la skill (≤ 25 líneas), incluida la regla "nombre exacto conocido → basta una búsqueda".

## Aceptación

- **Consultas por nombre en puchiapp (n1–n4):** MRR 1.0, 1–2 fragmentos y ≤ 300 tokens de media.
- **`eval` en puchiapp:** R@10 ≥ 0.70 y nDCG@10 ≥ 0.51, sin retroceder respecto a 07b.
- **Cobertura:** toda salida `text` muestra `COVERAGE`, y los ✗ coinciden con los términos ausentes.

## Evidencia (ejecución)

- `cargo test --workspace` (99 tests) y `cargo clippy --workspace --all-targets -- -D warnings` limpios. `query.rs` nuevo; `score.rs` con `Fields` + BM25F; `chunk::split_doc` separa `doc` y `body`; `retrieve.rs` refactorizado en funciones pequeñas (`search`, `rank`, `Scoring`, `FileContext`, `exact_symbol`); `COVERAGE` y `ROUTE` en `context.rs`/`render.rs`/JSON (`coverage`, `route`; se elimina `missing`).
- Calibración (puchiapp R@10 / MRR / nDCG / tokens; fixtures-basic siempre R@10 1.0):
  - Base 07b: 0.70 / 0.46 / 0.51 / 454.
  - BM25F pesos de la spec (3.0/2.0/1.5/1.0/0.5), `W_BM25F` 0.10: 0.75 / 0.48 / 0.54 / 496 (incluye ~40 tokens de la línea `COVERAGE`).
  - `W_BM25F` 0.15 (tope de desempate): 0.75 / 0.55 / 0.59 / 497. **Adoptado.**
  - 0.15 + name 5.0/signature 3.0: 0.75 / 0.55 / 0.59 / 510; 0.15 + path 1.0/doc 2.0: igual; 0.15 + name 2.0/signature 1.5: 0.75 / 0.48 / 0.54 / 497; `B` 0.5: sin cambio. Los pesos por campo casi no mueven el resultado: se mantienen los de la spec.
- Resultado tras BM25F + cobertura: puchiapp R@10 0.75, MRR 0.55, nDCG 0.59, 497 tokens; fixtures R@10 1.00.
- **Ruta `mixed` (decisión del padre):** si la consulta tiene palabras con forma de identificador y alguna es un símbolo exacto (corto o cualificado), entrega esas definiciones con contenido (máx. 2) y los mejores resultados de `text` solo como refs, tope 400 tokens, `ROUTE: mixed` (`query::identifier_words` + `retrieve::mixed`; `Route` enum en `model.rs`; `Retrieved.content_cap`; el corte adaptativo mide contra el mejor resultado de texto). Sin coincidencia exacta sigue `text`; las consultas de 1–3 palabras siguen en `symbol`.
- **Resultado final:** puchiapp R@10 0.75, MRR 0.55, nDCG 0.59, 428 tokens de media (antes 497); fixtures R@10 1.00, 104 tokens. n1–n4: MRR 1.0 y 392 tokens de media (393/389/395/391), bajo el tope de 400 (la aceptación original pedía ≤ 300). 103 tests y clippy limpios.
- Skill: 20 líneas; añade la regla de nombre exacto y la lectura de `COVERAGE`.

## Desviaciones y puntos abiertos

- **n1–n4:** resuelto con la ruta `mixed` (ver arriba) en vez de relajar la regla de 1–3 palabras. El tope es 400 tokens (decisión del padre), no los ≤ 300 de la aceptación original; media 392.
- **"Refs directas":** se interpretó como los enlaces `refs:[n]` entre fragmentos entregados; los llamadores reales requieren el grafo del paso 09.
- Tests existentes alterados: `generated_dir_is_noise_unless_named` ahora usa `--mode text` (`API_KEY` ya rutea a símbolo); `unicorn_repo_header_of_score_has_constants` busca `constantes` (el comentario de `score.rs` cambió de idioma); `compact_snapshot` incluye `ROUTE`.
- `missing:` desaparece de compact y JSON (sustituido por `coverage`). Un ✗ significa "ningún fragmento entregado lo contiene" (puede existir en candidatos no entregados; el JSON distingue con `candidates`).
- `Query.mode` pasa a `Option<Mode>` (`None` = ruteo automático); `--mode` de la CLI ya no tiene valor por defecto.

## Verificación (principal, 2026-11-28)

- Tests y lint: `cargo test --workspace` → 69 core + 34 integración, clippy limpio.
- puchiapp: R@10 0.75 · MRR 0.55 · nDCG 0.59 · 428 tokens. Primera mejora de calidad sobre el baseline de 06 (0.75/0.57/0.58 con 1437 tokens).
- Corrección (decisión del principal): ruta `mixed` para consultas que combinan un identificador y palabras. El tope pasa de 300 a 400 tokens. n1–n4: MRR 1.0, ~392 tokens.
- Hallazgo, pasado a 09: si el símbolo exacto es una clase, `mixed` entrega su cabecera truncada (`UpdateLocationShareService` → resumen de la clase, `truncated`) en lugar de un esquema útil.

Executed: executor; corrections: 1
Docs: routing — `query.rs` clasifica en `symbol` (1–3 identificadores), `mixed` (identificador exacto + palabras, definiciones con contenido, el resto como refs, 400 tokens) o `text`. BM25F por campos (name 3, signature 2, doc 1.5, body 1, path 0.5; peso 0.15). La línea `COVERAGE` reemplaza a `missing`.
