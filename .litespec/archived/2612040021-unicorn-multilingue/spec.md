# unicorn-multilingue

**Estado:** done (2026-12-04). Archivado el 2026-12-04.

- **Explore:** confirmado por el usuario el 2026-12-04. Pidió: "hacemos ya un spec para adaptarlo y sea más dinámico", después de acordar que el flujo sea **uno solo y se adapte al texto** (por escritura y por idioma del documento), no al idioma del usuario.
- **Revisión del enfoque** (usuario, 2026-12-04): ICU4X y la coincidencia parcial pueden ser complementarios. Se decide con una prueba comparativa por idioma, separando palabras clave de preguntas naturales, y sin retroceso en lo que hoy anda bien.
- **Implementación:** autorizada, todos los pasos, en forma experimental e incremental (usuario, 2026-12-04: "actualizá el SPEC con este enfoque y avancemos con la implementación").
  - Se descarta lo que no aporte lo suficiente.
  - Los umbrales son referencia, no límite: una mejora moderada pero consistente en varias escrituras también justifica una decisión.
  - Hay libertad para cambiar decisiones técnicas con evidencia. Se consulta antes un cambio de arquitectura importante o de alcance.
  - No queda código experimental, ni dependencias o configuración sin valor demostrado.
  - Los resultados y las razones de las decisiones finales quedan documentados.
- **Corpus:** autorizado obtener corpus chicos y reales de fuentes abiertas, documentando procedencia y licencia (usuario, 2026-12-04).
- **Dependencias:** quedó solo `icu_segmenter` (paso 03). `whatlang` no hizo falta (paso 04). La normalización usa crates que ya venían con `tokenizers`. Las que pierden se sacan. Cualquier otra se consulta.
- **Archivo:** autorizado por el usuario el 2026-12-04 ("Sí, archivalo"). **Commit:** no (lo hace el usuario).
- **Relación:** se apoya en `distill/` de [unicorn-blink](../../archived/2612031917-unicorn-blink/spec.md) (pasos 03 y 04, hechos). No toca lo que falta de Blink (05 relaciones de código, 06 verificación).

## Objetivo

Que Unicorn funcione razonablemente bien en la mayor cantidad posible de idiomas: buen ranking y buen contexto entregado, no solo que haya coincidencias. Con el mejor equilibrio entre calidad, cobertura, rendimiento y mantenimiento, sin LLM ni analizadores morfológicos por idioma.

## Diagnóstico (verificado en el código, 2026-12-04)

- **Los candidatos se encuentran por subcadena:** `unicorn rg` corre el `rg` real y el motor interno usa un regex sobre el contenido (`prefilter.rs`, `retrieve.rs::literal_matcher`). La tokenización decide el **ranking** (`retrieve.rs::mentions`, cobertura, BM25 y `run/analyze.rs::WordForms::found`, que comparan token contra token) y las **palabras clave de una pregunta** (`distill/mod.rs:191`).
- `tokenize.rs::tokenize` corta en lo que no es `is_alphanumeric`. Los kanji, kana, hangul y el tailandés son alfanuméricos, así que una frase entera sin espacios queda como **un solo token**. Una pregunta natural en japonés da un único término y `literal_matcher` exige la frase entera. El virama del devanagari (`्`) no es alfanumérico y parte las palabras en hindi.
- `STOPWORDS` y `expand.rs::STEMMERS` cubren solo inglés y español. `query.rs:28` usa las stopwords para decidir si la consulta es prosa.
- `distill/text.rs::sentences` exige `. ? !`, espacio y mayúscula. Falla con `。！？`, `؟`, `।` y con las escrituras sin mayúsculas.
- `run/words.rs::fold` quita acentos con una tabla a mano. No normaliza ancho completo ni otras marcas.
- `prefilter.rs::any_group` descarta los literales no ASCII o de menos de 3 caracteres. No se pierden resultados: el índice no preselecciona y se recorre todo.
- `files.line_tokens` guarda los tokens de cada línea como texto: lo que se tokeniza afecta el tamaño del índice.
- La semántica para prosa ya es multilingüe (`blink-multilingual-64M`). La parte léxica tiene que andar **sin** modelo: no depende de los embeddings.

## Enfoque: tres capas y un ranking

1. **Segmentar sobre el texto original**, para conservar posiciones y fragmentos.
   - Tramos latinos y de código: el splitter actual con `split_identifier`, sin cambios. UAX #29 uniría `foo.bar` y `e.g`, así que no se aplica al código.
   - Los demás tramos: se elige con la prueba del paso 03. Las variantes son: segmentación propia, `icu_segmenter` (UAX #29 más diccionario para chino y japonés, LSTM o diccionario para tailandés y vecinos), o ambas.
2. **Normalizar cada token después de segmentar** (`fold`): NFKC, minúsculas, marcas solo donde no cambian la letra, más la normalización árabe.
3. **Coincidencia graduada al puntuar.** Por cada término de la consulta vale el mejor de: exacto (1,0), sinónimo o raíz (`SYNONYM_WEIGHT`, como hoy en `expand.rs::coverage`) o parcial (peso nuevo, menor). Parcial es subcadena en las escrituras sin espacios y prefijo de palabra en coreano. **Un término de la consulta cuenta una vez**, así lo parcial no infla el puntaje.

Las raíces y las stopwords salen del idioma detectado del documento (paso 04), con inglés como base. Si la confianza es baja, se usa solo inglés y nunca se rompe nada.

## Continuidad

- `replace`: `run/words.rs::fold`; la tokenización de los tramos no latinos; `sentences()`; stemming fijo en inglés y español → inglés más el idioma detectado; stopwords fijas → por idioma.
- `extend`: la cobertura y `WordForms::found` (coincidencia parcial con peso), `prefilter.rs` (solo si la medición lo justifica), `query.rs` (prosa en cualquier idioma), `busqueda.md`.
- `preserve`: superficie de la CLI y del hook, formato de salida, tokenización de identificadores de código, sinónimos, Blink y el daemon, y los resultados en español, inglés y código.
- **Compatibilidad:** `breaking-approved` por la regla del proyecto (AGENTS.md, "Sin retrocompatibilidad"). Si cambian los tokens o las raíces guardadas, `SCHEMA_VERSION` (`index/schema.rs`, hoy 5) sube y el índice se regenera. Sin migración.

## Aceptación general

- Mejora medible respecto de la base (variante A) en japonés, chino, coreano, tailandés, árabe e hindi, tanto en palabras clave como en preguntas naturales. Se mide con la evidencia en el top 1 y top 3, y en `distill` con los hechos cubiertos y los tokens entregados.
- Sin retroceso significativo en español, inglés y código (`bench/blink`) ni en italiano, alemán y ruso.
- Costo anotado y razonable: tamaño del binario, tamaño de `line_tokens`, tiempo de indexado y latencia típica.
- Cada técnica que queda tiene un resultado que la justifica en `bench-dev/multilingue.md`. Las que no, se fueron sin dejar rastro en el código ni en `Cargo.toml`.
- `busqueda.md` al día. La skill no cambia, salvo que algo la afecte.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Corpus, arnés y línea de base](00-corpus-y-base.md) | none | done |
| [01 Normalización Unicode](01-normalizacion.md) | 00 | done |
| [02 Oraciones en cualquier escritura](02-oraciones.md) | 00 | done (descartado) |
| [03 Segmentación y coincidencia graduada (experimento A/B/C/D)](03-segmentacion.md) | 01 | done (C) |
| [04 Idioma del documento: raíces y stopwords](04-idioma-documento.md) | 03 | done (stopwords) |
| [05 Verificación y docs](05-verificacion-docs.md) | 00–04 | done |

## Resultado (2026-12-04)

- **Quedó:**
  - segmentación de escrituras sin espacios con ICU4X (`tokenize.rs`) y `--words` segmentado (`run/mod.rs::words_search`);
  - marcas combinantes dentro del token y `fold` en cualquier escritura (`run/words.rs`);
  - stopwords de 11 idiomas en una sola lista;
  - `SCHEMA_VERSION` 6.
- **Se descartó con medición:** bigramas propios, coincidencia parcial y prefijo coreano, reglas de oraciones (paso 02), los 18 stemmers y la detección de idioma (paso 04).
- **`bench/multilingue`** (51 consultas, 11 idiomas), archivo primero / evidencia en los primeros 1.000 caracteres / evidencia en la salida: **39/27/35 → 51/37/46**. Japonés, chino y tailandés con pregunta natural pasan de salida vacía a funcionar; los casos difíciles, de 3/7 a 7/7. Árabe mejora con stopwords (`ar-nl2`). **Coreano e hindi no mejoran:** ya andaban en A porque usan espacios, y ni el prefijo coreano ni el virama dentro del token cambiaron sus resultados. Español, inglés, italiano, alemán y ruso sin retroceso. `bench/blink` igual que la base. La aceptación hablaba de top 1 y top 3; se midió con archivo primero y posición en caracteres, porque con un solo archivo las líneas salen en el orden del documento (paso 00).
- **Costo:** +2,4 MB de binario (ICU4X); indexado y consultas en idiomas con espacios sin cambio medible; consultas CJK 95–140 ms; tailandés ~500 ms.
- **No verificado:** prueba a mano con un agente real en otro idioma. La medición es sin agentes, como pide el proyecto.

## Verificación global

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. El instalador no cambia.
- Los tests no tocan el estado real (`UNICORN_HOME`) ni la red.
- Medición: `python bench/multilingue/run.py --label <x>` y `python bench/blink/run.py --label <x>` con el binario del paso. Resultados en `.litespec/docs/bench-dev/multilingue.md`.
- **Antes de actuar:** preguntar antes de correr algo que tarde más de ~1 minuto.

## Cierre

- Verificación completa en el paso 05: fmt, clippy y tests del workspace en verde; `bench/multilingue --label final` 51/37/46 y `bench/blink` igual que la base.
- Docs vivas: [busqueda.md](../../docs/busqueda.md) (escrituras sin espacios, stopwords, `fold`, lo descartado, esquema 6), [cli.md](../../docs/cli.md) (`--words` sin patrón), [bench-dev/multilingue.md](../../docs/bench-dev/multilingue.md) y [index.md](../../docs/index.md) (punto 24). La skill y el instalador no cambian.
- Limitaciones: sin prueba a mano con un agente real en otro idioma; coreano e hindi no mejoraron; `ja-nl2` sigue sin la evidencia.
