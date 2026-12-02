# unicorn-salida-por-etapas

**Estado:** done (definido y cerrado 2026-12-02). Versión de salida: **0.2.1** (se suma a la 0.2.1 sin publicar).

Parte de lo implementado en [unicorn-familiar-tools](../2612021401-unicorn-familiar-tools/spec.md) (archivado; sus corridas con agentes van al bench nuevo, que el usuario rehace de cero con esta versión).

## Objetivo

Que la salida de `unicorn <herramienta>` sea **breve, ordenada por relevancia y fácil de interpretar**, sin interrumpir el flujo de la IA:

1. Salida **por etapas** con mensajes cortos al inicio de cada una (alta relevancia, baja relevancia, omitidos), sin línea de estado general ni marcas por línea.
2. Lo que no tiene **ninguna** relación con lo que busca la IA se **omite** y se cuenta.
3. El motor semántico (potion o Qwen) **suma** donde puede: reordena por ventanas y decide la relación cuando no hay palabras en común.
4. Unicorn **no bloquea**: es una herramienta de búsqueda. Lo que no es lectura (escrituras, descargas, envíos) pasa a la herramienta real tal cual.
5. Funciona igual en **Linux, macOS y Windows**.
6. Skill, MCP y documentación **consistentes** con todo lo anterior.

## Acuerdo (usuario, 2026-12-01 y 2026-12-02)

- **Orden y omisiones:** "el orden era de primero más importante a último menos, y lo que no tuviera nada que ver se omitía". Desde **2** omitidos va una línea `-- omitted N files`; con 1, ese archivo va al final. "Las omisiones deben ser casos donde realmente no se comparta nada respecto al interés captado por `--words` y/o `--weight`; si no, se posicionan al final".
- **Etapas:** la salida va por etapas con un mensaje claro y conciso **al inicio de cada etapa**, "no por línea ni general": `-- high relevance:` (títulos y contenido breve), `-- low relevance:` (ubicaciones en el formato de la herramienta), `-- omitted N files`. Se quita la línea `STATUS: ok/weak/empty (n/3) · …`.
- **Strikes se mantienen**, con mensaje breve: tras 2 salidas vacías o 3 débiles seguidas, recomendar detenerse o cambiar el criterio de búsqueda. Motivo: MiniMax reintentó ~20 veces sin ajustar el prompt y gastó ~89 % más.
- **Nivel 1 breve:** "presentar información breve pero relevante, así podemos orientar al menor costo posible". El nivel 2 sigue siendo ubicaciones con líneas.
- **Semántica por ventanas:** reordena los primeros 30 candidatos léxicos; si no quedan suficientes de relevancia alta, reordena los 30 siguientes, como máximo 2 veces más (hasta 90). 30 se eligió "para no castigar tanta espera". Se acepta la sugerencia: "suficientes" = los que llenan el nivel 1 (hoy `max_candidates = 10`, en la práctica 5–8 fragmentos por el tope de 800 tokens).
- **Conteos:** devolver lo encontrado aunque no sean archivos ubicables (por ejemplo, cuando la IA quiere contar), y el total sumado en `-c`, "mejor devolver algo que hacer 2 iteraciones".
- **Sin bloqueos:** "la IA usa el programa y envía por medio de Unicorn lo que enviaría sin Unicorn; si decide una acción peligrosa, el agente le pregunta al usuario". Unicorn no maneja permisos ni pregunta (no puede: corre sin terminal). Lo que no es lectura **pasa tal cual** a la herramienta real y su salida vuelve sin rankear. Solo se rechaza lo que se sabe 100 % inútil: `tail -f` (nunca termina).
- **Skill y MCP:** breves y concisos, sin omitir información: cómo se usa, `--words`/`--weight` y qué se espera en ellas.
- **Linux y macOS:** los comandos se ejecutan directo, así que Unicorn solo debe agregar flags que existan en GNU y BSD; pruebas en CI por sistema.
- **Documentación:** actualizarla para que quede consistente (pedido explícito del usuario).

Autorización de implementación: **pasos 01–05** (usuario, 2026-12-02: "Sí, implementá") y **paso 06**, potion propuesto por el instalador (usuario, 2026-12-02: "si te animás podemos cambiarlo ahora, luego lo añadís al spec como tarea y paso pequeño extra"). Archivo: no autorizado.

## Continuidad

- `replace`: política de rechazos de `unicorn-familiar-tools` (paso 03/04 y los ajustes del 2026-12-01 en `crates/unicorn-core/src/run/tool.rs`: `refusal`, `sed_refusal`, `SED_FLAGS`, `is_regex_address`; y `refused` de curl/iwr en `run/web.rs`) → pasar tal cual, salvo `tail -f`. Formato de salida de `run/page.rs` (`STATUS:` + 2 niveles) → etapas. Texto "read-only" de skill, README y docs.
- `extend`: ranking de `run/analyze.rs` (relación y omisión), motor semántico de `neural.rs`/`semantic.rs` (ventanas y texto alrededor de las coincidencias), conteos de `run/found.rs`/`page.rs`, pruebas `run/tests_tools.rs`.
- `preserve`: ejecución sin shell (`run/exec.rs`), `--words`/`--weight`, motor interno de respaldo, topes de `unicorn.toml`, strikes (2 vacíos / 3 débiles), lector web.
- Compatibilidad: `breaking-approved` para el formato de salida y los rechazos (Unicorn no está integrado en ningún lado; sin capas de compatibilidad, regla de `unicorn-familiar-tools`). Los prompts del bench (`bench/prompts/variants/`) se ajustan si nombran `STATUS:`.

## Superficie de salida (ejemplo, búsqueda)

```
-- high relevance (3 of 14 matches, 6 files):
[1] src/llama.cpp:120-131 llama_decode
120:int32_t llama_decode(llama_context * ctx, llama_batch batch) {
…
-- low relevance:
tests/test-decode.cpp:88:    llama_decode(ctx, b);
-- omitted 2 files with no relation to --words
-- 5 more matches in 2 files (narrow with -g, a path or --words)
```

El texto exacto de cada mensaje se fija en el paso 02; esta es la forma acordada.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [01 Pasar sin bloquear](01-pasar-sin-bloquear.md) | none | done |
| [02 Salida por etapas, omisiones y conteos](02-salida-por-etapas.md) | 01 | done |
| [03 Semántica por ventanas](03-semantica-ventanas.md) | 02 | done |
| [04 Linux y macOS](04-linux-macos.md) | none | done |
| [05 Skill, MCP y documentación](05-skill-mcp-docs.md) | 01, 02, 03, 04 | done |
| [06 Potion propuesto por el instalador](06-potion-propuesto.md) | 03 | done |

## Verificación global

- `cargo fmt --check`, `cargo clippy --workspace --all-targets` (también `--no-default-features`), `cargo test --workspace` y `go test` del instalador, en verde.
- Primer acierto sin agentes no peor que lo medido en [bench-dev/v0.2.1.md](../../docs/bench-dev/v0.2.1.md) (llama.cpp 44/58; repo desconocido 18/27 en `admin eval`).
- Ninguna salida de búsqueda supera los topes de `unicorn.toml` (~1.100 tokens).
- Skill, MCP (`run::guide`, que sale de `skills/unicorn/SKILL.md`), README y docs vivas describen la misma superficie.

## Resultado de la verificación global (2026-12-02)

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` con y sin `--no-default-features`, `cargo test --workspace` (246) y con `--no-default-features` (203), `go vet` y `go test` del instalador: en verde. Build `--features embeddings`: compila.
- Primer acierto sin agentes no peor que v0.2.1: llama 44/58 =, repo desconocido 12/18 = (ver nota del 14/18 en [bench-dev](../../docs/bench-dev/v0.2.1.md#salida-por-etapas-2026-12-02)), sin sesgo 5/9, 5/9 y 4/9 → 5/9.
- Salidas dentro del tope: mediana ~2.500 caracteres (~1.040 tokens) en los benches; test `a_large_output_stays_within_the_budget_in_two_levels`.
- Skill, MCP, README y docs vivas describen la misma superficie.
- Linux y macOS: las pruebas por sistema están en CI (`.github/workflows/release.yml`, job `test`) y corren al hacer push; aquí solo se verificó Windows.
- Paso 03 resuelto por el usuario: potion queda activo con palabras conceptuales y el instalador lo propone (paso 06; `go test` del instalador ok).
- Excluido (usuario, 2026-12-02: "en spec no queden pruebas pendientes de benchmark porque debo ajustar y hacerlas de 0 con la nueva versión... si no queda nada pendiente archivamos"): web con potion, costo de Qwen por ventana y corridas con agentes. No se midieron; van al bench nuevo.

## Cierre (2026-12-02)

- Verificación final: fmt, clippy `-D warnings` con y sin `--no-default-features`, `cargo test --workspace` (también `--no-default-features`), `go vet` y `go test` del instalador en verde.
- Docs: `cli.md`, `busqueda.md`, `semantica.md`, `fuentes.md`, `instalador.md`, `index.md` (punto 16), `bench-dev/v0.2.1.md`, `README.md`, `README.ES.md`.
- Archivo: autorizado por el usuario el 2026-12-02 ("si no queda nada pendiente archivamos").
