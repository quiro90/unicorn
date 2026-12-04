# unicorn-multilingue: mediciones

Juego: `bench/multilingue/` (corpus de Wikipedia en revisión fija más casos difíciles escritos a mano; procedencia en `SOURCES.md`). 51 consultas locales (`unicorn rg --words`), 11 preguntas sobre páginas (`unicorn admin page`). `kw` = palabras clave como las escribe un agente; `nl` = pregunta natural. "Completo" = con Blink: el binario va en `<home>/bin/` con `<home>/models` (unicorn busca los modelos junto a su carpeta `bin`). Métricas locales: el archivo de la evidencia sale primero; la línea de la evidencia aparece en los primeros 1.000 caracteres (lo que el agente lee primero; con un solo archivo las líneas salen en el orden del documento, por eso no se usa el puesto de la línea); la evidencia aparece en la salida; un archivo que no debe salir primero salió primero.

```
python bench/multilingue/fetch.py          # una vez: baja el corpus
python bench/multilingue/run.py --label X --unicorn <home>/bin/unicorn.exe
```

## Base (variante A, v0.4.1, commit 737b6a6, 2026-12-04)

Costo: binario 23,4 MB; `line_tokens` 2,67 MB; `admin index` 1,3 s (50 archivos).

| idioma | kw: archivo / ≤1000 / en salida | nl: archivo / ≤1000 / en salida |
|---|---|---|
| ja | 2/2 · 2/2 · 2/2 | 0/2 · 0/2 · 0/2 (salida vacía) |
| zh | 1/2 · 1/2 · 1/2 | 0/2 · 0/2 · 0/2 (salida vacía) |
| ko | 2/2 · 2/2 · 2/2 | 2/2 · 2/2 · 2/2 |
| th | 1/2 · 0/2 · 1/2 | 0/2 · 0/2 · 0/2 (salida vacía) |
| ar | 2/2 · 2/2 · 2/2 | 2/2 · 1/2 · 2/2 |
| hi | 2/2 · 1/2 · 2/2 | 2/2 · 1/2 · 2/2 |
| it | 2/2 · 2/2 · 2/2 | 2/2 · 1/2 · 2/2 |
| de | 2/2 · 1/2 · 2/2 | 2/2 · 1/2 · 1/2 |
| ru | 2/2 · 2/2 · 2/2 | 2/2 · 1/2 · 1/2 |
| es | 2/2 · 1/2 · 2/2 | 2/2 · 1/2 · 1/2 |
| en | 2/2 · 1/2 · 2/2 | 2/2 · 1/2 · 1/2 |
| difíciles | 3/6 · 3/6 · 3/6 | 0/1 |

Páginas (hechos, `admin page`): ja 2/2, zh 2/2, ko 2/2, th 2/2, ar 1/1, hi 0/1, it 0/2, de 2/2, ru 2/2, es 1/2, en 2/2.

Lectura:

- **Japonés, chino y tailandés con pregunta natural: salida vacía.** La frase entera queda como un término y el regex de candidatos la exige completa. Blink no lo rescata: reordena candidatos, no los crea. Con palabras clave separadas por espacios andan bien, salvo el tailandés.
- **Coreano, árabe e hindi** andan aceptable, porque usan espacios.
- **Casos difíciles:** `京都`, `京都 寺院`, `認証 失敗` (código) y la pregunta en japonés dan **salida vacía**. La línea entera es un token, ninguna palabra de `--words` coincide con él y la búsqueda la omite. Las palabras clave en japonés de los artículos andan porque coinciden con títulos cortos (`連鎖法`). Coreano, hindi y el documento mixto andan.
- Sin modelos, lo local da casi lo mismo. Blink mejora las páginas (zh, de, ru), no la búsqueda local.
- `bench/blink --label multilingue-A`: c01–c06 y p01–p04 con el archivo y el bloque en 1.º salvo c04 (bloque 2); web w01 3/3, w02 1/2, w03 2/3, w04 1/1.

## Pasos 01 y 02 (normalización y oraciones)

- `--label s12`: mismos resultados que la base por consulta y por página; `bench/blink` igual.
- La primera versión de `fold` (NFKD y NFC sobre todo el texto) hacía las consultas entre 15 y 25 % más lentas. Con ASCII directo, NFKD por carácter y NFC solo si hace falta, quedó dentro del ruido.
- Las reglas de oraciones para `。！？؟।` no cambiaron nada porque los tokens CJK seguían siendo frases. Se volvieron a medir con la segmentación (abajo) y se descartaron.

## Paso 03: segmentación (experimento A/B/C/D, 2026-12-04)

Variantes, todas con `fold` nuevo, marcas combinantes dentro del token, hiragana suelto descartado, kanji suelto aceptado y stopwords de chino, tailandés y coreano:

- **B**: propia, sin dependencias. Corta donde cambia la escritura (kanji/hiragana/katakana); los tramos de kanji o tailandés de más de 2 letras van en bigramas.
- **C**: `icu_segmenter` (diccionario chino/japonés, LSTM tailandés).
- **D**: C más coincidencia parcial con peso 0,5 (subcadena en escrituras sin espacios, prefijo en coreano).

**Hallazgo previo:** con cualquier segmentación, al principio nada cambiaba. `run/mod.rs::words_search` arma el patrón de `rg` con las `--words` cortadas por espacios y descarta los términos de menos de 3 caracteres. Una pregunta en japonés era un solo término que nunca coincidía, y `京都` o `認証` se descartaban. Con las palabras de escrituras sin espacios segmentadas (desde 2 caracteres), las variantes empiezan a diferir.

Totales (archivo 1.º / evidencia ≤1000 car. / evidencia en la salida, 51 consultas):

| | A | B | C | D |
|---|---|---|---|---|
| total | 39/27/35 | 51/35/45 | 51/36/46 | 51/36/46 |
| ja nl | 0/0/0 | 2/1/1 | 2/1/1 | 2/1/1 |
| zh kw · nl | 1/1/1 · 0/0/0 | 2/1/2 · 2/2/2 | 2/1/2 · 2/2/2 | igual que C |
| th kw · nl | 1/0/1 · 0/0/0 | 2/0/1 · 2/1/2 | 2/1/2 · 2/1/2 | igual que C |
| difíciles kw · nl | 3/3/3 · 0/0/0 | 6/6/6 · 1/1/1 | 6/6/6 · 1/1/1 | igual que C |
| ko, ar, hi, it, de, ru, es, en | — | igual que A | igual que A | igual que A |

Consulta por consulta, C queda igual o mejor que B en todas. En chino y tailandés la evidencia aparece antes (`zh-nl1` 453 → 289 caracteres, `th-kw1` 2151 → 1583, `th-kw2` ausente → 48, `th-nl1` 1783 → 1088) y la salida es más corta. En japonés, coreano y los casos difíciles empatan. **D da exactamente lo mismo que C**: la coincidencia parcial y el prefijo coreano no aportan (el coreano ya andaba en A).

Controles finales sobre C:

- **Sin stopwords de chino, tailandés y coreano:** el tailandés pierde una evidencia en `kw` y su página sale 9 % más larga (1770 → 1931). Se quedan.
- **Sin las reglas nuevas de oraciones (regla anterior):** mismos hechos y páginas apenas más cortas (ja 1480 → 1471, ar 1817 → 1779, hi 1671 → 1627). No aportan: se descartan.

Costo de C:

- Binario 23,4 → 25,9 MB (+2,4 MB, ICU4X).
- `line_tokens` 2,67 → 2,64 MB.
- Indexado igual: código 444–492 ms contra 444–487 ms de A; multilingüe 468–509 contra 423–506.
- Consultas en idiomas con espacios dentro del ruido. Esto requirió un camino directo en `split_words` para lo que no tiene escrituras sin espacios: sin él, el inglés subía cerca de 25 %.
- Las consultas CJK ahora traen resultados (antes salían vacías al instante): japonés ~140 ms, chino ~95 ms, tailandés ~500 ms (el LSTM es lo más lento).
- `bench/blink --label multilingue-C` igual que la base.

**Decisión del paso 03:** queda C (`icu_segmenter`), sin coincidencia parcial. Se borraron B, D, la variable `UNICORN_SEG` y las reglas de oraciones. Motivo: mejora consistente sobre B en dos escrituras (chino y tailandés), empate en el resto, menor latencia en japonés que B y mantenimiento delegado en ICU4X (proyecto de Unicode). Además cubre laosiano, jemer y birmano sin código propio. B quedaba cerca con palabras clave, pero perdía en precisión con preguntas naturales.

## Paso 04: raíces y stopwords por idioma (2026-12-04)

- **E1, los 18 stemmers de `rust-stemmers`** en documento y consulta: mismos resultados en todo el juego y consultas unas 8 veces más lentas (126 s contra 15 s). Agregaba 0,2 MB: el crate solo enlaza los algoritmos que se usan. Si ni con todos cambia nada, elegir uno por idioma detectado (`whatlang`) tampoco puede mejorar las raíces. **Descartado** (raíces y detección).
- **E2, stopwords de italiano, alemán, ruso, árabe e hindi** en la lista común:
  - `ar-nl2` evidencia 1737 → 48 caracteres, `ru-nl1` 207 → 48, `it-nl1` −29 % de salida;
  - páginas ar, de y ru más cortas con los mismos hechos;
  - algunas salidas un poco más largas (`ar-nl1`, `de-nl2`, `ru-nl2`, página hi);
  - tiempo igual. **Se quedan**, sin 6 palabras que chocan con código (`non`, `im`, `die`, `des`, `per`, `su`).

## Final (2026-12-04)

`--label final` (C + stopwords de 11 idiomas): **39/27/35 → 51/37/46** sobre 51 consultas. Páginas con los mismos hechos que la base y más cortas en ja (1679 → 1471), th (1928 → 1770), ar, de y ru; hi +46 caracteres. Binario 25,9 MB, `line_tokens` 2,61 MB. `bench/blink --label multilingue-final` igual que la base.

Siguen flojos (sin una técnica que lo resuelva barato):

- **`ja-nl2`:** la evidencia no sale en la salida.
- **Preguntas naturales en español, inglés, alemán y ruso:** la evidencia queda pasados los 1.000 caracteres o no sale (1 de 2). La evidencia elegida compite con otras líneas igual de válidas.
- **Páginas:** hi 0/1 e it 0/2 desde la base.
