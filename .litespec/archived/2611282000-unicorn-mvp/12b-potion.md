# 12b — Motor semántico potion (opción "rápida")

Estado: done · Prerrequisitos: 11 (reutiliza su vía perezosa, caché y fusión)
Execution: medium | review: tokenizador y carga offline del modelo

## Resultado

Con `semantic = "potion"` en `config.toml` (o `--embed-model <carpeta potion>` en desarrollo), la señal vectorial la da un modelo estático, sin red neuronal: prácticamente instantáneo, de menor calidad que Qwen.

## Decisiones (usuario, 2026-11-28)

- Crate `model2vec-rs` (MIT, Rust puro; sin ONNX ni llama.cpp), compilado con `--no-default-features --features local-only` (sin descargas). Carga una carpeta local con `tokenizer.json`, `model.safetensors`, `config.json`.
- Modelo: `minishlab/potion-code-16M-v2` (MIT, ~32 MB F16, 256 dim, destilado de CodeRankEmbed). El instalador lo descarga en `<home>/models/potion-code-16m-v2/`.
- Mismo camino que 11: K mejores candidatos léxicos, caché por hash, RRF, tope de tiempo. Como es ~miles de textos/s, el tope casi nunca aplica. Sin reranker (si `rerank = true`, se avisa que requiere `qwen`).
- Interfaz común en `neural.rs`: un enum de motor (`Qwen` | `Potion`) con `embed_query`/`embed_documents`; sin más abstracción.

## Datos de referencia (ficha del modelo, CoIR nDCG@10; no medidos en puchiapp)

Transformer maestro 59.1 · BM25 42.3 · potion-code solo 39.1 · potion + BM25 (RRF) 43.4. En CosQA (lenguaje natural → código): BM25 18.8, potion 24.4. Entrenado con Python, Java, JS, Go, PHP y Ruby; C#, Dart y consultas en español sin datos.

## Tareas

- [x] Dependencia `model2vec-rs` y motor `Potion` en `neural.rs`, selección por `config.toml`.
- [x] Test con un modelo potion mínimo o ignorado si falta el modelo; smoke en puchiapp con latencia.
- [x] Descargar el modelo de desarrollo en `~/.unicorn/models/potion-code-16m-v2/` con `manifest.json` (repo, revisión, sha256). Permiso del usuario 2026-11-28 ("Sí, descárgalo"). Revisión `e9d2a44c…`; `model.safetensors` 32 490 072 B, sha256 `75cf7a6c…227623c` = oid LFS de HF; `tokenizer.json` 1 024 340 B; `config.json` (normalize, float16).

## Aceptación

- `semantic = "potion"`: búsqueda `hybrid` en puchiapp < 1 s adicional en frío; sin config, nada cambia.
- La calidad se mide en 13.

## Continuación

Executed: executor; corrections: 0. Alcance reducido por el usuario: sin benchmarks; solo compilación, tests y un smoke corto.

Evidencia (ejecutor): feature `embeddings` = `llama-cpp-2` + `model2vec-rs` (`local-only`) + `tokenizers` (`fancy-regex`, Rust puro; `esaxx` choca con el CRT de llama.cpp, LNK2038). `Potion` implementa `EmbedEngine` (dim 256, `encode_with_args(…, Some(256), 256)`); `Semantic::for_model(path)`: carpeta con `model.safetensors` → potion, si no → qwen; `semantic = "potion"` usa `embed_model` o `<home>/models/potion-code-16m-v2`; `--rerank` con potion avisa `SEMANTIC: rerank requiere qwen`. fmt y clippy limpios (por defecto y con feature); 146 core + 39 integración OK; test ignorado con el modelo real OK; release con feature compila. Smoke puchiapp en frío: `hybrid` con potion 2.36 s de pared en total (incluye léxico y carga), sin aviso. "< 1 s adicional" no medido contra el léxico aislado (medición diferida).

Docs: README (motor semántico) — `semantic = "potion"` es la opción rápida (~2 s en frío en puchiapp), sin reranker; un solo binario con `--features embeddings` trae ambos motores.
