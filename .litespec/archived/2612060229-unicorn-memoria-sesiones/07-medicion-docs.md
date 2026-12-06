# 07 · Medición y documentación

## Medición (liviana; lo largo solo si el usuario lo pide)

- [x] `unicorn admin sessions-eval` con el código final: 5 sesiones en español (las del paso 00 se perdieron al reinstalar). Cumple: fragmentos sin respaldo (0,8 %), respuestas legibles (100 %), tiempo por bloque (p50 173 s) y notas en el idioma del usuario (73/73). No cumple la reducción (11,4× por sesiones cortas) ni la RAM (7,1 GB, ya aceptado en el paso 00). Los criterios que se califican a mano esperan `grading.csv`. Resultados en `bench/dev/sesiones.md`.
- [x] Tiempos: por bloque p50 173 s y p95 266 s (5 bloques en 14 min); RAM máxima 7,1 GB; `recall` con Blink cargado ~92 ms de mediana, con proceso incluido. La corrida sin cambios se ve en `sessions-status` cuando no queden bloques pendientes (semana de uso).
- [x] Ajustar con datos: `JOIN` 0,5 → 0,6 según los puntajes de unión medidos. El resto (reemplazo, interés, lote, segmentación) espera `grading.csv` y la semana de uso.
- Una semana de uso real: **fuera de este cambio** (2026-12-06, a pedido del usuario); queda en «Sin verificar» de `.litespec/docs/memoria.md`.
- [x] Resultados en `bench/dev/sesiones.md`.

## Problemas de la prueba real (2026-12-05)

Prueba con calibración Vulkan en Iris Xe (`-ub 128`, lee 180 t/s, escribe 3,5 t/s, ~3,5 min por bloque) y una copia de la base real (30 temas, 75 notas, 348 líneas), con Blink.

- [x] **`recall` estricto con preguntas naturales.** Puntuaba el tema entero (vector promedio + palabras sobre todo el texto) y mostraba el tema completo: «cómo quedó el prompt» no llegaba al umbral («cómo» y «quedó» contaban como palabras faltantes) y, cuando había resultado, el primer tema se comía el tope de 600 tokens. Ahora puntúa cada línea, las palabras de pregunta no cuentan, coinciden por las 5 primeras letras, los tags del tema valen la mitad, de cada tema salen hasta 5 líneas pertinentes con fecha y hora, y el tope se reparte entre temas. Con la copia de la base, «cómo quedó el prompt», «prompt de extracción», «qué modelo elegimos» y «Gemma E2B» devuelven temas pertinentes; «kubernetes» y «cómo se guardan los secretos» no devuelven nada. Tests: `recall::tests` (5).
- [x] **Notas en inglés de charlas en español.** Dos causas: el resumen de compactación de Claude Code (en inglés y redundante: lo ya hablado sigue en el historial) entraba como texto, y «Use the language of the conversation» no alcanzaba con respuestas o documentos en inglés. Ahora el resumen se descarta (`transcript.rs`) y el prompt nombra el idioma detectado en los mensajes del usuario (`extract::prompt`, español o inglés; si no, «the language of the user's messages»). También se ignoran los bloques de código de la respuesta (aparecían líneas ```` ``` ````). Tests: `extract::tests`, `transcript::tests`. **Falta validarlo con el modelo** (corrida real).
- [x] **Notas viejas que contradicen decisiones posteriores.** El orden de los bloques no alcanza: el lote va del historial más reciente al más viejo, así que una charla vieja se procesa después y su línea reemplazaba a la decisión nueva. Ahora, entre dos líneas parecidas del mismo tema, vale la de la nota más nueva (`topics::add_lines`), y `recall` muestra las líneas de la más nueva a la más vieja con hora. Las contradicciones entre temas distintos o con poco parecido (la de `E2B`: «opción liviana» en un tema y «descartado» en otro) siguen dependiendo de que el agente compare fechas. Test: `topics::tests::an_older_conversation_processed_later_does_not_replace_a_newer_line`.
- Visto en los datos, sin resolver: un tema «cajón de sastre» (`Memoria B Implementation`, 15 notas y 58 líneas de temas distintos) porque la unión compara contra el promedio del tema, que se vuelve genérico al crecer. Pendiente de los umbrales de unión con datos.

Evidencia (2026-12-05): `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (402 + 21 + 17 + 8 ok); `gofmt -l .`, `go vet ./...`, `go test ./...` ok.

El usuario reinstaló Unicorn limpio (v0.5.1 del Manager, con el binario reemplazado por el release 0.5.2 de este cambio) y activó la memoria de nuevo. La calibración eligió `-ub 256`.

## Ajustes con la medición (2026-12-05, a pedido del usuario)

- [x] **Prompt de hechos concretos** (`extract::PROMPT`): cada línea es una idea central decidida, hecha, descartada o pendiente; sin «propuesto» («el usuario propuso…») y sin opiniones. Validado con `sessions-eval` (`final2-prompt-hechos`): las explicaciones y observaciones dejan de salir como decisiones, sin atribuciones invertidas, 0 fragmentos sin respaldo. Queda «Decidido:» como prefijo de cosas hechas. Con esto, el criterio de la puerta «decisión y propuesta bien distinguidas» pasa a medir que no aparezca como decidido lo que no se decidió.
- [x] **Bloques que no entran en el contexto:** un bloque de 19.341 tokens (mucho código) fallaba siempre contra `-c 16384` y trababa su historial. Ahora los bloques son de ~5.000 palabras (aproximado: se corta entre intercambios) y, si el servidor responde que no entra, `pipeline::fit` achica cada mensaje en la proporción que falta y reintenta (hasta 2 veces). Test: `pipeline::tests::a_block_too_big_for_the_context_is_shrunk_and_retried`.
- [x] `JOIN` 0,5 → 0,6 (ver arriba): 0 uniones a temas ajenos en la segunda corrida.

Evidencia: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (411 + 22 + 17 + 8 ok); `gofmt -l .`, `go vet ./...`, `go test ./...` ok. Resultados en `bench/dev/sesiones.md`.

## Documentación (en el mismo cambio, lo mínimo)

- [x] `AGENTS.md`: "Sin LLM propios" pasa a "sin LLM en caliente; la memoria de sesiones, opcional, usa un modelo local en segundo plano"; mapa con `memory/` ampliado.
- [x] `.litespec/docs/memoria.md`: sección Memoria de sesiones (flujo, base, interés, `recall`, Manager).
- [x] `.litespec/docs/index.md`: punto 28 actualizado y principio del documento.
- [x] `.litespec/docs/instalador.md`: activación, `llama-server`, modelos y tarea programada.
- [x] `.litespec/docs/cli.md`: `recall` y `[sessions]` en `unicorn.toml`.
- [x] `skills/unicorn/SKILL.md` (paso 05).

## Verificación

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd installer/frontend && npm ci && npm run check && npm run build
cd installer && gofmt -l . && go vet ./... && go test ./...
```

**Aceptación.** Los umbrales de la puerta se repiten con el código final, los tiempos están dentro de lo pedido y los docs describen lo que hay.
