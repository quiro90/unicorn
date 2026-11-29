# 07b — Score absoluto y descarte de búsquedas erróneas

Estado: done · Prerrequisitos: 07
Execution: medium | review: que el descarte nunca oculte resultados sin avisar (contadores y refs)

## Motivo

El score actual es relativo (`bm25/bm25_max`): el primer resultado siempre vale ~1.0 aunque la búsqueda sea mala, así que `min-score` no descarta casi nada y cada búsqueda llena el presupuesto (~1450 de 1500 tokens en puchiapp). Acuerdo del usuario (2026-11-28): descartar búsquedas y resultados erróneos.

## Decisiones

- **Score absoluto (0..1) por fragmento:**
  - **Cobertura ponderada por IDF:** suma de la IDF de los términos de la consulta presentes en el fragmento, dividida por la suma de la IDF de todos los términos de la consulta. Los términos raros pesan más.
  - **Bonos:** `name_match` (término en el nombre o en la firma del símbolo, desde 07) +0.15; ruta +0.05.
  - **BM25:** solo desempata dentro de la misma cobertura (peso ≤ 0.15).
  - **Penalizaciones multiplicativas:** tests ×0.6 (ya existe); ruido ×0.5 para generado (`*.g.dart`, `*.Designer.cs`, `generated/`), vendorizado (`vendor/`, `third_party/`), lockfiles, y `.claude/` y `.agents/`, salvo que la consulta los nombre.
  - **Documentación:** se calibran los pesos con `eval` y se documenta la fórmula final en `score.rs`.
- **Corte adaptativo:** recorre los resultados en orden y corta en el primer salto donde `score[i+1] < 0.5 * score[0]`. Respeta un mínimo de 1 resultado y los límites existentes. La cabecera indica `CUT: score-gap` (en JSON, `cut: "score_gap"`).
- **Deduplicación:** un fragmento cuyo rango está contenido en otro entregado del mismo archivo se descarta.
- **Veredicto de la búsqueda:**
  - Si el mejor score es < 0.5 (umbral absoluto, calibrable), la búsqueda no entrega contenido.
  - En su lugar devuelve `STATUS: low_confidence`, las 4 mejores refs con `sig:`, y `missing: t1,t2` con los términos de la consulta que no aparecen en ningún candidato.
  - Se mantienen `below_min` y `LOW: n`; nunca se devuelve un `empty` si hubo candidatos.
- **Relevancia:** `high` ≥ 0.75, `medium` ≥ 0.5, `low` < 0.5, ahora sobre el score absoluto. Vuelve a mostrarse en compact en lugar del número (`high`/`medium`). El número queda en JSON.
- **`min-score` por defecto:** 0.5 (relevancia media).

## Tareas

- [x] Nueva fórmula en `score.rs` y `retrieve.rs`, con tests.
- [x] Corte adaptativo, deduplicación por contención y `CUT` en `context.rs`, con tests.
- [x] Veredicto `low_confidence` con `missing:`, con tests.
- [x] Penalización de ruido, con tests.
- [x] Calibrar pesos y umbrales con `eval` (fixtures + puchiapp) y registrar los valores elegidos.
- [x] Actualizar la skill (≤ 25 líneas) y el README.

## Aceptación

- Consulta sin sentido sobre puchiapp (p. ej. `"zebra quantum invoice"`): `low_confidence`, ≤ 200 tokens, con `missing:`.
- Consulta por nombre de puchiapp (n1–n4): 1–3 fragmentos y ≤ 700 tokens de media, sin perder el acierto.
- `eval` en puchiapp (heredado de 07): Recall@10 ≥ 0.75 y nDCG@10 ≥ 0.58 (baseline de 06 con ocultos), con tokens medios ≤ 862 (60 % de 1437). Estado tras 07: R@10 0.70, MRR 0.48, nDCG 0.52, tokens 1351.
- `search "score formula constants" --path crates` (repo Unicorn) entrega la cabecera de `score.rs` con los valores por defecto.
- Lo descartado siempre se refleja en `LOW`, `CUT`, `OMITTED` o `missing`.

## Evidencia (executor, intento 1)

Valores finales: `W_COVERAGE 0.70`, `W_BM25 0.10`, `NAME_BONUS 0.15` (proporcional: min(1, términos en nombre/firma / 3)), `PATH_BONUS 0.05`, tests x0.6, ruido x0.5, `CUT_RATIO 0.9`, `min-score 0.5`, low_confidence si el mejor score < 0.5, relevancia high >= 0.75 / medium >= 0.5. Regex: score = 0.5 + 0.5 * hits/max_hits (toda coincidencia es al menos media). Suma de pesos = 1.0 (sin saturación en 1.0, que empataba los primeros resultados).

Resultados finales (`unicorn eval`): fixtures-basic R@10 1.00 (nDCG 0.94-1.0 segun variante; con la final 1.00 en R@10). puchiapp: R@10 0.70, MRR 0.46, nDCG@10 0.51, tokens 454 (n1-n4: 520 de media). Baseline tras 07: 0.70 / 0.48 / 0.52 / 1351.

Objetivos: tokens <= 862 CUMPLIDO (454); n1-n4 <= 700 CUMPLIDO (520); `zebra quantum token` -> low_confidence, 199 tokens, `missing: zebra,quantum`; `search "score formula constants" --path crates` entrega la cabecera de score.rs (high). NO cumplidos: R@10 >= 0.75 (0.70) y nDCG >= 0.58 (0.51). Los fallos (c1, d1, d2) son de vocabulario (revoked/410, progresivo/progressive, español en docs) y el score no los resuelve: ningun peso probado movio R@10 por encima de 0.70.
Desviaciones: (1) `CUT_RATIO` 0.9 en lugar de 0.5: con min-score 0.5 un corte a 0.5*top es redundante y los scores de consultas por nombre quedan comprimidos (1.0, .98, .86...). (2) `zebra quantum invoice` no tiene candidatos en puchiapp: devuelve `empty` (no hay candidatos) con `missing:` de todos los terminos; con un termino presente (`token`) da low_confidence. (3) NAME_BONUS proporcional en vez de plano. (4) Regex: 0.5+0.5*ratio. (5) Tests CLI actualizados (refs con --mode regex porque el corte elimina el segundo resultado; generated/ ahora es ruido).

Tabla probada (puchiapp R@10 / nDCG / tokens):
| variante | R@10 | nDCG | tok |
|---|---|---|---|
| cov.8 bm.1 name plano .15 cut .5 (inicial) | 0.65 | 0.51 | 874 |
| cov .6/.7/.8 x bm .05/.15 x name 0/.15 (12 combinaciones) | 0.55-0.65 | 0.43-0.53 | 548-1206 |
| + stopwords ingles solo en la consulta (how, are, that...) | 0.55 | 0.50 | 945 (descartado: c3 pasa de rank 6 a 11) |
| name proporcional (.15), cov .8, cut .5 | 0.70 | 0.51 | 829 |
| path .15 en lugar de .05 | 0.50 | 0.46 | 559-595 (peor) |
| name .25 | 0.65-0.70 | 0.43-0.50 | peor |
| cov .7, cut .95 / .9 / .85 / .8 / .7 / .5 | 0.70 | 0.51 | 454 / 454 / 564 / 610 / 639 / 804 |
| min-score .4 / .45 / .55 (cut .85) | 0.70 | 0.51 | 564 (sin efecto) |
Elegida: cov .7, cut .9, min .5.

Comprobaciones: `cargo test --workspace` y `cargo clippy --workspace --all-targets -- -D warnings` limpios. README y skill (18 lineas) actualizados.

## Verificación (principal, 2026-11-28)

`cargo test --workspace` → 56 core + 27 integración passed. puchiapp: R@10 0.70 · MRR 0.46 · nDCG 0.51 · **454 tokens** (−68 % frente a 1437 en 06). Por nombre: 4/4 con MRR 1.0, 182–813 tokens. Consulta absurda: `low_confidence`, 199 tokens, `missing:`. Incumple R@10 ≥ 0.75 y nDCG ≥ 0.58: los fallos (c1, c3, d2) se deben a vocabulario distinto (inglés frente a español, sinónimos), que el score léxico no puede resolver.
Decisión del usuario (2026-11-28): se acepta el trade-off y se pasa a medir con agentes (07c). El vocabulario se decide después.
Executed: executor; corrections: 0
Docs: scoring — score absoluto = 0.70·cobertura IDF + 0.10·bm25 + bono de nombre (hasta 0.15) + 0.05 ruta; tests ×0.6, ruido ×0.5; corte al 90 % del primero; min-score 0.5; low_confidence con missing.
