# 03 Consultas por concepto

**Estado:** done (2026-12-01).

**Resultado:** las consultas sin nombre exacto ("default context size", "nodes per submit") ponen la evidencia entre los 3 primeros más seguido.

## Contrato

El contrato se fija después del paso 00, con las fallas reales. Candidatos:
- **Definiciones de valores por encima de sus usos:** una línea `nombre = valor`, un `#define` o un default de un flag de CLI, que contiene los términos, gana a un comentario o a un uso.
- **Términos compuestos en identificadores:** "context size" con `ctx_size`/`n_ctx`, "nodes per submit" con `nodes_per_submit`. Hoy existe la expansión por sinónimos; hay que revisar si llega a los identificadores con `_` y camelCase.
- **Docs contra código:** si los dos coinciden por igual, el código primero cuando la pregunta pide un valor o una ubicación.

## Tareas

- [x] Analizar las fallas de concepto del paso 00 (q09, q14 y las que aparezcan).
- [x] Ajustar el ranking según lo que se encuentre, con tests.
- [x] Medir sin perder aciertos.

## Aceptación

- Mejora el primer acierto de las consultas por concepto, y ninguna consulta que acertaba deja de acertar.

## Hecho

- Términos compuestos: `nodes_per_submit` de la consulta cuenta como presente si aparece dentro de un identificador más largo, alineado a sus `_` (`max_nodes_per_submit`). Se resuelve al buscar, sin cambiar el índice (`retrieve.rs::add_compound_matches`). q14 pasó de 3/6 a 6/6: llama.cpp llega a 93 %.
- Al ubicar, el corte por salto de score es 0,7 en lugar de 0,9 (`LOCATE_CUT_RATIO`): cada resultado es una línea, y un solo resultado le quitaba alternativas al agente. Suma en el repo desconocido (39 % → 44 %) y no cambia llama.cpp.
- Las constantes nombradas con las palabras de la consulta están anotadas en el paso 01.
- Queda pendiente: q11 con "TPU Google backend ggml" sale `ok` con `tpu ✗` (pasaba antes también) y debería ser `weak`.
