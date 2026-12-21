# unicorn-context-eval: medir y mejorar el contexto que entrega Unicorn

**Estado:** done. Apply autorizado por el usuario el 2026-11-29 ("Si aplica"), pasos 01–09; el 08 pide OK antes de lanzar agentes y el 09, OK a la propuesta de limpieza.

## Pedido y alcance

- Pedido: [prompt-unicorn-eval.md](../../prompt-unicorn-eval.md) (2026-11-29). Objetivo: que un agente responda bien, con evidencia del repo, al menor costo total; se evalúa la tarea completa.
- Autorizado: línea base y mediciones. **No autorizado aún:** cambios en el funcionamiento de Unicorn (después del OK de Explore y de Apply). Sin commit ni push.
- Fuera de alcance: recall semántico con índice de vectores (cambio propio; ver "Evidencia para recall semántico"), prueba de keys contra el almacén real.
- Continuidad: `extend` de `bench/` (`visible.py`, `prompt-contexto.md`, `results/`); `extend` de la salida de `search`/`read` (COVERAGE, extractos, `TRY`, `defs`) y `replace` de la estimación chars/4. Compatibilidad `breaking-approved` para el JSON (`schema_version` 3) y los defaults de tokens: no hay nada publicado y el usuario pidió sin retrocompatibilidad. Los mismos caracteres por defecto se conservan (`required`, opción b).
- Principio acordado: Unicorn no decide qué es importante; da datos objetivos (qué se ve, dónde se define, qué nombres existen) y la IA decide.

## Protocolo (reproducible)

- **Corpus:** copia de solo lectura de `../pixan_art` (commit 5691612 + cambios locales, 2026-11-29; sin `.claude/.agents/.codex`), 1035 archivos, en el scratchpad. Índice fijo con `UNICORN_INDEX_DIR`; `UNICORN_HOME` temporal con `sources.toml` `web = []` y `[mcp]` vacío (sin fuentes externas). El repo original no se tocó.
- **Preguntas:** 13 en `bench/context-eval.local.json` (privado), con hechos de referencia, líneas decisivas y criterio de "parcial". Dev: q01–q05, q07, q09–q11. **Reservadas para la evaluación final:** q06, q08, q12 y q13. Tipos: definición exacta, lenguaje natural sin identificador, regla con valor/condición, flujo entre archivos, documentación frente a implementación (q05, q06; trampa en q04/q10) y evidencia insuficiente (q11, q13).
- **A (sin agente):** `python -I -X utf8 bench/visible.py run <exe> bench/context-eval.local.json [--set dev] [--style natural|code|regex|all]` clasifica cada rango decisivo de la primera respuesta en `visible|cut|ref|absent` y lista los términos con ✓ que no están en las líneas visibles. `unicorn eval` da R/MRR/nDCG sobre la lista completa.
- **B (agente):** subagente Haiku por pregunta (herramienta Agent, `general-purpose`), prompt de `bench/prompt-contexto.md`, CLI vía envoltorio que registra cada salida; Read solo de rangos reportados. Métricas: `subagent_tokens` (contexto final, lo mide el proveedor), `tool_uses`, duración; los logs dan llamadas, salida de Unicorn (estimación chars/4) y latencia. Costo estimado = (tool_uses + 1) · (50.0k + final) / 2. La base de 50.0k se midió con un agente sin herramientas. `bench/visible.py logs` resume los logs.
- **Tokens reales:** calibración con agentes que solo hacen `cat` de salidas reales de Unicorn a dos tamaños; la diferencia cancela el costo fijo de la llamada.

## Línea base (2026-11-29, `main` 6879737, léxico, 1500 tokens)

Detalle por pregunta: `bench/results/contexto-base.csv`; ejemplos y fallos en `bench/context-eval-baseline.local.md`.

- **Calidad (B, dev, 1 corrida):** 9/9 correctas o "reconoce"; q04 con un dato lateral erróneo tomado de un spec archivado (18 floats; hoy son 20).
- **Primera respuesta:** la evidencia decisiva salió visible en la primera llamada útil solo en q01. Los agentes la encontraron después de adivinar identificadores (2–8 llamadas a Unicorn, mediana 4).
- **Costo:** contexto final 57.5k–67.7k (7.5k–17.7k sobre la base), 3.15M estimados en total; salida de Unicorn de 0.4k a 3.6k tokens estimados por tarea; Unicorn tarda 0.75–3.0 s por llamada; pared del agente 37–103 s.
- **A con consultas fijas en lenguaje natural:** 2/19 rangos decisivos visibles; ninguno `cut`. `eval` (k=30): MRR 0.20, R@30 0.54; en q04, q06, q07, q12 y q13 el fragmento correcto no está entre los 30 primeros.

## Conclusiones provisionales por hipótesis

1. **Recorte:** poco impacto medido. En las consultas reales, 7 de 40 fragmentos con contenido llegaron recortados; en 3 la parte oculta tenía líneas con términos, pero ninguna decisiva. El caso real de pérdida está en Markdown: la sección cortada por la cabeza pierde el dato de la línea 16 de 32.
2. **Descripción:** el costo dominante son las búsquedas exploratorias (q02: 7, q11: 8) y los datos de specs viejos (q04). El texto de la herramienta pesa ~540 tokens estimados (skill) o ~1060 (esquema MCP completo, `SEARCH_GUIDE` ~354).
3. **COVERAGE:** confirmada. 44 de 149 términos marcados con ✓ (30 %) no están en ninguna línea visible; 16 vienen de respuestas con solo refs (`low_confidence` con ✓).
4. **Tokens:** confirmada. Haiku cuenta ~2.27 caracteres por token tanto en código como en Markdown (Δ 5339 tok / 12098 caracteres; Δ 4464 / 10141). chars/4 subestima un 43 %: el presupuesto "1500" entrega ~2600 tokens reales. Un solo factor alcanza (no hace falta separar código y texto).

## Acuerdo de Explore (usuario, 2026-11-29)

- Corregir todo; V-tok con la opción (b): mismo contenido que hoy y número real. "Entregar texto no es malo si es relevante".
- Skill más clara (y `SEARCH_GUIDE` del MCP si hace falta), sin agrandarla: decir que Unicorn no entiende, solo compara palabras, y cómo traducir la pregunta a palabras del código.
- Regex con contexto: probado. `static const (debounce|maxDelay)` encuentra el dato de q02 al primer intento, pero entrega 47 líneas (~590 tokens) por 2 útiles → extractos alrededor de las coincidencias.
- Reducir las búsquedas repetidas del agente: evaluar cómo.
- Pruebas: además de las preguntas, cada pregunta en tres estilos de consulta (frase natural, palabras de código, regex) en el experimento A.
- Bajar el peso de `archived/`: el usuario no está seguro → no se cambia; solo se registra en cada corrida cuándo el agente toma un dato de un spec viejo.
- Todo por LiteSpec (Explore → Propose → Apply), sin cambios directos.
- Índice de vectores: el usuario recuerda que vectorizar el repo tardaba ~90 min y que el motivo no está en `docs/`. Verificado: lo dicen [11-embeddings-reranker.md](../../archived/2611282000-unicorn-mvp/11-embeddings-reranker.md) y [13-cierre-fase3.md](../../archived/2611282000-unicorn-mvp/13-cierre-fase3.md) (Qwen, puchiapp, 2.9 M tokens, 1.35 s por fragmento; cancelado a los 19 min). `semantica.md` solo dice "sin indexación de vectores". Pendiente de decisión: si entra en este cambio o en uno propio.

## Decisiones de Explore (confirmado por el usuario, 2026-11-29)

- q04 (dato de un spec archivado): no se toca el ranking de `archived/` (sería interpretar). Se cubre con la guía (02) y con `defs` (07).
- Índice de vectores: cambio LiteSpec propio después de este (`unicorn-semantic-recall`, potion incremental; medir antes el tiempo). Aquí solo se documenta.
- V-tok: opción (b).

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [01 Línea base A por estilo](01-base-por-estilo.md) | — | done |
| [02 Guía del agente](02-guia.md) | 01 | done |
| [03 COVERAGE honesto](03-coverage.md) | 01 | done |
| [04 Tokens reales](04-tokens.md) | 01 | done |
| [05 Extractos](05-extractos.md) | 03 | done |
| [06 Sugerencia de nombres](06-sugerencias.md) | 01 | done (TRY conservado en B) |
| [07 Definiciones desde documentos](07-defs.md) | 01 | descartado (costo; ver paso) |
| [08 Evaluación con agentes](08-evaluacion-agentes.md) | 02–07 | done |
| [09 Cierre](09-cierre.md) | 08 | done |

Verificación global: fmt, clippy (también `--no-default-features`), `cargo test --workspace` al final; por paso, solo sus tests. Cada mejora se mide con A antes de entrar en B; la que no mejora A se descarta y se registra.

## Evidencia para recall semántico (cambio futuro)

Con consultas en lenguaje natural, q04, q06, q07, q12 y q13 no tienen el fragmento correcto entre los 30 primeros candidatos léxicos (`eval --k 30`): el reordenamiento semántico actual no podría recuperarlos.

## Cierre (2026-11-29)

- Verificación: fmt, clippy (también `--no-default-features`), `cargo test --workspace` (361 tests) y `go vet`/`go test` en `installer/`, en verde tras la limpieza. Prueba de keys contra el Credential Manager hecha (09). CI de windows-arm64 (`release.yml`): user-run check tras el push.
- Docs: `bench/BENCHMARKS.md`, `.litespec/docs/benchmarks.md`, `cli.md`, `busqueda.md`, `semantica.md` e `index.md` (próximos cambios `unicorn-agent-controls` y `unicorn-semantic-recall`).
- Resultado: con Sonnet, "todo" mantiene la corrección (8/9 + 1 parcial; reservadas 4/4) con −18 % de costo en dev y −27 % en reservadas. Limitación: una corrida por caso; el parcial de q04 sin repetir.
- Archivo autorizado por el usuario el 2026-11-29 ("¿Cerramos ahora unicorn-context-eval (archivo y commit)?" → "si terminemos de aplicar el unicorn-context-eval todo lo que falte"), con commit y sin push.
