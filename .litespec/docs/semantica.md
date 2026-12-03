# Motor semántico: potion (obligatorio)

Desde v0.3.1 (`unicorn-web`) el motor es siempre **potion** (`potion-code-16M-v2`, dimensión 256, `model2vec-rs`, ~32 MB). Lo instala siempre el instalador en `~/.unicorn/models/potion-code-16m-v2/`; si falta, la búsqueda sigue léxica con un aviso `SEMANTIC:`. Qwen, el reranker y la opción sin motor se quitaron (con ellos, `llama-cpp-2` y los features `embeddings`/`web`).

## Compilación

`cargo build --release`. No hace falta compilador C/C++, CMake ni libclang.

## Cómo funciona

No hay indexación de vectores; la decisión fue que una búsqueda debe tardar segundos.

- **Por qué no hay índice de vectores:** se probó vectorizar todo un repo mediano (puchiapp) con Qwen: ~2.9 M tokens a ~1.35 s por fragmento en CPU, ~90 min estimados. Se canceló a los 19 min. Con potion no se midió (punto 8 de [index.md](index.md)).
- **Límite que esto deja:** la vía semántica solo reordena lo que el léxico ya encontró. En el cambio `unicorn-context-eval`, en 5 de 13 preguntas el archivo decisivo quedaba fuera de los 30 primeros candidatos léxicos con la consulta en lenguaje natural; el agente lo compensaba reformulando con palabras del código (más búsquedas).

En la superficie de herramientas (`run/analyze.rs::engine`, `unicorn-salida-por-etapas` paso 03):

1. **Solo con palabras conceptuales:** corre si `--words` trae al menos 2 palabras que no son identificadores (sin `_`, sin CamelCase, solo letras, 3+ letras). Con nombres de código o regex el léxico ya acierta y el modelo solo sumaba espera (`NeuralOptions::lexical_only`).
2. **Consulta:** las palabras de `--words` en el orden en que las escribió la IA (`NeuralOptions::semantic_query`), no la bolsa de términos del léxico.
3. **Ventanas** (`apply_embeddings`): se vectorizan los 30 mejores candidatos léxicos; si no hay suficientes de similitud alta (`HIGH_SIMILARITY`) para llenar la etapa alta (`max_candidates`), los 30 siguientes, hasta 3 ventanas (`MAX_WINDOWS`, 90 candidatos). Corta antes si vence el plazo. `admin eval` sigue con una sola ventana (`fill: None`).
4. **Texto de cada candidato** (`semantic::candidate_text`): ruta, símbolo, firma y la primera línea más las líneas alrededor de los términos que coincidieron (±1, hasta 320 caracteres); sin coincidencias en el cuerpo, las 2 primeras líneas.
5. El resultado se combina con el léxico por RRF. Los fragmentos de similitud alta (`Retrieved::similar`) cuentan como relación: no se omiten aunque no compartan palabras.
6. **Web:** con 2+ palabras en la pregunta, la similitud de los párrafos es una señal extra al elegir extractos (`extract::pick_with`), y el WSM ordena y descarta resultados ajenos con ella (`online.rs::by_relevance`; ver [fuentes.md](fuentes.md)).

Medido el 2026-12-02 ([bench-dev/v0.2.1.md](bench-dev/v0.2.1.md#salida-por-etapas-2026-12-02)): con potion, +1,3 s la primera consulta (carga y caché) y +0,1–0,2 s después; primer acierto igual o −1; en prosa no suma porque Markdown se fragmenta por secciones enteras. `HIGH_SIMILARITY = 0.5` deja como alta solo la punta de cada consulta (0,42–0,76 según la consulta).

- **Caché:** `semantic.db` junto al índice o, sin índice, en `~/.unicorn/tmp/` (`index::temp_state_dir`), con clave xxh3 del texto + modelo + dimensión.
- **Tope:** 15 s. Si se alcanza, la búsqueda cae a léxico y avisa `SEMANTIC: timeout`.

El código está en `neural.rs` (configuración, `Potion`, `similarities`, `retrieve`) y `semantic.rs`.

## Configuración

- `<home>/config.toml` (opcional; el instalador no lo escribe): `semantic_candidates` (30) y `semantic_timeout_s` (15). Una clave desconocida es un error.
- `unicorn admin status` muestra `SEMANTIC: potion (ruta)` o por qué falta.
- `admin eval --embed-model DIR` usa otra carpeta potion; `--mode text` es la línea de base sin motor.
- El modelo tiene un `manifest.json` (repo, revisión, tamaños y sha256).

Detalle histórico: pasos [11](../archived/2611282000-unicorn-mvp/11-embeddings-reranker.md) y [12b](../archived/2611282000-unicorn-mvp/12b-potion.md).
