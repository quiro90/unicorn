# 05 Extractos alrededor de las coincidencias

**Resultado:** cuando un fragmento grande no se entregaría completo, o es mucho más largo que sus coincidencias, se entrega la firma más las líneas con coincidencias y unas pocas de contexto, con números reales y una marca de salto. Vale para texto y regex.

- Hoy: `fit_fragment` (`context.rs`) recorta por la cabeza (primeras k líneas, mínimo 3) o da el esquema de contenedores (`container.rs`). Casos medidos: regex `static const (debounce|maxDelay)` entrega 47 líneas por 2 útiles (~590 tokens); sección Markdown de 32 líneas cortada en la 9 con el dato en la 16.
- Decisión:
  - Líneas con coincidencia = las del candidato que contienen un término de la consulta (o el patrón regex); se ubican con la misma tokenización que `present`.
  - Extracto: firma/encabezado + cada coincidencia con ±2 líneas, fusionando tramos cercanos; `…` entre tramos (render compact) y `excerpts: [[a,b],…]` en JSON.
  - Se usa si el fragmento no cabe entero **o** si las coincidencias ocupan menos de un tercio de sus líneas y el fragmento tiene más de 20 líneas (umbrales a ajustar con A). Si no, queda el comportamiento actual.
  - `truncated` sigue indicando que no se vio todo.
- Riesgo a vigilar: perder una excepción o una condición sin términos de la consulta (p. ej. el `if (isBusy())` de q02 no contiene "autosave"). Ejemplo que lo expondría: q02 con el estilo código.

## Tareas

- [x] Detección de líneas con coincidencia y armado del extracto en `fit_fragment`; render y JSON.
- [x] Tests: extracto con dos tramos y `…`; fragmento corto sin cambios; regex; números de línea reales.
- [x] Ajustar umbrales con `visible.py` (decisivas visibles y líneas por decisiva).
- [x] Skill: una frase sobre `…`; README EN/ES.

## Aceptación

- A (`--style all`): decisivas visibles ≥ base en todas las preguntas, y líneas entregadas por decisiva menores. Ninguna decisiva pasa de `visible` a `cut`.
- fmt, clippy (también `--no-default-features`), `cargo test --workspace`.

## Evidencia (2026-11-29)

- `context.rs`: `line_matches` (tokens de la consulta o, con regex, los textos encontrados), `excerpt_spans` (±2 líneas, se fusionan tramos a ≤1 línea) y `excerpt_fragment`; campo `Fragment.excerpts` (JSON `excerpts`); `render.rs` numera cada tramo y pone `…` en los saltos. Constantes `EXCERPT_MIN_LINES` 20, `EXCERPT_CONTEXT` 2 y `EXCERPT_SPARSE` 3.
- **Decisión revisada con A** (la primera versión extractaba también texto disperso que cabía entero): q09 natural perdió el valor, porque la línea `defaultFps = 12` no tiene términos de la consulta (justo el riesgo anotado), y el test `unicorn_repo_header_of_score_has_constants` perdió las constantes. Criterio final:
  - con regex, extracto si las coincidencias ocupan ≤1/3 del fragmento: el agente fijó el texto exacto;
  - con texto, solo si el fragmento no cabe entero;
  - nunca en la definición de la ruta de símbolo o mixta;
  - si no caben todos los tramos, se conservan los de más coincidencias distintas, en orden de línea (q05 código pasó de `cut` a `visible`).
- A (`--style all`) frente a 04: decisivas natural 2→2, código 4→**5**, regex 12→**13**/19; ninguna `visible` pasó a `cut`. Regex: tokens medios ~1040 → **~762** (−27 %); líneas por decisiva: q08 30 → 4.5, q02 48 → 28.5, q09 23 → 7.
- Tests nuevos (6) en `context.rs`; `cargo test --workspace` verde; fmt y clippy (también `--no-default-features`) limpios; `go test` de la plantilla ok.
- Skill, `SEARCH_GUIDE` y README EN/ES: `…` en extractos.

Docs: cli — extractos (`excerpts`, `…`): con regex, coincidencias dispersas (≤1/3) en fragmentos de >20 líneas; con texto, solo si no cabe entero; nunca la definición de la ruta símbolo/mixta. Con texto no se extracta lo que cabe, porque el valor suele estar bajo un comentario sin los términos.
