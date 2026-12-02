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

En la superficie de herramientas (`run/analyze.rs::engine`, `unicorn-salida-por-etapas` paso 03):

1. **Solo con palabras conceptuales:** corre si `--words` trae al menos 2 palabras que no son identificadores (sin `_`, sin CamelCase, solo letras, 3+ letras). Con nombres de código o regex el léxico ya acierta y el modelo solo sumaba espera (`NeuralOptions::lexical_only`).
2. **Consulta:** las palabras de `--words` en el orden en que las escribió la IA (`NeuralOptions::semantic_query`), no la bolsa de términos del léxico.
3. **Ventanas** (`apply_embeddings`): se vectorizan los 30 mejores candidatos léxicos; si no hay suficientes de similitud alta (`HIGH_SIMILARITY`) para llenar la etapa alta (`max_candidates`), los 30 siguientes, hasta 3 ventanas (`MAX_WINDOWS`, 90 candidatos). Corta antes si vence el plazo. `admin eval` sigue con una sola ventana (`fill: None`).
4. **Texto de cada candidato** (`semantic::candidate_text`): ruta, símbolo, firma y la primera línea más las líneas alrededor de los términos que coincidieron (±1, hasta 320 caracteres); sin coincidencias en el cuerpo, las 2 primeras líneas. En prosa o en una función larga lo que responde suele estar en el medio.
5. El resultado se combina con el léxico por RRF. Los fragmentos de similitud alta (`Retrieved::similar`) cuentan como relación: no se omiten aunque no compartan palabras.
6. **Web** (`neural::similarities`, `extract::pick_with`): con 2+ palabras en la pregunta, la similitud de los párrafos es una señal extra al elegir extractos (ver [fuentes.md](fuentes.md)).

Medido el 2026-12-02 ([bench-dev/v0.2.1.md](bench-dev/v0.2.1.md#salida-por-etapas-2026-12-02)): con potion, +1,3 s la primera consulta (carga y caché) y +0,1–0,2 s después; primer acierto igual o −1; en prosa no suma porque Markdown se fragmenta por secciones enteras. `HIGH_SIMILARITY = 0.5` deja como alta solo la punta de cada consulta (0,42–0,76 según la consulta).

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
- Lo escribe el instalador; la IA no elige el motor. La opción propuesta es potion: viene preseleccionada y es la que instala `--yes`. Se decidió así aunque en el bench no sumó, porque solo corre con palabras conceptuales y cuesta poco con la caché (`unicorn-salida-por-etapas` paso 06).
- Los flags de modelo tienen prioridad sobre el archivo.
- Sin config, solo se usa la vía léxica.
- Modelos de desarrollo: en `~/.unicorn/models/`, cada uno con un `manifest.json` (repo, revisión, tamaños y sha256).

Detalle: pasos [11](../archived/2611282000-unicorn-mvp/11-embeddings-reranker.md) y [12b](../archived/2611282000-unicorn-mvp/12b-potion.md).
