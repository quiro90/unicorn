# 03 Segmentación y coincidencia graduada (experimento A/B/C/D)

**Estado:** done (2026-12-04). Elegida: C (ICU4X, sin coincidencia parcial).

**Resultado:** queda elegida, con evidencia por idioma, la forma de segmentar las escrituras no latinas y de puntuar las coincidencias parciales. Lo que pierde se borra.

## Contrato

- **Puntos de enganche (hoy):**
  - `tokenize.rs::tokenize`, la única puerta de los tokens;
  - `retrieve.rs::mentions` y la cobertura (`expand.rs::Synonyms::coverage`, `Fields::has_content`);
  - `run/analyze.rs::WordForms::found`;
  - `retrieve.rs::literal_matcher` y `query_tokens`;
  - `distill/mod.rs` (palabras clave de la pregunta).
- **Común a B, C y D:**
  - los tramos latinos y de código no cambian;
  - las marcas combinantes (Mn y Mc) y el ZWJ y ZWNJ quedan dentro del token, lo que arregla el virama del hindi;
  - coreano: coincidencia parcial por prefijo de palabra (`사용자` contra `사용자가`);
  - árabe: normalización en `fold` (paso 01).
- **Variantes:**
  - **A:** hoy (base).
  - **B:** sin dependencias. Los tramos de escrituras sin espacios se parten en caracteres para la pregunta (`distill`, `query_tokens`) y la coincidencia es por **subcadena** con el peso parcial. Sin bigramas guardados.
  - **C:** `icu_segmenter::WordSegmenter` sobre los tramos no latinos. Coincidencia solo por palabra exacta.
  - **D:** C más subcadena con el peso parcial.
- **Ranking:** cada término de la consulta suma una sola vez el mejor de exacto (1,0), sinónimo o raíz, o parcial. El peso parcial arranca en 0,5 y se ajusta con los datos.
- **Prefiltro:** medir cuánto tarda la búsqueda local con términos no ASCII cortos (hoy recorre todo). Solo si cuesta, evaluar una tabla FTS5 de bigramas para las escrituras sin espacios.
- **Decisión (referencia, no límite):** ICU4X queda si C o D mejoran en forma clara o consistente sobre B en varias escrituras (por ejemplo, unos 10 puntos en el top 3 de preguntas naturales en chino y japonés, o arregla tailandés), con indexado razonable. Si no, queda B. El tamaño del binario pesa poco.
- **Al cerrar:**
  - borrar las variantes que pierden y sus dependencias;
  - subir `SCHEMA_VERSION` si cambian los tokens guardados;
  - anotar en `bench-dev/multilingue.md` la tabla por idioma y tipo, y la razón de la elección.

## Tareas

- [x] Común: marcas dentro del token, prefijo coreano, coincidencia graduada con un término que cuenta una vez. Tests: `getUserName` y `bm25_k1` igual que hoy; `सेटिंग्स` es un token; `사용자` coincide en parcial con `사용자가`.
- [x] Variante B y medición.
- [x] Variante C y D con `icu_segmenter` y medición (tamaño del binario y tiempo de indexado incluidos).
- [x] Medir el prefiltro con términos cortos.
- [x] Decidir, borrar lo que pierde y dejar tests de lo que queda (incluido `京都` sin salir primero en `東京都` si la variante elegida lo logra).

## Aceptación

- La variante elegida mejora sobre A en las escrituras no latinas, sin retroceso en `bench/blink`, y la decisión queda anotada con sus números.

## Resultado

- **Cambio de contrato encontrado en el camino:** `run/mod.rs::words_search` armaba el patrón con las `--words` cortadas por espacios y descartaba los términos de menos de 3 caracteres. Ahora las palabras con escrituras sin espacios se parten con `tokenize` y valen desde 2 caracteres. Sin eso ninguna variante cambiaba nada.
- **Quedó:**
  - `tokenize.rs`: `is_word_char` (marcas y ZWJ/ZWNJ dentro del token), `split_words` (camino directo si no hay escritura sin espacios), `pieces`, `segment` con `WORDS` (ICU4X `new_auto`), `is_searchable` (kanji suelto sí, hiragana solo no) y stopwords de chino, tailandés y coreano;
  - `run/words.rs::normalize` pasa por `split_words` e `is_searchable`;
  - `run/mod.rs::words_search` segmenta.
- **Se descartó con datos:**
  - B (bigramas propios): igual o peor que C en todas las consultas.
  - D y el prefijo coreano: idénticos a C.
  - La tabla FTS5 de bigramas para el prefiltro: no hizo falta. El indexado y las consultas latinas no cambiaron; las CJK tardan 95–140 ms y las tailandesas ~500 ms.
- **`京都`:** el tokenizador ya no lo saca de `東京都` (test). En la salida, `tokyo.md` sigue segundo por similitud semántica de Blink, no por tokens.
- **`SCHEMA_VERSION` 5 → 6** (`index/schema.rs`): cambian los `line_tokens` guardados (CJK segmentado, marcas dentro del token). El índice se actualiza por archivo, así que sin subir la versión los archivos que no cambiaron conservarían los tokens viejos. Con la versión nueva se reconstruye solo (`open_for_update`).

## Evidencia

- `cargo test -p unicorn-core --lib tokenize::` (7 ok, incluidos `unspaced_scripts_split_into_words` y `marks_stay_inside_the_word`).
- `bench/multilingue` `vB`, `vC`, `vD`, `C`, `C-nostop`, `C-nosent` y `C-final`; `bench/blink --label multilingue-C`. Indexado A contra C, 3 veces en cada corpus. Tablas en `bench-dev/multilingue.md`.

Docs: busqueda.md: las escrituras sin espacios se segmentan con ICU4X (`tokenize::segment`) y `--words` sin patrón usa esas palabras desde 2 caracteres. Kanji suelto sí, hiragana solo no. Se descartaron los bigramas y la coincidencia parcial porque no ganaron en `bench/multilingue`.
