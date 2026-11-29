# 11 — Motor semántico Qwen perezoso (opción "calidad")

Estado: done (rediseño perezoso, 2026-11-28) · Prerrequisitos: 10
Execution: medium | review: concurrencia de lote en llama.cpp, tope de tiempo y paridad de la caché por hash

## Motivo de la revisión

La primera versión vectorizaba el repo entero con `index --embed`: en puchiapp se estimaron ~90 min (2.9 M tokens, 1.35 s por fragmento medidos en 5 archivos, un contexto llama.cpp por fragmento, sin lotes). El usuario la canceló: "esto es una búsqueda… debería ser cuestión de segundos; 5 a 15 s para comparar es razonable, 10 minutos no". Decisión: sin indexación de vectores, solo los mejores candidatos léxicos, en lote y con caché.

## Resultado

Con `semantic = "qwen"` en `config.toml` (o `--embed-model` en desarrollo), `text`/`hybrid` reordenan los mejores candidatos léxicos con similitud vectorial, y `--mode semantic` los ordena solo por similitud. Nunca se recorre ni vectoriza el repo entero. Sin configuración, nada cambia.

## Decisiones (usuario, 2026-11-28)

- **Un binario con dos motores:** llama.cpp (Qwen, este paso) y model2vec (potion, paso 12b) van enlazados dentro de `unicorn`. `<home>/config.toml` elige `semantic = "qwen" | "potion" | "none"` (sin config = `none`). Los modelos no van en el binario: el instalador descarga solo el elegido desde su fuente fija (o, más adelante, desde el repo). El instalador es un cambio aparte.
- **Perezoso:** búsqueda léxica → los K mejores candidatos (K = 30, configurable `semantic_candidates`) → **un solo lote** al modelo (varias secuencias por `LlamaBatch`, contexto reutilizado; hoy `inference.rs::decode` crea un contexto por texto) → fusión RRF con el ranking léxico (`neural.rs::merge`).
- **Texto por candidato:** ruta + símbolo + firma + doc + primeras líneas, recortado a 512 tokens (bajar a 256 si no se cumple el tope).
- **Caché:** vector por hash del texto del candidato + id de modelo + dimensión, en `.unicorn/` (tablas `semantic_v1_*` de `vectors.rs` o equivalente). Un archivo modificado cambia el hash y solo se recalcula ese fragmento. Sin `index --embed` (se elimina el subcomando y su flag).
- **Tope de tiempo:** 15 s (configurable `semantic_timeout_s`). Si el lote no termina, se devuelve el resultado léxico con aviso `SEMANTIC: timeout` y los vectores ya calculados quedan en caché.
- **Reranker:** mismo patrón (pares consulta-candidato en lote, top-30, mismo tope). Opt-in con `--rerank` o `rerank = true` en config; peso 0.5 hasta medir.
- Se mantiene de la versión anterior: `inference.rs` (Qwen3 Embedding last-token + L2 a 512 dim, prompt de instrucción en consultas; reranker yes/no), `installation_home()`, `--embed-model`/`--rerank-model`, `--no-rerank`, aviso solo si el instalador configuró un modelo que falta.

## Tareas

- [x] Lote multi-secuencia en `inference.rs` (embeddings y reranker) con contexto reutilizado; test de que el lote da los mismos vectores que de a uno (requiere modelo: test ignorado por defecto).
- [x] `neural.rs`: vía perezosa sobre los K mejores, caché por hash, tope de tiempo, `semantic` en `config.toml`; eliminar `index --embed`.
- [x] Tests sin modelo: caché (acierto/fallo por hash), timeout con un motor falso, `merge`.
- [x] Smoke en puchiapp: latencia de una búsqueda en frío y en caliente (registrar; objetivo 5–15 s en frío para K = 30).

## Aceptación

- Sin config, todo igual (léxico). Con `semantic = "qwen"`: ninguna operación vectoriza más de K candidatos por búsqueda; en puchiapp, una búsqueda en frío termina en ≤ 15 s o cae a léxico con aviso; repetirla no recalcula vectores.
- La calidad se mide en 13.

## Modelos de desarrollo (usuario, 2026-11-28)

- `~/.unicorn/models/qwen3-embedding-0.6b-q8_0/model.gguf`: `Qwen/Qwen3-Embedding-0.6B-GGUF` (oficial), `Qwen3-Embedding-0.6B-Q8_0.gguf`, 639 MB, sha256 `06507c7b…c3e439`.
- `~/.unicorn/models/qwen3-reranker-0.6b-q8_0/model.gguf`: `ggml-org/Qwen3-Reranker-0.6B-Q8_0-GGUF`, 639 MB, sha256 `22c9979c…23429a48`.
- Cada carpeta lleva un `manifest.json` con repo, revisión fija, URL y sha256.

## Estado del código (2026-11-28)

- Compila con `--features embeddings` (`rusqlite` con `fallible_uint`). Build nativo: CMake en PATH (el de VS 18) y `LIBCLANG_PATH=target/native-tools/clang/native`. Binario release en `target/emb/release/unicorn.exe`.
- Funciona la versión anterior (indexación completa): smoke con 2 archivos OK; `hybrid --rerank` 3.2 s. Es la base que este paso transforma.

## Continuación

Executed: executor-then-principal; corrections: 0 (el principal acortó el texto por candidato tras la decisión del usuario).

Evidencia (ejecutor; tests de workspace reconfirmados por el principal): fmt y clippy limpios (por defecto y `--features embeddings`); 145 core + 39 integración OK; tests ignorados de paridad lote-vs-individual OK con los modelos reales (coseno > 0.999, rerank igual). Nuevo `semantic.rs` (traits `EmbedEngine`/`RerankEngine`, `VectorCache` en `<index dir>/semantic.db`, tabla `semantic_v2_vectors(model, dim, digest xxh3-128)`); `vectors.rs` e `index --embed` eliminados; `status` muestra `SEMANTIC:`; claves de config `semantic`, `embed_model`, `rerank_model`, `rerank`, `semantic_candidates` (30), `semantic_timeout_s` (15).

Smoke puchiapp (i7-1355U, CPU): Qwen ~90–100 tokens/s; 30 candidatos × 250–500 tokens ≈ 75–80 s → en frío devuelve léxico con `SEMANTIC: timeout` en 10–14 s, y cada búsqueda llena la caché (15/30 vectores por corrida). Con caché completa: hybrid 1.5 s. Rerank en frío ~20 s → `SEMANTIC: rerank timeout`. Léxico 0.42 s. Flags AVX2 sin mejora.

Decisión del usuario (2026-11-28, "desarrolla todo… no hagas pruebas exhaustivas o benchmark… solo compilación/test"): se aplica la opción recomendada, texto corto. `semantic.rs::candidate_text` = ruta + símbolo + firma (≤ 160 caracteres) + 2 primeras líneas no vacías (≤ 160 caracteres); `inference.rs::DOCUMENT_TOKENS` = 64; reranker con `RERANK_PAIR_TOKENS` = 384 por par (prompt incluido). Cálculo: 30 × ~64 tokens ≈ 1 900 tokens; a ~95 tokens/s queda cerca del tope de 15 s, y si no termina cae a léxico con aviso (la caché completa la siguiente). Principal: fmt, clippy y 145 + 39 tests OK tras el cambio.

Smoke final (principal, release `target/emb`, puchiapp, una corrida cada una): en frío 16.9 s de pared en total (léxico + carga del modelo + 3 lotes de ~490 tokens en ~14 s) → `SEMANTIC: timeout` con caída a léxico y 29/30 vectores en caché; repetida, 2.5 s y `ROUTE: hybrid` (solo 2 vectores nuevos). Aceptación cumplida: nunca más de K vectores, cae a léxico con aviso y no recalcula. El frío sin caída queda al límite en este CPU (registrado para la medición aparte).

Docs: README (motor semántico) — sin indexación de vectores: top-30 léxicos en lote con caché `semantic.db` por hash; tope 15 s con caída a léxico y aviso `SEMANTIC: timeout`; claves de `config.toml`: `semantic`, `embed_model`, `rerank_model`, `rerank`, `semantic_candidates`, `semantic_timeout_s`.
