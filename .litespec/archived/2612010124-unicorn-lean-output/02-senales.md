# 02 Señales de confianza y de límite

**Estado:** done (2026-12-01).

**Resultado:** el agente sabe cuándo lo que recibe es débil, cuándo está vacío y qué hacer cuando se cortó la salida.

## Contrato

- **Resultados débiles:** si ningún resultado supera `min_score` y se entregan refs de respaldo, `STATUS: weak` y una línea `WEAK: sin coincidencias fuertes; esto es lo más parecido`. Cada resultado débil va marcado `low`. Nunca se presentan como `high`/`medium`.
- **Vacío y cortado:** `STATUS: empty` (nada coincidió) se distingue de `STATUS: truncated` (hubo más y se cortó). La señal de que se cortó dice qué hacer:
  - `LIMIT: fragments → --offset 8`;
  - `LIMIT: chars → --max-chars N o read`.
- **Contador de la sesión** (usa la memoria de búsqueda de `UNICORN_SESSION`): `EMPTY: 2/2` y `WEAK: 3` acumulados, para que la regla de la skill (paso 06) sea objetiva. Unicorn no bloquea la búsqueda: solo informa.

## Tareas

- [x] `STATUS: weak` y marca `low` (`context.rs`, `render.rs`, JSON).
- [x] Indicaciones en `LIMIT`.
- [ ] ~~Contadores por sesión en `memory.rs`; se reinician con `--fresh` o con una sesión nueva.~~ (desvío, ver Hecho)
- [x] Tests: "TPU" en el fixture da `weak` o `empty`, y un corte por fragmentos sugiere `--offset`.

## Aceptación

- En q11 ("TPU"), Unicorn no entrega `package.nix` como hallazgo: da `empty` o `weak` explícito.
- MCP con los mismos campos.

## Hecho

- `Status::Weak` (`weak`, reemplaza `low_confidence`) con la línea `WEAK: no strong match; these are only the closest, not evidence`.
- `STATUS: empty` también cuando, en una búsqueda léxica sin expansión, ningún candidato contiene ningún término (antes "TPU" devolvía refs sin relación); no se entrega nada.
- `MORE`/`LIMIT` dicen qué hacer (repetir la búsqueda o `read`).
- Desvío: **no** se implementaron contadores por sesión en `memory.rs`. La regla (2 `EMPTY` en total; 3 `WEAK` y concluir) la lleva el agente desde la guía (paso 06): es más simple y no ata el estado del binario a la tarea del agente.
- Arreglo tras la prueba del paso 07: repetir una búsqueda que ya entregó todo devolvía `STATUS: empty` con `OFFSET`, y Sonnet lo tomó como un `EMPTY` real (q01: "no hay evidencia" para `llama_decode`). Ahora vuelve a empezar desde el offset explícito, con el aviso `same search again: nothing new…`. En el bench, `UNICORN_SESSION` es propia de cada corrida.
