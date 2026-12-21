# 04 · Respuesta web JSON con estado honesto

**Resultado.** `web URL "clave"` sobre un JSON entrega lo que se pidió dentro del presupuesto. Si el valor no entra, entrega el comienzo recortado y marcado. Solo si no queda nada útil la respuesta es `Weak`. Nunca texto vacío con estado `Ok`.

**Punto de partida.**
- `summarize` ([online.rs:118](../../../crates/unicorn-core/src/run/web/online.rs)), rama JSON: suma líneas de `json_fields` mientras caben y devuelve `answered: true` aunque no haya entrado ninguna.
- `read_url` ([online.rs:247](../../../crates/unicorn-core/src/run/web/online.rs)) decide `Status::Ok` con `picked.answered`; los strikes cuentan ese `Ok` falso.

**Decisiones.**
- La decisión se toma donde se aplica el presupuesto: función nueva `json_excerpt(fields, tokens) -> Option<String>`. Si la primera línea no entra, se recorta al presupuesto con una marca de corte (`…`, la misma que use la reducción de páginas, si ya hay una). `None` si no hay campos.
- `answered = excerpt.is_some()`.
- Si la rama JSON queda como un bloque propio de más de ~40 líneas, se mueve a `run/web/json.rs` junto con `json_fields`. Si no, se queda en `online.rs`.

**Tareas**

- [x] `json_excerpt` y su uso en `summarize`.
- [x] Tests.
- [x] Docs: `fuentes.md` o `reduccion.md`, donde se describa la lectura de JSON (una línea: valor recortado al presupuesto).

**Comprobaciones (requeridas).**
- `Document` JSON local con `{"clave": "<texto de 3× el presupuesto>"}` y pregunta `clave` → texto no vacío, recortado, `answered: true`.
- Pregunta con una clave que no existe → cae en la reducción normal, como hoy.
- Presupuesto 0 → `answered: false`.

**Hecho (2026-12-07).** `json_excerpt` en `run/web/online.rs` (la rama JSON quedó corta: no se movió a `json.rs`), recorte con `tokens::clip`. Tests: `a_json_value_larger_than_the_budget_comes_cut_not_empty`, `with_no_room_a_json_answer_is_not_answered`.
Docs: fuentes — valor recortado con `…` o respuesta débil.
