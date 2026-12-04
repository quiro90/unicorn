# 04 Idioma del documento: raíces y stopwords

**Estado:** done (2026-12-04): stopwords sí; detección de idioma y stemmers extra descartados.

**Resultado:** en italiano, alemán, ruso, árabe o portugués, las formas flexionadas se unen (`configurazione` ≈ `configurazioni`) y las palabras vacías del idioma no suman puntaje, igual que hoy en español e inglés.

## Contrato

- **Hoy:** `expand.rs::STEMMERS` usa inglés y español. `stem_keys` genera una clave por idioma (`stem_key(language, root)`) y el índice guarda todas las raíces del vocabulario en `fts_stems` (`index/write.rs:246`). `tokenize.rs::STOPWORDS` tiene inglés y español.
- **Código:** los archivos de código (`run/analyze.rs::is_code`) no se detectan: raíces en inglés.
- **Detección (nuevo):** `whatlang` sobre los primeros ~2 KB de texto de cada documento (archivo indexado, página web, candidato de `distill`), solo si es prosa y la confianza es alta (`is_reliable`). Crate nueva, bajo la autorización experimental.
- **Raíces del documento:** inglés siempre (identificadores y comentarios en código suelen estar en inglés) más el idioma detectado si `rust-stemmers` lo tiene. Así se reemplaza el "inglés y español siempre": un documento en español sigue con español porque se detecta.
- **Raíces de la consulta:** la consulta es corta y la detección no es confiable, por eso genera claves en **todos** los idiomas de `rust-stemmers` (unos 18 por palabra, barato). La clave lleva el idioma, así que solo coincide con documentos que guardaron raíces de ese idioma. Eso evita falsos parientes entre idiomas.
- **Stopwords:** por idioma, para los mismos idiomas de `rust-stemmers` más japonés, chino y coreano (partículas como `の`, `が`, `은`). La lista sale de `stop-words` o de una tabla propia generada una vez (decidir por tamaño). `is_stopword` mira la lista del idioma del documento y, en la consulta, la unión de todas.
- **Supuesto a verificar:** que `rust-stemmers` compila todos sus algoritmos aunque se usen 2, es decir que sumar idiomas no agranda el binario. Se mide en este paso.

## Tareas

- [x] ~~Detección con `whatlang`~~: no se agregó. El experimento E1 (abajo) es la cota superior de lo que podía dar en raíces, y no mejoró nada.
- [x] Raíces: E1 activó los 18 algoritmos de `rust-stemmers` en documento y consulta. **Descartado** y revertido.
- [x] Stopwords de italiano, alemán, ruso, árabe e hindi, en una sola lista sin detectar el idioma (`tokenize.rs::STOPWORDS`), con el test `stopwords_of_other_languages`.
- [x] Tamaño del binario y tiempos anotados.
- [x] Medido con `bench/multilingue` y `bench/blink`.

## Aceptación

- Mejora en italiano, alemán, ruso o árabe en `bench/multilingue`, o la técnica se descarta y queda anotado por qué.
- Tests actuales en verde. `bench/blink` sin retroceso.

## Resultado

- **E1, 18 stemmers** (`UNICORN_STEM=all`, temporal): mismos resultados en las 51 consultas y las 11 páginas, consultas unas 8 veces más lentas (126 s contra 15 s el juego entero). El supuesto de que `rust-stemmers` ya compilaba todos los algoritmos era falso: sumar los 16 restantes agregó 0,2 MB. Como ni con todos los algoritmos cambia nada, detectar el idioma para elegir uno no puede mejorar las raíces en este juego. Se revirtió `expand.rs`.
- **E2, stopwords** (`UNICORN_STOPX`, temporal), contra la misma build sin ellas:
  - `ar-nl2`: la evidencia pasa del carácter 1737 al 48; `ru-nl1`: 207 → 48; `it-nl1`: misma evidencia con salida 29 % más corta.
  - Páginas: ar 1779 → 1748, de 2016 → 1962, ru 1742 → 1638 caracteres con los mismos hechos.
  - En contra: `ar-nl1`, `de-nl2` y `ru-nl2` un poco más largas (+100–230 caracteres) y hi +58 en su página.
  - Tiempo igual; `line_tokens` −1,5 %.

  Mejora moderada y consistente en tres idiomas: **se quedan**. Antes de hacerlas permanentes se sacaron 6 palabras que chocan con código o con siglas: `non`, `im`, `die`, `des` (cifrado), `per` y `su` (comando).

Docs: busqueda.md: stopwords de 11 idiomas en una lista unida, sin detectar el idioma. Raíces solo en inglés y español, porque los 18 stemmers no mejoraron nada y hacían las consultas 8 veces más lentas.
