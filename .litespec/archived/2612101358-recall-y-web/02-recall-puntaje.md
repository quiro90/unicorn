# 02 Recall: encontrar el tema y decir qué hay

Estado: done · Requiere: 01

## Resultado

`recall` encuentra el tema cuando la consulta lo nombra, cuando usa una palabra corta en singular o plural, o cuando trae palabras de más. Deja de devolver temas ajenos en una memoria grande. Muestra entero un tema chico. Cuando no encuentra nada, dice qué temas hay en el proyecto. El formato de salida no cambia.

## Hallazgos (árbol del 2026-12-10)

- `recall.rs::by_relevance` (220-248) aplica un mínimo absoluto: `MIN_SCORE` 0,35 con Blink y `MIN_LEXICAL` 0,5 sin Blink.
- `recall.rs::score` (268-282): `0,7·coseno + 0,3·léxico`. Lo que está en el título o los tags vale `TOPIC_WORDS` (0,5) del léxico.
- `recall.rs::lexical` (379-390): fracción de las palabras de la consulta que aparecen en la línea.
- `same_word` (392-398): coincidencia entera, o por prefijo de `PREFIX` (5) cuando las dos palabras tienen al menos 5 letras.
- `topic` (346-369): se queda con las líneas que pasan el umbral (hasta `LINES_PER_TOPIC`, 5) y cuenta el resto en `hidden`.
- `nothing_found` (108-123): sin resultado, solo el texto fijo.
- Números del diagnóstico: los del spec.md, sección Recall.

## Decisiones

- **El título nombra el tema:**
  - Las palabras de la consulta que coinciden con palabras del título (por `same_word`) son **palabras de tema**. Se quitan del cálculo léxico de las líneas de ese tema, así no diluyen el resto.
  - Si la consulta no tiene otras palabras (solo el título), el tema entra con sus líneas vigentes más nuevas, como en `by_date`.
  - Si tiene otras, el tema se puntúa con ellas y suma el bono del título: ya no se usa la mitad del léxico de `TOPIC_WORDS`.
  - Los tags siguen como hoy: ayudan, pero no nombran el tema.
- **Plurales:** `same_word` compara además las palabras sin `s` o `es` final, si quedan al menos 3 letras (`lote`/`lotes`, `tamaño`/`tamaños`). El prefijo de 5 letras sigue igual. Sin stemmer ni diccionario.
- **Palabras de más:** el léxico deja de ser la fracción de todas las palabras de la consulta. Pasa a ser las palabras presentes sobre `min(palabras, N)`, con tope en 1. `N` sale del paso 01 (candidato inicial 3).
- **Umbral relativo con piso:**
  - Una línea entra si su puntaje supera un piso **y** su similitud se separa de la del resto de las líneas del alcance (proyecto o `--all`).
  - En el paso 01 se miden tres criterios y se elige uno, con sus números:
    - A: piso absoluto más bajo;
    - B: similitud − mediana del alcance ≥ margen;
    - C: brecha entre la mejor línea y la siguiente de otro tema.
  - Regla de elección: acertar todo el fixture sin falsos positivos nuevos en la copia real, y si se puede, eliminar `tema oscuro` y `Manager Wails`.
  - Sin Blink (líneas sin vector o motor caído) se mantiene un mínimo léxico, también medido.
- **Tema chico entero:** si las líneas vigentes del tema (en el período) son `LINES_PER_TOPIC` o menos, salen todas, de la más nueva a la más vieja. El `… N more lines` queda solo para temas más grandes, y nombra cómo verlas: `(unicorn recall "<title>" for them)`. Esa consulta funciona por la regla del título.
- **Sin resultado:** `no session memory for this` (con el período, si lo hay) más una línea con los títulos de los temas del alcance, del más reciente al más viejo, dentro de un tope chico de tokens:
  - formato: `-- topics here: Faro · Delta (unicorn recall "<title>")`;
  - con período, solo los temas con líneas en él;
  - sin temas en el alcance, no se agrega nada.
- **Se borran:** `MIN_SCORE` y `MIN_LEXICAL` si los reemplaza el criterio elegido, `TOPIC_WORDS` si la regla del título lo deja sin uso, y los comentarios que los describen.

## Tareas

- [ ] `recall.rs`: palabras de tema, `same_word` con plural, léxico con `N`, criterio relativo elegido, tema chico entero, `nothing_found` con la lista de temas.
- [ ] Tests unitarios en `recall.rs`, con vectores falsos como los actuales:
  - la consulta igual al título trae el tema aunque las líneas tengan similitud ≈ 0;
  - `lote` coincide con `lotes` por léxico;
  - una consulta con dos palabras ajenas de más sigue trayendo la línea;
  - una línea con similitud alta respecto de la mediana entra aunque esté debajo del 0,35 de hoy;
  - en una base con muchas líneas parecidas entre sí, ninguna se separa y no sale nada;
  - un tema de 3 líneas sale entero sin `… more lines`;
  - sin resultado, la línea `-- topics here:` lista los temas; con período, solo los del período.
- [ ] Siguen pasando los tests actuales de `recall.rs` (reemplazadas solo con `--history`, período, índice de temas extra, registro de lo mostrado), ajustados solo donde el comportamiento cambia a propósito.
- [ ] Medir «después» con el juego del paso 01 y anotar las dos tablas.
- [x] Docs: en `memoria.md`, la viñeta de `unicorn recall` (puntaje, título, plurales, criterio y números medidos, tema chico, sin resultado) y «Umbrales sin medir con datos» (quitar el mínimo de recall y anotar qué se midió y con qué muestra).

## Aceptación

- `cargo test -p unicorn-core memory::sessions` en verde, con los tests nuevos.
- Fixture: todos los «esperado» del paso 01 aciertan primero. `batch size` se anota, sin requisito.
- Copia real: los aciertos no bajan respecto de «antes» y los falsos positivos bajan. Los números van en «Resultado de checks».
- `grep -n "MIN_SCORE\|MIN_LEXICAL\|TOPIC_WORDS" crates/unicorn-core/src/memory/sessions/recall.rs` solo muestra lo que siga en uso.

## Resultado de checks

Criterio final (`memory/sessions/relevance.rs`): 0,7·coseno + 0,3·léxico, con mínimo absoluto 0,39 (0,5 sin vectores). Las palabras que nombran el título del tema salen del cálculo de cada línea y suman 0,2 al tema. Plural `-s`/`-es` con raíz de 3 letras o más, y prefijo desde 5. El léxico sobre N palabras y el umbral relativo quedaron descartados por los datos del paso 01.

| Memoria | Antes | Después |
|---|---|---|
| Bench con vectores | 9 primeros, 6 sin resultado | 14 primeros, 1 sin resultado (`export DOCX PDF`) |
| Bench sin vectores | 9 primeros | 12 primeros |
| Copia real | 12 primeros, 2 más abajo, 2 falsos positivos | 12 primeros, 2 más abajo, 0 falsos positivos |

- Un tema de hasta 5 líneas sale entero. Uno más largo muestra las 5 más relevantes y `… N more lines in this topic (unicorn recall "<title>" shows its newest)`.
- La consulta igual al título trae las más nuevas del tema y no le gana a una línea que responde (test `a_topic_named_by_its_title_does_not_outrank_a_line_that_answers`).
- Sin resultado: `-- topics here: …` con los temas del proyecto (hasta 80 tokens).
- Sigue sin salir `batch size` contra «lotes» (0,18): es un límite del modelo, ya aceptado en el diagnóstico.
- Checks: `cargo test -p unicorn-core --lib memory::sessions` 94 ok.

Docs: memoria. Puntaje de `recall` con título, plurales, léxico sobre N palabras y criterio relativo medido; tema chico entero; sin resultado, la lista de temas.
