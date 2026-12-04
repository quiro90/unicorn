# 03 · Línea `often used with` verificada

**Recorrido actual.** `run/related.rs` agrega `-- related:` (definiciones llamadas por el código mostrado, tope `related_tokens` 120, plazo 400 ms). La salida va por etapas (`run/page.rs`), con topes de `[output]`.

- [x] Después de armar la salida, si hay base: tomar los 1 a 3 primeros archivos mostrados y buscar candidatos con una consulta indexada (`busy_timeout` 20 ms):
  - vecinos por puntaje de esos archivos;
  - archivos usados después de búsquedas de huella parecida (`stats::similar`).
- [x] Filtrar los candidatos que no existen, ya están en la salida o en `-- related:`, o tienen puntaje bajo el umbral (se ve en al menos 2 sesiones o 2 commits; ajuste fino en el bench intensivo).
- [x] **Verificar contra la búsqueda actual:** el candidato tiene que compartir palabras con `--words` o el patrón (en su ruta o en sus primeros 16 KB). Hecho sin el índice `.unicorn` (la ruta y el comienzo alcanzan).
- [ ] Si el daemon de Blink ya está cargado, una similitud calibrada sobre el mismo umbral que usa `related.rs` puede aceptar un candidato sin palabras en común; nunca se levanta el daemon solo para esto. **Pendiente.**
- [x] Hasta 3 archivos en una línea, en inglés: `-- often used with: a/b.rs, c/d.ts`, después de `-- related:`, con tope de 40 tokens dentro de `total_tokens`. Si no hay candidatos verificados, no hay línea.
- [x] No repetir la misma sugerencia en el mismo proyecto durante 10 minutos (como los strikes). Anotar `shown` para el paso 02.
- [x] Pruebas: sin base, salida idéntica byte a byte; base bloqueada (transacción abierta en otro proceso del test), la salida sale igual y a tiempo; candidato sin relación con la búsqueda, sin línea; candidato con palabras, con línea; candidato ya mostrado, excluido; repetición dentro de los 10 minutos, sin línea.

**Aceptación.** La línea solo aparece con candidatos verificados y nunca demora la salida más allá del `busy_timeout`.

**Verificación (2026-12-04).** `suggest.rs` (solo candidatos relacionados, espera de 10 minutos, sin base o ya mostrado no hay línea, un escritor en curso no bloquea: en WAL la lectura no espera). La base se abre solo lectura. Solo en búsquedas (`rg`, `grep`, `Select-String`). Release: p50 3,6 ms, p95 5,9 ms (24 consultas; la primera en frío, 21 ms) con 4 KB por candidato y como mucho 6; con 16 KB y 8 era p95 13,4 ms.
