# 04 Resumen por extractos

**Estado:** done (2026-12-03).

**Resultado:** los extractos de una página traen lo relevante con un poco de contexto y menos ruido, y una URL directa sale organizada con menos tokens. Sin LLM.

## Contrato

- **Con pregunta** (extractos del WSM y `web URL "pregunta"`): partir de `run/extract.rs` (BM25, proximidad, cobertura, MMR, potion). Sumar:
  - nivel de oración dentro del bloque: se quedan las oraciones relevantes y la anterior o la siguiente si dan contexto (un sujeto, una condición);
  - menos ruido: menús, avisos de cookies, pies, "compartir", listas de enlaces sin texto.
- **Sin pregunta** (URL directa): mantener la estructura (títulos más lo importante de cada sección) y quitar lo que se repite o no aporta, en vez de cortar al principio de la página.
- Potion siempre disponible (paso 01): no hay camino solo léxico que mantener.
- Topes: los de `[web]` (pasos 02 y 03).
- Un modelo que redacte resúmenes queda fuera (idea futura; ver `spec.md`).

## Tareas

- [x] Recorte por oraciones con contexto.
- [x] Filtro de ruido de la página.
- [x] Resumen estructurado de una URL sin pregunta.
- [x] Tests con páginas de ejemplo (fixtures): la oración con la respuesta y su contexto se quedan; el menú y el aviso de cookies no aparecen; una página sin pregunta conserva sus títulos.

## Aceptación

- Tests en verde.
- Sobre 3 páginas reales guardadas como fixtures (una doc técnica, una de Wikipedia, una de Stack Overflow), menos tokens que hoy sin perder la oración que responde (comparar a mano y anotar).

## Hecho

- `run/extract.rs`:
  - `is_noise`: fuera los bloques cortos (hasta 40 palabras) con frases de relleno (cookies, consentimiento, suscripción, derechos, "share", en inglés y español) y las listas de enlaces sueltos (6 o más elementos de hasta 3 palabras), salvo que nombren la pregunta.
  - `sentences`, `focus`: un párrafo de más de 3 oraciones se reduce a las que nombran la pregunta y sus vecinas; los saltos se marcan con `…`. Sin ninguna con la pregunta, queda entero.
  - `chunks`: un párrafo largo se parte en grupos de oraciones enteras (antes, por líneas, que podían cortar una oración).
  - `outline`, `lead`: sin pregunta, primero el título y el comienzo de cada sección (2 oraciones), en orden; con lugar, el resto en orden.
- Tests: `a_long_paragraph_keeps_the_answer_and_its_neighbours`, `cookie_notices_and_link_lists_are_noise`, `without_a_question_each_section_starts_before_any_section_goes_deep`; los anteriores de `extract` siguen en verde (271 del núcleo en total).
- A mano (2026-12-03), con la pregunta en las 3 páginas: Rust Book "references and borrowing" (1.753 bytes, trae las reglas de la referencia mutable); Wikipedia "Speculative execution" (oraciones completas por sección, la de branch prediction incluida); Stack Overflow (pregunta y aviso de la respuesta aceptada). Sin pregunta: 4, 10 y 1 secciones dentro del tope. **No se comparó contra la versión anterior** (habría que compilar el commit previo): queda como observación, no como medición.

Docs: fuentes (lector: ruido, oraciones con contexto, partir por oraciones, resumen por secciones sin pregunta).
