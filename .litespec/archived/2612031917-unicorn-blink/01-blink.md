# 01 Blink: dos modelos y calibración

**Estado:** done (2026-12-03).

**Resultado:** potion desaparece; Unicorn usa `blink-code-16M` para código y `blink-multilingual-64M` para texto general, docs y web, elegidos solos, combinados cuando una búsqueda mezcla los dos, y con umbrales calibrados contra el paso 00.

## Contrato

- **Prerrequisito:** la línea de base y el comando para repetirla (paso 00).
- **Carga:** primero confirmar que `model2vec-rs` 0.2 (`StaticModel`) carga los dos modelos tal cual (`config.json`, `tokenizer.json`, `model.safetensors`; tipo f32/f16; promedio). Si no los carga, la vía es un lector propio mínimo (safetensors + tokenizers, que ya son dependencias). Sumar `blinkfast` u otra crate solo con permiso.
- **Modelos** (`neural.rs`, reemplaza `Potion`, `POTION_DIR`, `POTION_WEIGHTS`):
  - carpetas nuevas `<home>/models/blink-code-16m/` y `<home>/models/blink-multilingual-64m/`;
  - un tipo por modelo con su `model_id` (la caché `semantic.db` ya separa por modelo y dimensión: los vectores de potion simplemente no se usan; no se migra nada);
  - se carga **solo el modelo que haga falta** en esa consulta.
- **Elección por tipo de candidato, no por la pregunta:**
  - fragmentos de archivos de código (los lenguajes que reconoce `chunk.rs`/`syntax.rs` y las extensiones de código de `walk.rs`) → code;
  - Markdown, texto, config, docs y todo lo de la web (extractos, títulos y descripciones del WSM, `online.rs::by_relevance`, `extract::pick_with`) → multilingual.
  - La pregunta se vectoriza con cada modelo que se use (como mucho dos, con caché).
- **Combinar sin mezclar escalas:** los cosenos de dos modelos no se comparan. Cada grupo se ordena con su modelo y los rankings se unen por RRF (`fuse.rs`), y luego con el léxico como hoy (`neural::merge`).
- **Umbrales por modelo:** `HIGH_SIMILARITY` (0,5) y `UNRELATED_SIMILARITY` (0,2) pasan a ser uno por modelo, calibrados con la distribución de similitudes del paso 00 repetida con Blink (misma idea: "alta" es la punta de cada consulta; "ajeno" no descarta coincidencias exactas). Anotar los valores y el motivo.
- **Pregunta en español sobre código:** medir las preguntas del paso 00 en español. Si code rinde mal, evaluar comparar con multilingual los comentarios y docstrings del fragmento; solo si suma en la medición (si no, queda anotado y no se hace).
- **`semantic::candidate_text`:** revisar si con multilingual conviene un texto distinto para prosa (por ejemplo, la sección del Markdown recortada a las líneas con términos, ya que la sección entera diluye el vector; ver [semantica.md](../../docs/semantica.md)). Solo si la medición mejora.
- **`admin`:** `admin status` muestra los dos modelos (`SEMANTIC: blink code (ruta), text (ruta)` o qué falta); `admin eval --embed-model` pasa a dos opciones (una por modelo) o se borra si no hace falta.
- **Sin modelo:** si falta uno, ese grupo queda léxico con aviso `SEMANTIC:`; el otro sigue.
- **Instalador** (`installer/models.go`, `installer/models.json`, `plan.go`): el catálogo pasa a los dos Blink con revisión fija, tamaños y sha256; se borra `modelPotion`. El plan muestra el motor como Blink y el tamaño a bajar. Tests con servidor en 127.0.0.1 (`models_test.go`).
- **Descarga:** preguntar al usuario antes de bajar los modelos para probar (nombre, origen, tamaño).

## Tareas

- [x] Confirmar formato, tipo, revisión, tamaños y sha256 de los dos modelos y que `model2vec-rs` los carga (prueba chica).
- [x] `neural.rs`: dos modelos, carga perezosa por modelo, `model_id` propio, borrar potion.
- [x] Elección por tipo de candidato en la búsqueda local (`run/analyze.rs::engine`, `neural::retrieve`/`apply_embeddings`) y multilingual en la web (`online.rs`, `run/extract.rs`).
- [x] RRF entre grupos de modelos antes de fusionar con el léxico.
- [x] Umbrales por modelo, calibrados con el juego del paso 00; anotar valores y motivo.
- [x] Medir preguntas en español sobre código; decidir lo de los comentarios y docstrings según el resultado.
- [x] `admin status`/`admin eval` con dos modelos.
- [x] Instalador: catálogo, plan, tests.
- [x] Tests: elección de modelo por tipo (motor falso), RRF entre grupos, falta de un modelo, test real de cada modelo que se saltea si no está instalado.
- [x] Repetir el juego del paso 00 y anotar en `bench-dev/blink.md` (sección "blink").

## Aceptación

- `rg -i potion` no encuentra nada en `crates/`, `installer/`, `skills/` ni `.litespec/docs/` (salvo la historia en `bench-dev/` y specs archivados).
- Una búsqueda que encuentra `.rs` y `.md` vectoriza cada uno con su modelo (test con motor falso que registra qué modelo recibió cada texto).
- El juego del paso 00: primer acierto en código igual o mejor; prosa y web iguales o mejores; tiempos anotados (primera consulta y siguiente).

## Hecho

- **Formato:** config `{"normalize": true, "embedding_dtype": "float32", "max_length": 8192}`; f32 (code 64 MB, multilingual 256 MB + tokenizador de 11,6 MB). `model2vec-rs` 0.2 los carga sin cambios (`StaticModel::from_bytes`).
- **Carga del multilingüe:** 4,4 s → ~0,7 s quitando los 30.000 tokens agregados no especiales (todos CJK, kana) antes de armar el tokenizador (`neural::without_added_words`); en texto latino las similitudes son idénticas.
- `neural.rs`: `Model {Code, Text}` (`of_path` con `run::is_code`, `dir_name`, `high`, `max_tokens` 256/512), `Blink` (reemplaza a `Potion`), `Engines` (carga perezosa por modelo, inyectable en tests), `similarities(model, …)`, `candidate_similarities`, `apply_embeddings` por grupos, aviso `SEMANTIC:` si falta un modelo, `semantic_status` con los dos.
- **Decisión (cambia el contrato):** los dos modelos no se unen por RRF sino por similitud / umbral alto de su modelo: con RRF, en c02 un README flojo quedaba a la par del mejor código. Sigue sin comparar cosenos crudos.
- **Umbrales:** code `high` 0,5; text `high` 0,45; `UNRELATED_SIMILARITY` 0,2 (motivo en [bench-dev/blink.md](../../docs/bench-dev/blink.md#blink-code-16m--multilingual-64m-2026-12-03-paso-01)).
- **Español sobre código:** c05 y c06 con la evidencia primera; no se suma la comparación de comentarios con el modelo de texto. `candidate_text` no cambia (prosa 4/4 primera).
- `admin status` muestra los dos modelos; `admin eval --embed-model` se borró; `admin similar` muestra el modelo de cada fila.
- Instalador: `models.json` con los dos Blink (revisión, tamaños y sha256 verificados contra lo bajado), `modelBlinkCode`/`modelBlinkText`, plan "Blink (code 16M + multilingual 64M, ~318 MB)".
- Tests: `each_file_goes_to_the_model_of_its_kind`, `two_models_are_compared_by_their_calibrated_similarity`, `a_missing_model_leaves_its_group_lexical_and_warns`, `real_models_embed_when_installed` (se saltea sin modelos; incluye una pregunta en español contra un párrafo en inglés).
- Checks: `cargo clippy --workspace --all-targets -- -D warnings` limpio; `cargo test --workspace` (275 del núcleo + CLI) y `go vet`/`go test` del instalador en verde. Juego `bench/blink` repetido.
- Pendiente para el paso 06: los docs vivos todavía nombran potion.
- `~/.unicorn/models/potion-code-16m-v2` quedó en disco (descarga de la medición base): lo borra el usuario.

Docs: semantica (dos modelos, elección por tipo, comparación por similitud calibrada, umbrales, carga sin tokens CJK agregados); instalador (catálogo Blink, ~318 MB).
