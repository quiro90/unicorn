Usa la skill `litespec-apply` para continuar el cambio LiteSpec `unicorn-mvp` (`.litespec/specs/unicorn-mvp/`). Lee primero `spec.md` y después cada paso antes de implementarlo. La implementación de los pasos 11, 12b, 14 y 13 está autorizada por el usuario (autorización de fase 3 + "Aprobado, ejecútalo"). El archivo (archive) NO está autorizado. Responde al usuario en español.

## Contexto (resumen de lo acordado, 2026-11-28)

Unicorn es una CLI en Rust (`crates/unicorn-core` lib + `crates/unicorn-cli` bin `unicorn`) que busca en un proyecto y devuelve fragmentos originales compactos con presupuesto de tokens para agentes de IA. Pasos 01–10 y 12 están hechos. Estado verificado:
- `cargo build/test --workspace`: 135 tests core + 39 integración OK; clippy y `cargo fmt` limpios.
- Paso 10 (expansión): `--stem`, `--prf` opt-in; **sinónimos activos por defecto** (`--no-synonyms` para apagar; `--synonyms` oculto por compatibilidad). Medido en puchiapp: R@10 0.75 → 0.80 con sinónimos; stem y PRF empeoran o no aportan.
- Paso 12 (índice SQLite FTS5) hecho: `unicorn index` ~2 s en puchiapp, incremental.
- Feature `embeddings` compila (`rusqlite` con `fallible_uint`). Build nativo en Windows: poner en PATH el CMake de Visual Studio (`C:\Program Files\Microsoft Visual Studio\18\Enterprise\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin`) y `LIBCLANG_PATH=<repo>\target\native-tools\clang\native`. Usar `--target-dir target/emb` para el build con la feature (release ~4 min).

Problema que motivó la revisión: la versión anterior del paso 11 vectorizaba todo el repo (`index --embed`). En puchiapp se estimaron ~90 min (2.9 M tokens, 1.35 s por fragmento medido, un contexto llama.cpp nuevo por texto, sin lotes) y el usuario la canceló. Principio del usuario: **una búsqueda debe tardar segundos (5–15 s aceptable para lo semántico), nunca minutos de indexación**; el repo cambia constantemente. No quiere modelos LLM locales que tarden 30 s–1 min por respuesta.

Decisiones vigentes:
1. **Un solo binario con dos motores semánticos enlazados**: Qwen3-Embedding-0.6B GGUF vía llama.cpp (`llama-cpp-2`, opción "calidad") y potion-code-16M-v2 vía `model2vec-rs` (opción "rápida", Rust puro). `<home>/config.toml` elige `semantic = "qwen" | "potion" | "none"` (sin config = solo léxico). `<home>` = padre de la carpeta `bin/` del ejecutable (`neural.rs::installation_home`). En desarrollo se usan `--embed-model`/`--rerank-model`.
2. **Los modelos no van en el binario**: los descarga el instalador (cambio LiteSpec aparte, NO en este trabajo) desde una fuente fija. **La IA no elige el motor**: lo predefine el instalador (también para el MCP futuro); `unicorn status` debe mostrar `SEMANTIC: qwen|potion|none` y la skill le dice a la IA que lo consulte y use `--mode semantic`/`hybrid` solo si hay motor.
3. **Semántica perezosa, sin indexar vectores**: léxico → K=30 mejores candidatos (configurable) → un solo lote al modelo → fusión RRF con el ranking léxico. Texto por candidato: ruta + símbolo + firma + doc + primeras líneas, recortado a 512 tokens (bajar a 256 si no se cumple el tope). Caché de vectores por hash del texto + modelo + dimensión en SQLite (`.unicorn/`). Tope de tiempo 15 s (configurable): si se pasa, devolver el resultado léxico con aviso `SEMANTIC: timeout`. Se **elimina `index --embed`**.
4. **Reranker Qwen3** opt-in (`--rerank` o `rerank = true`), mismo lote y tope, peso 0.5 hasta medir. Potion no tiene reranker.
5. **Memoria de búsqueda (paso 14)**: si se repite **exactamente** la misma búsqueda (misma consulta normalizada y mismos parámetros), devolver lo siguiente sin repetir lo ya entregado (offset implícito). **Si cambia cualquier parámetro, búsqueda normal sin ninguna exclusión automática.** `--offset N` explícito siempre disponible y combinable. Estado en una tabla SQLite en `.unicorn/` (en `index.db` si existe), expira tras 30 min sin uso, `--fresh` reinicia, `UNICORN_SESSION=<id>` separa agentes. Si los archivos cambiaron y el orden ya no coincide, descartar la memoria de esa clave.
6. **Mediciones con presupuesto bajo**: no gastar tokens en benchmarks grandes. Máximo 3 corridas de `eval` más (ya se hicieron 5) y 3 agentes. Si algo sugiere medir más, preguntar al usuario antes.
7. Ideas posteriores (NO implementar ahora): asociaciones de palabras del propio repo como caché base para PRF/sinónimos; `--exclude` por rango `path:a-b`.

## Qué hacer, en orden

**Paso 11 — Qwen perezoso** (`11-embeddings-reranker.md`). Archivos: `crates/unicorn-core/src/inference.rs`, `vectors.rs`, `neural.rs`, `crates/unicorn-cli/src/main.rs`.
- Lote multi-secuencia en `inference.rs` (embeddings y reranker) con contexto reutilizado; hoy `decode()` crea un contexto por texto. `LlamaBatch::add` acepta `seq_ids`; leer cada vector con `embeddings_seq_ith(i)`.
- Vía perezosa sobre los K mejores, caché por hash, tope de tiempo, lectura de `semantic` en `config.toml`; eliminar `index --embed` y la indexación completa de `vectors.rs`.
- Tests sin modelo (acierto/fallo de caché, timeout con motor falso, `merge`) y un test de paridad lote-vs-individual ignorado por defecto (requiere modelo).
- Smoke en puchiapp: latencia en frío y en caliente de una búsqueda `hybrid` (objetivo ≤ 15 s en frío para K=30).
- Modelos de desarrollo ya descargados: `~/.unicorn/models/qwen3-embedding-0.6b-q8_0/model.gguf` y `~/.unicorn/models/qwen3-reranker-0.6b-q8_0/model.gguf`.

**Paso 12b — Potion** (`12b-potion.md`).
- Dependencia `model2vec-rs` con `--no-default-features --features local-only` (más `onig` si hace falta para el tokenizador); cargar carpeta local (`tokenizer.json`, `model.safetensors`, `config.json`) con `StaticModel::from_pretrained(path, None, None, None)`; `encode_with_args` admite lote y longitud máxima.
- Enum de motor `Qwen | Potion` en `neural.rs` con `embed_query`/`embed_documents`; misma vía perezosa, caché y RRF del paso 11.
- Descargar el modelo de desarrollo `minishlab/potion-code-16M-v2` (MIT, ~32 MB) en `~/.unicorn/models/potion-code-16m-v2/` con `manifest.json` (repo, revisión, sha256). Pedir permiso al usuario antes de descargar (indicar nombre, origen y tamaño).
- Smoke en puchiapp: < 1 s adicional en frío.

**Paso 14 — Memoria y `--offset`** (`14-memoria-offset.md`).
- `--offset N` en `search` y en `eval`; cabecera `OFFSET: n`.
- Memoria por clave en SQLite con expiración, `--fresh`, `UNICORN_SESSION`.
- Tests de integración: misma búsqueda dos veces → la segunda no repite; un parámetro distinto → resultado completo; `--offset` explícito; archivo modificado → memoria descartada.

**Paso 13 — Medición y cierre** (`13-cierre-fase3.md`). La parte A léxica ya está hecha (tabla en el paso).
- `eval` en puchiapp con el índice de benchmark: `UNICORN_INDEX_DIR=<repo>/target/bench-index/puchiapp`, `unicorn eval bench/puchiapp.local.json --mode hybrid ...`. Corridas: (4) potion, (5) Qwen perezoso, (6) Qwen + `--rerank`. Registrar R@10, MRR, nDCG@10, tokens, p50 en frío y en caliente. Objetivo: documentar el intercambio velocidad/calidad para el instalador. El motor no es un default del programa.
- Parte B: 3 agentes sonnet, solo variante B (skill + unicorn) en las tareas de flujo T5–T7 de `bench/puchiapp-tasks.local.md`; reutilizar los datos de A y C del paso 07c (no repetirlos). Calificar contra las respuestas verificadas y contar fragmentos repetidos por agente (efecto del paso 14).
- Skill final `skills/unicorn/SKILL.md` (≤ 25 líneas) y `README.md`: sinónimos por defecto, motores semánticos, `status` con `SEMANTIC`, repetir la misma búsqueda para "ver más", `--offset`, `--fresh`; quitar toda mención de `index --embed`.
- Verificación global de la aceptación de `spec.md`, con conclusión breve y honesta. Linux/macOS quedan sin verificar (aceptado).

## Reglas de trabajo

- Después de cada paso: `cargo fmt --all`, `cargo clippy --workspace --all-targets` (y con `--features embeddings`), `cargo test --workspace`. Actualizar en el paso los checkboxes, la evidencia (comandos y resultados), la línea `Executed:` y `Docs:` al cerrarlo, y el estado en la tabla de `spec.md`.
- Antes de cualquier operación que pueda tardar más de ~1 minuto, estimar la duración y avisar; nunca vectorizar el repo entero.
- No archivar el cambio; al terminar, informar que está listo para `litespec-archive`.
