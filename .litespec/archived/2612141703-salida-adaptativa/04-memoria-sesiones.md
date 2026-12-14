# 04 — Memoria de sesiones (`recall`) con techo indicativo

> Reemplazado por [recall-por-puntos](../2612141703-recall-por-puntos/spec.md): `recall` ya no tiene techo de tokens ni `[recall] topics`.

## Objetivo

Desacoplar `unicorn recall` de `[output]` (`massive_budget`), subir su techo indicativo por defecto a `1500` tokens (configurable en `[recall] tokens`) y mantener intacta su búsqueda por relevancia temática y prioridad por proyecto.

## Cambios

### 1. `crates/unicorn-core/src/memory/sessions/recall.rs`

- Actualizar `pub const MAX_TOKENS: usize = 1500;` (usado por `config::Recall::default()`).
- Eliminar el campo `pub output: crate::config::Output` de `recall::Query` (y en su llamador `crates/unicorn-cli/src/recall.rs`): `recall` ya no depende de `[output]` ni llama a `massive_budget`.
- **Comportamiento del techo indicativo (`query.limits.tokens`):**
  - Se conserva el puntaje por relevancia (`0,7·Blink + 0,3·palabras + 0,2·título`), el umbral mínimo (`0,39` con Blink / `0,5` sin Blink), la prioridad del proyecto actual antes que otros proyectos (`· project: RAÍZ`) y `[recall] topics` (3 por defecto).
  - Al renderizar temas y líneas, el techo `query.limits.tokens` es **indicativo** (via `budget::SafetyCeiling`):
    - No corta una línea de nota por la mitad; cierra limpio en el límite de línea.
    - Nunca rellena si los temas coincidentes pesan menos que el techo.
    - Si la consulta pide un tema específico por título (o coincide un único tema), permite mostrar más líneas de ese tema dentro del techo de `1500` tokens en vez de cortarlo artificialmente en 5 líneas cuando hay espacio de sobra.
  - El índice `-- N more topics (unicorn recall "<title>" for one):` usa el espacio restante hasta el techo (garantizando al menos `HERE_TOKENS = 80` si los temas detallados ya llenaron el techo).
- **Búsquedas por fecha (`--since`, `--until`):** usan exactamente el mismo techo indicativo `query.limits.tokens`.

## Criterios de aceptación

1. `recall::Query` no recibe `config::Output` ni usa `massive_budget`.
2. Con `[recall]` por defecto, `recall` entrega temas relevantes hasta el techo indicativo de `1500` tokens sin partir líneas a la mitad.
3. Si solo coinciden 200 tokens de notas relevantes, entrega solo esos 200 tokens.
4. Sigue priorizando el proyecto actual, respetando `--since`/`--until` y mostrando `-- N more topics:` con al menos `HERE_TOKENS` cuando hay más coincidencias.
5. Todos los tests de `memory/sessions/recall` y `unicorn-cli` pasan en verde.
