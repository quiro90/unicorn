# 01 La definición primero

**Estado:** done (2026-12-01).

**Resultado:** si la consulta tiene un identificador exacto (`llama_decode`, `GGML_MAX_DIMS`, `ggml_tensor`), el fragmento que lo **define** sale primero, delante de docs, headers y usos.

## Contrato

- **Bono de definición en el ranking:** un fragmento con una línea que declara el identificador de la consulta, según el patrón de declaración independiente del lenguaje, gana un bono que lo pone por delante de los usos. El patrón se mueve de `main.rs` a `unicorn-core`, para que lo compartan `def` y `search`.
- **Si el identificador está en una declaración del header y en la definición con cuerpo** (C/C++), gana la del cuerpo. Es lo que pide casi siempre el agente, y la del header va segunda.
- **`--kind fn|type|const` no deja afuera una definición** solo porque el índice no le puso nombre: si la línea de declaración coincide con el patrón, cuenta como de ese tipo.
- **Firmas de C/C++ en varias líneas** (`int32_t llama_decode(\n    llama_context * ctx, …) {`): el indexador las nombra. Es la causa de q01.
- **`#define NOMBRE valor`** cuenta como `const` y como definición (q02).

## Tareas

- [x] Mover `definition_pattern` a `unicorn-core` y usarlo en el ranking (`retrieve.rs`/`score.rs`).
- [ ] ~~Nombrar las firmas multilínea de C/C++ en el indexador.~~ (desvío, ver Hecho)
- [x] `--kind` con el patrón de declaración.
- [x] Tests en el fixture: definición multilínea, `#define` y header contra cuerpo.
- [x] Medir con el paso 00: q01, q02 y q14, sin perder las que ya acertaban.

## Aceptación

- q01 y q02 con primer acierto en todas sus consultas.
- Ninguna consulta que acertaba deja de acertar.

## Hecho

- `unicorn-core/src/definition.rs`: el patrón de declaración (antes en `main.rs`), `Definitions::of_query` y `classify`, que distingue definición con cuerpo o valor (`Definition`) de la sola declaración de un header (`Declaration`).
- Ranking (`retrieve.rs`): bono de 0,3 para la definición y de 0,1 para la declaración, si el fragmento ya es de relevancia media; el puntaje queda topeado en 1. El bono va en `Ranked::boost` y el corte por salto de score se mide sin él (`context.rs`); sin eso, q08 perdía la evidencia.
- `--kind fn|type|const` deja pasar una definición aunque el índice no la nombre (`Kinds::wants_code`).
- Desvío: no se tocó el indexador. Las firmas multilínea de C/C++ se resuelven con el patrón sobre el fragmento, no con un nombre en el índice. `#define` y `option()` ya los cubría el patrón.
- Agregado después de medir el paso 04: en una consulta de palabras sueltas, una declaración con valor cuyo nombre está hecho de esas palabras (`page bytes default` → `DEFAULT_PAGE_BYTES`) cuenta como definición. Exige todas las partes del nombre, o todas menos una; compartir un prefijo no alcanza (una primera versión más laxa bajaba llama.cpp a 88 %).
- llama.cpp: 71 % → 86 %, sin perder ninguna consulta.
