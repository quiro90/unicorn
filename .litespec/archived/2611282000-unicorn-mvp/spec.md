# Unicorn — CLI de búsqueda y contexto para agentes (plan por fases)

Estado: **done** (fases 1–3 implementadas y verificadas; archivado 2026-11-28) · Explore: **confirmado** · Implementación de la fase 3 autorizada.

## Objetivo

Unicorn (Unified Navigation, Indexing, Context Optimization & Retrieval Network): CLI multiplataforma en Rust que recupera información de un proyecto y devuelve contexto compacto y verificable para agentes de IA. No es un agente ni usa LLM generativos. El agente formula la consulta; Unicorn explora, clasifica y empaqueta fragmentos originales dentro de un presupuesto.

Plan en tres fases, en este orden (decisión del usuario):

1. **CLI base en Rust** — programa usable de punta a punta sin índice ni modelos.
2. **Skill** — manual mínimo para que un agente use la CLI; validado con tareas reales.
3. **MVP avanzado** — estructura, índice, fusión híbrida, embeddings y métricas.

Meta final (fase 3): demostrar con métricas que Unicorn recupera fragmentos relevantes (Recall@k, MRR, nDCG sobre fixtures) y entrega menos tokens que la exploración manual. El funcionamiento base no requiere modelos; los embeddings locales (incluidos en el MVP) son opcionales y deben demostrar mejora medida sobre el baseline léxico.

## Continuidad

`new` — no existe código previo (el directorio solo contiene tooling LiteSpec en `.claude/`, `.agents/`, `.codex/`). Compatibilidad: `not-applicable`. Desde la fase 1, el formato `--format json` y los nombres de flags pasan a ser contrato público (versionado con `schema_version`).

## Hechos verificados

- Toolchain local: `cargo 1.98.0`, `rustc 1.98.0`, Windows 11 (plataforma de desarrollo principal; objetivo también Linux/macOS).
- Proyecto vacío: sin `Cargo.toml`, sin `.litespec/docs/`.

## Análisis de tecnologías (decisión por componente)

| Componente | Crate(s) Rust | Veredicto | Motivo |
|---|---|---|---|
| Búsqueda directa / regex | `ignore` (walk + `.gitignore` + overrides) + `regex` + `rayon`; `grep-searcher` solo si un benchmark lo exige | **Sí** | Sin índice, rendimiento de ripgrep, respeta ignores. Es el modo base y el *fallback*. |
| BM25 | Implementación propia (≈100 líneas) sobre chunks en memoria; `bm25()` de FTS5 en el índice | **Sí** | Clasificar candidatos de búsqueda directa sin índice; FTS5 lo trae para el índice. |
| Persistencia + FTS | `rusqlite` (feature `bundled`, incluye FTS5) | **Sí** (recomendado) | Un único archivo con metadatos, chunks, símbolos y FTS; actualización incremental trivial por fila; futuro `sqlite-vec` para vectores. Alternativa: `tantivy` (más rápido en corpus grandes, pero segundo almacenamiento para metadatos y más complejidad). |
| Tokenización de código | Propia: separa `camelCase`, `snake_case`, `kebab`, dígitos; conserva token original | **Sí** | FTS5 `unicode61` no parte `setOpacity`; se indexa una columna pre-tokenizada. |
| Tree-sitter | `tree-sitter` + gramáticas por lenguaje (`tree-sitter-rust`, `-python`, `-typescript`, `-javascript`, `-go`, `-dart`…) | **Sí, set reducido** | Símbolos, firmas y límites de chunk coherentes. Cada gramática añade ~0.5–2 MB al binario: elegir pocas. |
| Markdown / texto | Chunk por encabezados (parser simple o `pulldown-cmark`) + ventana de líneas como fallback | **Sí** | Documentación es parte central del contexto. |
| RRF | Propio (fórmula `Σ 1/(k+rank)`, k=60) | **Sí** | Combina BM25 de contenido, símbolo, ruta y (si está disponible) similitud vectorial sin que una señal domine. |
| Búsqueda vectorial | Fuerza bruta coseno en Rust sobre vectores BLOB en SQLite | **Sí** | Para < ~200k chunks es de milisegundos; evita cargar la extensión C `sqlite-vec` y un índice ANN. Reevaluar ANN solo si se mide un cuello de botella. |
| Estimación de tokens | Heurística `ceil(chars/4)` configurable | **Sí** | Evita dependencia (`tiktoken-rs`) y es agnóstica al modelo; se reporta como estimación. |
| CLI | `clap` (derive) | **Sí** | Estándar. |
| Paralelismo | `ignore::WalkParallel` + `rayon` | **Sí** | Walk y parsing por archivo son paralelizables sin compartir estado. |
| Serialización | `serde`, `serde_json` | **Sí** | `--format json`, fixtures de evaluación. |
| Hash de cambios | `xxhash-rust` o `blake3` + mtime/tamaño | **Sí** | Detección incremental barata: mtime/tamaño primero, hash solo si difiere. |
| Embeddings | `llama-cpp-2` (Qwen3-Embedding 0.6B GGUF) y `model2vec-rs` (potion-code-16M-v2) | **Sí, opcional; motor elegido por el instalador** | Ver "Motor semántico". Sin indexación de vectores: perezoso sobre los mejores candidatos. |
| Reranker (Qwen3-Reranker 0.6B GGUF) | `llama-cpp-2` | **Sí, opt-in (paso 11)** | Caro por candidato: lote sobre top-30 con tope de tiempo. |
| Grafo de referencias / expansión | Desde tree-sitter: referencias, rutas y familias | **Sí (paso 09)**, perezoso | Requiere resolución de nombres aproximada por lenguaje; alto riesgo de ruido. |
| PageRank | Propio (personalizado, sembrado por la consulta) | **Sí (paso 09)** | Señal secundaria; sin grafo no tiene sentido. |
| TextRank | — | **Descartado inicialmente** | Selecciona oraciones, no fragmentos originales coherentes; BM25 por sección cubre el caso. Reevaluar para docs largas. |
| Web | `reqwest` + extracción legible (`readability`-like) + `html2md` | **No (fase 4)** | Superficie de red, seguridad y caché propias. |
| MCP | SDK MCP de Rust (`rmcp`) | **No (fase 4)** | El núcleo como librería lo hace trivial después. |

## Arquitectura

Workspace Cargo con dos crates, sin traits de plugin prematuros:

- `crates/unicorn-core` (lib): `walk` (filtros/ignores/sensibles), `chunk` (tree-sitter + markdown + líneas), `retrieve` (direct, index), `score` (BM25, RRF, señales), `context` (empaquetado por presupuesto), `index` (SQLite), `model` (tipos `Query`, `Candidate`, `Fragment`, `Response`).
- `crates/unicorn-cli` (bin `unicorn`): parseo de flags y formatos de salida.

Tres etapas separadas y testeables por separado (tipos de frontera):
1. **Recuperación** `Query → Vec<Candidate>`: recall alto; el límite interno de candidatos (p. ej. 500 chunks) es independiente de los límites de salida.
2. **Evaluación** `Vec<Candidate> → Vec<Ranked>`: RRF de señales, deduplicación (solapamiento de rangos en un mismo archivo), umbral `--min-score`, banderas de calidad (`low_confidence`, `few_matches`, `terms_missing`).
3. **Contexto** `Vec<Ranked> + Budget → Response`: selección codiciosa por puntuación respetando límites; recorta por límites estructurales (nodo tree-sitter / sección), nunca a mitad de línea; si no cabe completo, entrega firma + rango y marca `truncated`.

### Modos de búsqueda
- `text` (por defecto si no hay índice): literal/términos, walk directo + BM25 en memoria.
- `regex`: motor de ripgrep, ordenado por densidad de coincidencias.
- `symbol` (estructural): coincidencia sobre nombres de símbolos extraídos.
- `hybrid` (por defecto si hay índice): RRF de FTS5/BM25 + símbolo + ruta.
- `semantic`: solo similitud vectorial; requiere feature `embeddings`, modelo descargado e índice con vectores. Si falta algo: error claro con el comando que lo resuelve.
- `hybrid` incorpora la señal vectorial automáticamente cuando hay vectores; sin ellos funciona solo léxico+estructural y lo indica (`SIGNALS: bm25,symbol,path`).

### Indexación
- Ubicación: `.unicorn/index.db` en la raíz del proyecto, creado solo por `unicorn index`; Unicorn escribe `.unicorn/.gitignore` con `*` y excluye `.unicorn/` del walk.
- Incremental: tabla `files(path, size, mtime, hash)`; nuevos/modificados/eliminados por comparación.
- `search` usa el índice si existe; si detecta archivos obsoletos los reindexa al vuelo cuando son pocos (umbral) o los busca en modo directo y avisa `STALE: n files`.
- Sin índice: búsqueda directa funcional en proyectos nuevos (requisito duro).
- Embeddings: sin indexación de vectores; se calculan en la búsqueda para los mejores candidatos y se guardan en caché por hash del fragmento + modelo (ver "Motor semántico").
- Sensibles excluidos por defecto: `.env*`, `*.pem`, `*.key`, `id_rsa*`, `*.p12`, `credentials*`, directorios `.git`; binarios (detección por bytes nulos) y archivos > `max_file_size` (p. ej. 1 MB) omitidos.

## CLI (contrato completo; fase 1 implementa `search` text/regex y `map`)

```
unicorn search <QUERY> [--path P]... [--include G]... [--exclude G]...
    [--mode text|regex|symbol|hybrid] [--context TEXT]
    [--max-files 10] [--max-fragments 20] [--max-fragment-lines 80]
    [--max-tokens 4000] [--max-chars N] [--min-score F]
    [--detail refs|fragments|full] [--format compact|json]
unicorn index [--path P]      # crear/actualizar incremental
unicorn status                # archivos, chunks, obsoletos, tamaño, lenguajes
unicorn map [--path P] [--depth N]   # árbol compacto + símbolos de primer nivel
unicorn eval <fixtures.json> [--k 10] [--mode ...]  # métricas de recuperación
```

- `--context`: términos extra de baja ponderación (no se exigen en coincidencias).
- `--max-fragment-size` se expresa en líneas (`--max-fragment-lines`) por coherencia con chunks estructurales.
- **Prioridad de límites** (todos opcionales, se aplica el más restrictivo): `max-tokens`/`max-chars` (presupuesto duro) > `max-fragments` > `max-files`. Cuando se alcanza un límite se para de añadir, se reportan los omitidos y el límite que cortó (`LIMIT: tokens`).
- `--expand-references`: reservado (fase 3), aceptado y avisado como no implementado — *o* no expuesto hasta implementarse (recomendado: no exponer).
- Ampliar búsquedas anteriores: fase posterior (`--page 2` o `--offset` determinista es más simple que estado de sesión; recomendado `--offset`).

## Formato de respuesta

`compact` (por defecto):
```
QUERY: layer opacity rendering
STATUS: ok|truncated|empty|low_confidence
FILES: 2/18  FRAGMENTS: 2/47  TOKENS: ~1830/4000  LIMIT: fragments
[1] packages/core/layer.dart:45-82 Layer.setOpacity (method) score:0.92 high
match: opacity, layer
<fragmento original, sin numerar>
[2] ...
OMITTED: renderer.dart:200-240 Renderer.flush, ... (+43)
```
- Relevancia en 3 niveles (`high|medium|low`) + puntuación normalizada; se declara como estimación.
- `OMITTED` lista ubicaciones de los siguientes mejores candidatos (barato y permite profundizar con `--detail full --path`).
- `json`: mismos campos con `schema_version`; la lista es `fragments` y los conteos `fragments_count`; `lines: [inicio, fin]`.
- `refs`: solo cabeceras (ruta, rango, símbolo, score) sin contenido.

## Motor semántico (fase 3, opcional; revisado 2026-11-28)

- Un solo binario con dos motores enlazados: **Qwen3-Embedding-0.6B GGUF** vía llama.cpp (opción "calidad", paso 11) y **potion-code-16M-v2** vía `model2vec-rs` (opción "rápida", paso 12b). `<home>/config.toml` elige `semantic = "qwen" | "potion" | "none"`; sin config, solo léxico.
- Los modelos no van en el binario: el instalador (cambio aparte) descarga solo el elegido desde su fuente fija, o más adelante desde el repo.
- La IA no elige el motor: el instalador lo predefine en `config.toml` (también para el MCP futuro); `unicorn status` lo informa y la skill indica cuándo usar `semantic`/`hybrid`.
- **Perezoso, sin indexar vectores:** léxico → K mejores candidatos (30) → un lote al modelo → RRF. Caché por hash de fragmento + modelo en `.unicorn/`; tope de 15 s con caída a léxico. Motivo: vectorizar puchiapp completo con Qwen se estimó en ~90 min (cancelado por el usuario).
- Reranker Qwen3 opt-in, mismo lote y tope.
- Datos de referencia (CoIR): transformer ~59, BM25 42, potion 39, potion+BM25 43. 13 mide el efecto real en puchiapp para que el instalador explique el intercambio.

## Validación y métricas

- `fixtures/`: repos pequeños propios (Rust, TS, Python, Markdown, Dart según decisión) + 1–2 repos reales clonados en `bench/` (no versionados). Fixtures estructurales en Rust; el resto valida markdown y fallback por líneas.
- Archivo de consultas: `{query, args, relevant: [{path, lines|symbol}]}`.
- `unicorn eval` calcula Recall@k, Precision@k, MRR, nDCG@k, tokens entregados, latencia p50/p95.
- Benchmarks: tiempo de index/búsqueda, RAM pico, tamaño de índice (script + `criterion` opcional).
- Comparación con/sin Unicorn en tareas reales de agente: protocolo manual en fase posterior (no automatizable en MVP).

## Fases

Cada fase termina con algo usable y verificable; la siguiente empieza sobre lo que la anterior demostró.

### Fase 1 — CLI base en Rust

Resultado: `unicorn` instalable con `cargo install --path crates/unicorn-cli`, que busca en cualquier proyecto **sin índice** y devuelve contexto compacto con presupuesto.

- Workspace `unicorn-core` + `unicorn-cli`; tipos de frontera `Query`/`Candidate`/`Ranked`/`Response` (las tres etapas ya separadas).
- `search` con modos `text` (por defecto) y `regex`; filtros `--path`, `--include`, `--exclude`; `.gitignore`; exclusión de sensibles, binarios y archivos grandes.
- Fragmentación simple: Markdown por encabezados; resto por ventanas de líneas alrededor de coincidencias, ampliadas hasta líneas en blanco/indentación (sin tree-sitter aún).
- Clasificación BM25 en memoria (tokenizador de código propio) + señal de ruta.
- Constructor de contexto con límites `--max-files`, `--max-fragments`, `--max-fragment-lines`, `--max-tokens`, `--max-chars`, `--min-score`, `--detail`; reporte de encontrados/entregados/omitidos y `LIMIT`.
- Formatos `compact` y `json` (`schema_version: 1`).
- `map`: árbol compacto del proyecto (directorios, conteo de archivos, lenguajes) para orientar al agente.
- Tests de integración con fixtures pequeños en `tests/fixtures/`.

Aceptación: en un proyecto nuevo, `unicorn search "<términos>"` devuelve los fragmentos esperados de los fixtures en top-5; ninguna salida supera `--max-tokens`; `.env` nunca aparece; funciona en Windows y Linux.

### Fase 2 — Skill para agentes

Resultado: `skills/unicorn/SKILL.md` (nuevo), instalable en `.claude/skills/` u otros clientes; ≤ ~60 líneas.

- Contenido: cuándo usar Unicorn vs leer un archivo directamente; comandos y flags esenciales con valores por defecto; cómo formular consultas (términos de dominio + nombres de símbolos, `--include` para acotar); cómo leer `STATUS`, `LIMIT`, `OMITTED`; cómo profundizar (`--detail full --path <archivo>`, subir `--max-tokens`, cambiar a `regex`).
- Validación: protocolo manual con 3–5 tareas reales (incluido este repo) resueltas por un agente con y sin la skill; registrar tokens consumidos, búsquedas adicionales y si la tarea se resolvió. Hallazgos que afecten al contrato de la CLI se aplican antes de la fase 3.
- La skill se actualiza en fase 3 cuando aparezcan modos nuevos (`symbol`, `hybrid`, `semantic`).

Aceptación: un agente con solo la skill completa las tareas del protocolo usando Unicorn sin explorar directorios manualmente, con menos tokens que sin ella (medición registrada en el paso).

### Fase 3 — MVP avanzado

Resultado: recuperación híbrida medida.

1. Fixtures con juicios de relevancia + `unicorn eval` (baseline de la fase 1 medido primero).
2. Tree-sitter Rust: símbolos, firmas y chunks estructurales; modo `symbol`.
3. Índice SQLite FTS5 incremental + `index`/`status` + detección de obsoletos y fallback directo.
4. Fusión RRF y modo `hybrid` (por defecto si hay índice); deduplicación y banderas de calidad.
5. Motor semántico opcional (Qwen perezoso o potion, elegido por el instalador): modo `semantic` y señal vectorial en `hybrid`; comparación medida con `eval`.
6. Benchmarks (tiempo, RAM, tamaño de índice) y actualización de la skill.

Aceptación: ver "Aceptación global".

### Posterior

MCP, web, TextRank (reevaluar). El reranking, el grafo y el PageRank pasaron a los pasos 09 y 11; `--offset` al 14.

## Decisiones tomadas (Explore)

0. Orden por fases: **CLI base → Skill → MVP avanzado** (revisión del usuario, 2026-11-28).
1. Embeddings locales **dentro del MVP (fase 3)**, opcionales (feature + descarga explícita); reranker fuera.
2. Tree-sitter: **Rust + Dart + C#** (revisado por el usuario 2026-11-28; antes solo Rust). Markdown por encabezados y fallback por ventanas de líneas para el resto. Añadir lenguajes = añadir gramática + query de símbolos (patrón reutilizable).
3. Índice: **SQLite + FTS5** (`rusqlite` bundled).
4. Ubicación: **`.unicorn/` en el proyecto**.
Decididas por recomendación técnica (sin objeción): `ort` para inferencia, búsqueda vectorial por fuerza bruta, tokens por heurística chars/4, `--expand-references` no expuesto hasta implementarse, `--offset` para ampliar búsquedas (posterior al MVP).

## Acuerdo Explore

Solicitud del usuario (2026-11-28): desarrollar Unicorn según el documento de visión pegado; "definamos detalle, pensemos y hagamos un litespec". Análisis previo a implementación. Respuestas: embeddings en el MVP; tree-sitter solo Rust; SQLite+FTS5; índice en `.unicorn/`. Revisión: "preferiría primero una skill que tenga el conjunto de instrucciones, luego el MVP (más complejo)… antes de todo eso desarrollar el CLI en Rust".
Autorizaciones: implementación **autorizada para la fase 1** (pasos 01–03) — usuario, 2026-11-28: "desarrolla todas las fases que puedas hasta que termines un cli funcional; si ves decisiones pendientes o acuerdos que debemos tomar me preguntas". Fase 3 autorizada (usuario, 2026-11-28: "Sí, fase 3" a la propuesta de empezar por el benchmark). Repo de benchmark: `puchiapp` (local, decisión del usuario); sus consultas van en `bench/*.local.json` (fuera de git). Archivo **no autorizado**.

## Aceptación global (al cerrar la fase 3)

- `unicorn search` funciona en un proyecto sin índice y con índice, en Windows y Linux.
- Sobre fixtures: Recall@10 ≥ 0.8 y MRR ≥ 0.6 en modo `hybrid` léxico (objetivo inicial, ajustable tras baseline).
- Con un motor semántico configurado (`qwen` o `potion`): `semantic` y `hybrid` vectorial funcionan sin indexación previa, en ≤ 15 s por búsqueda en frío; el informe de `eval` compara léxico, potion y Qwen.
- Sin feature/modelo, todos los modos léxicos funcionan y los errores de `semantic` indican cómo habilitarlo.
- La respuesta nunca excede `--max-tokens`/`--max-chars` y siempre reporta encontrados/entregados/omitidos y el límite activo.
- Indexación incremental: modificar 1 archivo reindexa solo ese archivo.
- Archivos sensibles nunca aparecen en resultados por defecto.

### Verificación global (principal, 2026-11-28, Windows)

| Criterio | Resultado |
|---|---|
| `search` sin índice y con índice | OK (tests de integración; Windows). Linux/macOS sin verificar (aceptado). |
| Fixtures: R@10 ≥ 0.8, MRR ≥ 0.6 en léxico | Fixtures cubiertos por tests; puchiapp (repo real): R@10 0.80, MRR 0.56 (paso 13) — MRR por debajo del objetivo inicial, registrado. |
| Motor semántico sin indexación previa, ≤ 15 s en frío; `eval` compara léxico, potion y Qwen | Sin indexación: OK. Potion ~2.4 s en frío. Qwen en CPU: ~17 s en frío con caída a léxico y aviso; ~2.5 s en caliente. Comparación con `eval`: **excluida del alcance** (usuario; medición aparte). Agentes T5–T7 por motor: hecho (paso 13, `bench/BENCHMARKS.md`). |
| Sin feature/modelo, modos léxicos funcionan y `semantic` explica cómo habilitarlo | OK (verificado con el binario por defecto). |
| Nunca excede `--max-tokens`/`--max-chars`; reporta encontrados/entregados/omitidos y límite | OK (tests del constructor de contexto e integración). |
| Indexación incremental de 1 archivo | OK (paso 12, test `index_updates_only_changed_files…`). |
| Sensibles nunca aparecen | OK (tests de walk). |

Checks finales: fmt, clippy (por defecto y `--features embeddings`) limpios; 146 core + 44 integración OK. Conclusión honesta: el producto está completo y funciona; la calidad semántica (potion vs Qwen vs léxico) y el beneficio con agentes en flujos multiarchivo no están medidos todavía, y Qwen en CPU no cumple el frío de 15 s sin caer a léxico. Listo para `litespec-archive` cuando el usuario lo autorice.

### Cierre

- Autorización de archivo: usuario, 2026-11-28 ("si del spec actual está todo OK entonces, archivamos").
- Verificación: se reutiliza la evidencia anterior (fmt, clippy por defecto y con feature, 146 + 44 tests). Después de ella solo cambiaron documentos y `.gitignore`; el código no cambió.
- Exclusiones registradas:
  - corridas semánticas de `eval` (medición aparte);
  - Linux/macOS sin verificar (aceptado).
- Docs vivos: `.litespec/docs/index.md`, con las notas `cli.md`, `busqueda.md`, `semantica.md` y `benchmarks.md`. Los datos de medición están en `bench/BENCHMARKS.md` y `bench/results/`.
- Siguientes cambios (usuario, 2026-11-28), cada uno con su propio spec:
  1. **MCP local**: la skill sola no alcanza, el MCP es necesario.
  2. **Instalador**: empaqueta unicorn, la skill y el MCP, y descarga solo lo elegido. Detalle en `.litespec/docs/index.md`.

## Índice de pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [01 — Workspace, contrato y constructor de contexto](01-contrato-cli.md) | ninguno | done |
| [02 — Recuperación directa y BM25](02-recuperacion-directa.md) | 01 | done |
| [03 — `map`, README y cierre de fase 1](03-map-y-cierre-fase1.md) | 01, 02 | done |
| [04 — Skill para agentes (fase 2)](04-skill.md) | 01, 02, 03 | done |
| [05 — Ahorro de tokens](05-ahorro-tokens.md) | 04 | done |
| [06 — `eval` y benchmark base](06-eval-benchmark.md) | 05 | done |
| [07 — Tree-sitter, líneas numeradas y refs](07-tree-sitter.md) | 06 | done |
| [07b — Score absoluto y descarte](07b-descarte.md) | 07 | done (trade-off aceptado: R@10 0.70 / nDCG 0.51 / 454 tokens) |
| [07c — Benchmark de costo total con agentes](07c-benchmark-agentes.md) | 07b | done |
| [08 — Ruteo de consulta, BM25F y cobertura](08-ruteo-bm25f-cobertura.md) | 07c | done |
| [09 — Grafo, familias, PageRank personalizado y MMR](09-grafo-familias-mmr.md) | 08 | done (p50 1.41 s > 1.3 s → se adelanta 12) |
| [10 — Expansión de consulta (PRF, stemming, sinónimos)](10-expansion-consulta.md) | 12 | done (código; medición en 13) |
| [11 — Motor semántico Qwen perezoso](11-embeddings-reranker.md) | 10 | done (perezoso; frío al límite en CPU) |
| [12 — Índice SQLite (rendimiento)](12-indice-sqlite.md) | 09 | done |
| [12b — Motor semántico potion](12b-potion.md) | 11 | done |
| [14 — Memoria de búsqueda idéntica y `--offset`](14-memoria-offset.md) | 12 | done |
| [13 — Medición final reducida y cierre fase 3](13-cierre-fase3.md) | 10, 11, 12b, 14 | done (parte B por motor hecha; `eval` semántico diferido) |

Verificación fase 1 (principal, 2026-11-28, Windows): 46 tests, clippy limpio, binario instalado y usado sobre el propio repo. Linux/macOS sin verificar (opcional, usuario).
Decisión del usuario (2026-11-28): rutas de salida relativas al directorio actual (absolutas fuera de él), `/` como separador — implementado en `walk.rs` (`SourceFile.display`), test `paths_are_relative_to_cwd_not_to_path_arg`; 47 tests + clippy OK.
Observación abierta: código de tests compite con código de producción en el ranking (evaluar en fase 3 con `eval`).
Fase 2: skill validada (4/4 correctas, sin ahorro de tokens en repo pequeño; ver 04).
Paso 05: defaults orientados a ahorro; coste marginal −15 % frente a v1, aún +25 % frente a Grep+Read en repo pequeño.
Paso 06: baseline puchiapp R@10 0.80 / MRR 0.59 / nDCG 0.62; agentes +3 % con Unicorn (4/4 correctas). Ocultos incluidos por defecto (decisión del usuario).
Revisión del enfoque (usuario, 2026-11-28, tras 06): se hace 07 ahora, ampliado con líneas numeradas y referencias entre resultados (formato del documento de visión, `refs:[n]`), y se añade 07b para descartar búsquedas/resultados erróneos (score absoluto, corte adaptativo, veredicto `low_confidence` barato). Tras 07b se rehace el benchmark: costo total por tarea contando turnos, tareas de flujo multiarchivo y comparación con un subagente explorador. Ese benchmark decide 08–10 (índice, RRF, embeddings) y un posible modo "contexto" (definición + llamadores + tipos). Reescribir pasos posteriores está aceptado.
Resultado 07c: flujo −49 % de costo frente a Grep/Read, pero 2/4 parciales; búsquedas puntuales +40 %. Replanificación (usuario, 2026-11-28, tras 07c, "Sí, a la spec"): se adoptan algoritmos por falla observada.
- F3 (búsquedas puntuales caras) → ruteo de consulta.
- Precisión → BM25F.
- F5 (comprensión del agente) → informe de cobertura (08).
- F2 y F4 (flujo incompleto, corte agresivo) → grafo perezoso con familias, PageRank personalizado, RRF y MMR (09).
- F1 (vocabulario) → PRF/RM3, stemming y sinónimos (10), y luego embeddings y reranker opcionales (11; reranker incluido por decisión del usuario "si no jode").
El índice (12) pasa a ser solo de rendimiento. El benchmark final (13) repite 07c con 2 corridas en las tareas de flujo. Los pasos 08–11 anteriores (índice, RRF/hybrid, embeddings, cierre) quedan reemplazados.
Motor semántico (usuario, 2026-11-28): Qwen3-Embedding-0.6B y Qwen3-Reranker-0.6B en GGUF Q8_0, con llama.cpp embebido estático. El runtime no descubre nada: home = padre de `bin/`, `config.toml` escrito por el instalador y aviso único si falta algo. El instalador (Rust o Go, ES/EN, multi-SO, verifica sha256) es un cambio LiteSpec aparte y posterior. Detalle en 11.
Continuación: 08 y 09 verificados; se adelanta 12 por latencia. Orden restante: 12 → 10 → 11 → 13. Sin benchmarks de agentes hasta 13 (usuario: "no quiero volver a medir hasta que finalicemos todo"); `eval` solo como regresión interna. En 12 se retoma la implementación parcial tras la detención del primer agente, confirmada por el usuario.

Revisión del usuario (2026-11-28, tras verificar 09–12): todas las mediciones se agrupan en 13 con presupuesto reducido (máx. 8 corridas de `eval`, 5 hechas, y 3 agentes, reutilizando A y C de 07c); ejecución autorizada ("Aprobado, ejecútalo"). Parte A léxica hecha: sinónimos activos por defecto (R@10 0.75 → 0.80).
Revisión del usuario (2026-11-28, tras cancelar `index --embed`): "una búsqueda debe ser cuestión de segundos". Se rediseña 11 como Qwen perezoso (sin indexar vectores, lote sobre 30 candidatos, caché por hash, tope 15 s), se añade 12b (potion, motor rápido) y 14 (memoria de búsqueda idéntica + `--offset` explícito; sin exclusiones implícitas si cambia algún parámetro). Un binario con ambos motores; el instalador elige cuál y descarga solo ese modelo. Orden: 11 → 12b → 14 → 13. La implementación de 11, 12b y 14 queda cubierta por la autorización de la fase 3.

Revisión del usuario (2026-11-28, tras el smoke de 11): "desarrolla todo… quiero ver listo el producto… no hagas pruebas exhaustivas o benchmark… que el código esté OK, limpio y que funcione (compilación/test), nada más; las mediciones las hacemos aparte". Consecuencias: en 11 se acorta el texto por candidato (~64 tokens) para acercar el frío al tope de 15 s; en 13 las corridas `eval` 4–6 y la parte B con agentes quedan **diferidas a una medición aparte** (fuera de este cierre); 13 se limita a skill, README y verificación por compilación y tests. Los criterios de aceptación que dependen de medición quedan registrados como pendientes de esa medición.

Foco de la medición aparte (usuario, 2026-11-28): "no me interesa comparar Qwen vs potion… en esta etapa, ver el más rápido vs el indexador de Claude; después lo haré con opencode con un modelo más pequeño (prueba futura)". La medición pendiente es **Unicorn con potion (skill + `semantic = "potion"`) frente a la búsqueda nativa de Claude** (Grep/Read y subagente Explore). Qwen vs potion queda fuera; la prueba con opencode y un modelo pequeño es futura.

Medición con agentes (usuario, 2026-11-28, "una vuelta con potion, otra con común, última Qwen"): 9 agentes en T5–T7 (paso 13, parte B). Léxico 3/3 al 57 % del costo de Grep/Read, Qwen 3/3 al 56 % (más completo, 2× tiempo de pared, sin timeouts), potion 2/3 al 48 %. Para el instalador: Qwen "mejores resultados, requiere un PC más potente"; potion, opción rápida.

## Posterior (ideas registradas)

- **Asociaciones del repo** (usuario, 2026-11-28: "pensarlo para mejora"): calcular en segundos qué palabras e identificadores co-ocurren en el repo, como caché base para PRF y sinónimos. Sin implementar; evaluar tras 13.
- `--exclude` por rango (`path:a-b`) solo si la parte B lo muestra necesario.
