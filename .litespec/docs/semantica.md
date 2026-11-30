# Motores semánticos (opcionales)

## Compilación

- `cargo build --release --features embeddings`. Un solo binario trae los dos motores.
- Requiere compilador C/C++, CMake y libclang.
- En Windows: MSVC, el CMake de Visual Studio en el PATH y `LIBCLANG_PATH` apuntando a la carpeta de `libclang.dll`. En la máquina de desarrollo, el CMake está en `C:\Program Files\Microsoft Visual Studio\18\Enterprise\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin` y `libclang.dll` en `<repo>\target\native-tools\clang\native`; conviene usar `--target-dir target/emb`.
- `tokenizers` se compila solo con `fancy-regex`: con `esaxx` choca con el CRT de llama.cpp (error LNK2038).

## Cómo funciona

No hay indexación de vectores; la decisión fue que una búsqueda debe tardar segundos.

- **Por qué no hay índice de vectores:** se probó vectorizar todo un repo mediano (puchiapp) con Qwen: ~2.9 M tokens a ~1.35 s por fragmento en CPU, ~90 min estimados. Se canceló a los 19 min. Es inviable para un repo que cambia todo el tiempo. Con potion no se midió.
- **Límite que esto deja:** la vía semántica solo reordena lo que el léxico ya encontró. En el cambio `unicorn-context-eval`, en 5 de 13 preguntas el archivo decisivo quedaba fuera de los 30 primeros candidatos léxicos con la consulta en lenguaje natural; el agente lo compensaba reformulando con palabras del código (más búsquedas).

1. La vía léxica elige los 30 mejores candidatos.
2. De cada candidato se vectoriza un texto corto: la firma más 2 líneas, unos 64 tokens.
3. Todo se procesa en un solo lote.
4. El resultado se combina con el léxico por RRF.

- **Caché:** `semantic.db` junto al índice o, sin índice, en `~/.unicorn/tmp/` (`index::temp_state_dir`), con clave xxh3 del texto + modelo + dimensión.
- **Tope:** 15 s. Si se alcanza, la búsqueda cae a léxico y avisa `SEMANTIC: timeout`.

## Motores

El código está en `neural.rs`, `semantic.rs` e `inference.rs`.

| Motor | Modelo | Biblioteca | Tamaño | Tiempo | Reranker |
|---|---|---|---|---|---|
| potion | potion-code-16M-v2, dimensión 256 | `model2vec-rs` | ~32 MB | ~2 s por búsqueda `hybrid` en frío | no |
| qwen | Qwen3-Embedding-0.6B Q8_0 | `llama-cpp-2` | 639 MB | en CPU, ~12–17 s en frío y ~2.5 s con caché | Qwen3-Reranker, opt-in con `--rerank` |

## Configuración

- Archivo: `<home>/config.toml`, donde `<home>` es la carpeta padre de `bin/`.
- Claves:
  - `semantic = "qwen"|"potion"|"none"`;
  - `embed_model`, `rerank_model`, `rerank`;
  - `semantic_candidates` (30) y `semantic_timeout_s` (15).
- Lo escribe el instalador; la IA no elige el motor.
- Los flags de modelo tienen prioridad sobre el archivo.
- Sin config, solo se usa la vía léxica.
- Modelos de desarrollo: en `~/.unicorn/models/`, cada uno con un `manifest.json` (repo, revisión, tamaños y sha256).

Detalle: pasos [11](../archived/2611282000-unicorn-mvp/11-embeddings-reranker.md) y [12b](../archived/2611282000-unicorn-mvp/12b-potion.md).
