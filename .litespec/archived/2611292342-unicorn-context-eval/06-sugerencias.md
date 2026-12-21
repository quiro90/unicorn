# 06 Sugerencia de nombres del código

**Resultado:** si la búsqueda es floja, Unicorn muestra identificadores reales del índice parecidos a lo pedido, para que el agente reformule una vez en vez de adivinar varias.

- Caso: en q02 la primera búsqueda dio `low_confidence` con refs; el agente tardó 2 vueltas más en llegar a `Autosaver`/`debounce`.
- Decisión (sin LLM, datos objetivos):
  - Cuándo: `low_confidence`, `empty`, o algún término de la consulta con ✗.
  - Qué: hasta 5 identificadores (símbolos y nombres de los candidatos) que contienen un término de la consulta, un sinónimo o su raíz (subpalabra de camelCase/snake_case), ordenados por frecuencia en los candidatos. Línea `TRY: Autosaver, debounce, maxDelay`.
  - JSON: `suggestions: []`.
- Costo: una línea, solo en búsquedas flojas.

## Tareas

- [x] Recolectar candidatos de nombres desde `Ranked`/símbolos; filtro por término/sinónimo/subpalabra; render y JSON.
- [x] Tests: consulta floja con sugerencias; consulta buena sin `TRY`.
- [x] Skill: una frase ("`TRY:` real names from the code: search with them").

## Aceptación

- A: en las consultas de estilo natural flojas, `TRY` contiene al menos un identificador que, buscado solo, trae una decisiva visible (registrar por pregunta).
- fmt, clippy (también `--no-default-features`), `cargo test --workspace`.

## Evidencia (2026-11-29)

- `suggest.rs` (nuevo): hasta 5 identificadores de código (`snake_case`/`camelCase` del contenido y nombres cortos de símbolos; sin títulos de secciones Markdown) de los 30 primeros candidatos, cuyas partes coinciden con un término o un sinónimo, o comparten prefijo de ≥4 letras. Ordenados por frecuencia y sin repetir un término. `Response.suggestions` (JSON `suggestions`) y línea `TRY:`. Solo en rutas de texto con `low_confidence` o algún término sin ✓.
- **Ajuste técnico encontrado al medir (dentro del objetivo del paso):** las constantes no eran definiciones. `STAMP_FLOATS`, `maxDelay` o `defaultFps` buscados por su nombre exacto caían en la ruta de texto. `chunk.rs`: `CONST_RE` y `constant_chunks` suman a la ruta de símbolo las declaraciones `const`/`static` con nombre (no `final`, que en Dart abunda en locales). Incluyen los comentarios de encima y hasta 4 constantes vecinas por lado, cualificadas con la definición que las contiene (`Limits.maxPalette`).
- A, búsquedas exactas por nombre de 8 constantes del corpus: decisivas visibles 7 → **9** de 14 y tokens 7212 → **988** (−86 %); q05 y q06 pasan de `absent` a `visible`. q02 `maxDelay`: antes el texto traía la clase entera (3/3); ahora llega solo esa constante (1/3).
- A, `TRY` (`visible.py` busca cada nombre sugerido y mira si trae una decisiva): útil en **2 de 10** búsquedas flojas (q05 natural → `STAMP_FLOATS`, q02 código → `_debounceTimer`). En q11/q13 (sin evidencia) sugiere nombres sin relación (`PaintSession` por "sesión"). No cumple la aceptación por pregunta; pasa a B, que decide si se conserva: se descarta si sube las búsquedas en q11/q13 o no las baja en el resto.
- Estilos de A sin cambios en decisivas. Tests: `suggest.rs` 3, `context.rs` 1 (`TRY`), `chunk.rs` 1 (constantes); `tests/search.rs` `kMaxZoom` ahora espera `ROUTE: symbol` y `kind: const`. `cargo test --workspace` verde; fmt y clippy limpios.
- Skill, `SEARCH_GUIDE` y README EN/ES: `TRY` y constantes por nombre exacto.

Docs: busqueda — la ruta de símbolo reconoce constantes `const`/`static` con sus comentarios y vecinas; `TRY:` sugiere nombres reales del código en búsquedas flojas (útil en 2/10 en A; se decide en B).
