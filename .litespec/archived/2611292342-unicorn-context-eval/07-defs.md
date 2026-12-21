# 07 Definiciones de lo que menciona un documento (descartado)

**Resultado:** cuando un fragmento de documentación entregado menciona un identificador definido en el código, se muestra dónde está la definición. Unicorn no juzga si el documento está vigente: da el dato para verificarlo.

- Caso q04: el spec archivado dice "18 valores (`STAMP_FLOATS`)"; el código dice 20 (`core/src/canvas.rs:137`).
- Decisión: para fragmentos de Markdown con contenido, identificadores entre backticks que coinciden exactamente con un símbolo definido (`symbol_chunks`/índice de símbolos). Línea `defs: STAMP_FLOATS core/src/canvas.rs:137` bajo el fragmento, máximo 3 por fragmento y solo símbolos con una única definición.
- Se conserva solo si A/B muestran que ayuda sin ruido; si no, se descarta y se registra por qué.

## Tareas

- [ ] Búsqueda de definiciones para identificadores en backticks de los fragmentos de docs entregados; render y JSON (`defs`).
- [ ] Tests: doc con identificador definido → `defs`; identificador ambiguo o inexistente → nada.
- [ ] Medir en A el costo en tokens y en cuántas preguntas aparece.

## Aceptación

- A: costo medio ≤ +5 % de tokens; en q04/q05 aparece la definición de `STAMP_FLOATS`.
- fmt, clippy (también `--no-default-features`), `cargo test --workspace`.

## Resultado (2026-11-29): descartado antes de implementarlo

- Simulación con la CLI (`scratchpad/eval/scripts/defsim.py`): en las secciones Markdown entregadas por 54 consultas (A natural y código, más las de los agentes de la base) hay 88 identificadores de código entre backticks. Buscados solos, **49 (56 %)** resuelven a una única definición, así que el dato existe.
- Costo de hacerlo con una búsqueda de símbolo por nombre: p50 1.25 s por nombre; **+2.6 s de media por búsqueda y hasta +20 s**. Hacerlo bien pide una búsqueda en lote en el índice (una pasada por FTS para todos los nombres más el esquema de esos archivos): más código del que justifica un caso (q04).
- Lo cubre en parte el paso 06: `STAMP_FLOATS` ahora se verifica con una búsqueda exacta de ~100–230 tokens, y la guía (02) pide confirmar los valores en el código.
- Queda como idea futura: `defs` con búsqueda en lote por el índice, medida con estos mismos datos.

Docs: none (descartado; registrado en benchmarks con el cierre).
