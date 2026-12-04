# 05 Relaciones de código

**Estado:** done (2026-12-04).

**Resultado:** en búsquedas de código, Unicorn suma debajo de los resultados un anexo corto con las relaciones que aportan (dónde se define lo que el resultado usa o llama, y quién lo llama), elegidas por relevancia y dentro de un tope, sin ruido.

## Contrato

- **Prerrequisito:** `blink-code-16M` y sus umbrales (paso 01), para elegir qué relación aporta.
- **Antecedente:** el grafo de relaciones como **señal de ranking** (PageRank, familias) se midió y se borró en `unicorn-familiar-tools` paso 01 (empeoraba 16 consultas, mejoraba 7). Acá **no se toca el ranking**: es un anexo aparte, después de elegir los resultados.
- **Qué relaciones:**
  - **definición** de un identificador que aparece en un resultado entregado, está definido en el repo y no está ya en la salida (con `definition.rs` y tree-sitter de `syntax.rs`);
  - **llamadas** (quién usa el símbolo definido en el resultado principal), como conteo y 1–2 ubicaciones, si la consulta es de definición.
- **Cuándo aporta:** el candidato a anexo se puntúa por similitud con la pregunta (code) y por coincidencias con `--words`; entra solo sobre el umbral "alto" de code o con una palabra de la pregunta. Sin candidatos que pasen, no hay anexo.
- **Formato** (inglés, como toda salida): unas pocas líneas tipo `-- related:` con `ruta:línea  firma` (por ejemplo `-- related: defs parse_config → src/config.rs:42 fn parse_config(path: &str)`), dentro de un tope propio en `unicorn.toml` (unos 100–150 tokens, a calibrar).
- **Latencia:** `defs` se descartó por latencia en `unicorn-context-eval` (paso 07). Usar el índice si existe y una búsqueda en lote; tope de tiempo propio: si vence, no hay anexo. Anotar el tiempo agregado.
- **Solo código:** no aplica a la web ni a prosa.

## Tareas

- [x] Detectar identificadores en los resultados entregados y buscar sus definiciones en lote (índice o lectura directa con tope de tiempo).
- [x] Llamadas del símbolo principal en consultas de definición.
- [x] Puntaje y umbral para que entre al anexo; tope de tokens en `unicorn.toml`.
- [x] Formato `-- related:` y su lugar en la salida por etapas (`run/analyze.rs`, `render.rs`).
- [x] Skill y `run::guide()` si hace falta explicarlo (inglés, < 450 tokens, LF).
- [x] Tests: el anexo aparece con la definición de una función llamada en el resultado; no aparece si la definición ya está en la salida; no aparece si nada pasa el umbral; respeta el tope.
- [x] Medir con las preguntas de código del paso 00: cuántas veces el anexo trae la evidencia que faltaba en el top, tokens y tiempo agregados. Anotar en `bench-dev/blink.md` (sección "relaciones").

## Aceptación

- El primer acierto no baja (el ranking no cambia).
- En las preguntas del juego donde la evidencia está en una definición llamada por el resultado, el anexo la trae.
- Tiempo agregado anotado y dentro del tope; sin anexo cuando no aporta.

## Hecho

- `run/related.rs`, llamado desde `Paging::lines` (`run/mod.rs`) con los primeros `max_candidates` fragmentos de código cuando la búsqueda no fue débil; `page::lines` lo pone después de la etapa alta, entero o nada.
- **Definiciones:** llamadas por regex (`name(`, `path::name(`; un método `.name(` solo si nombra la consulta), sin palabras de control ni llamadas comunes ni lo definido en lo mostrado; hasta 6 nombres, primero los que comparten una palabra con la consulta. Se buscan con `definition::pattern` en archivos del **mismo lenguaje**: los mostrados, sus carpetas y, para los nombres que nombran la consulta, el resto del proyecto (`walk_all`) hasta 400 ms. La línea tiene que declarar algo que se llama (`name(`, `name<`, `struct/class/record/enum name`). Fuera lo que ya está en un fragmento mostrado.
- **Llamadas:** si la consulta nombra tal cual el símbolo del primer resultado (`--words bm25f`), cuántas llamadas tiene y las 2 primeras ubicaciones.
- **Umbral:** entra una definición cuyo nombre comparte una palabra con la consulta, o cuya firma tiene similitud de `blink-code-16M` ≥ su umbral alto (0,5). Hasta 3.
- **Formato:** `-- related: NAME is called in N places: ruta:línea, ruta:línea` y `-- related: definitions used above:` con `ruta:línea: firma`; tope `[output] related_tokens = 120` (0 lo apaga).
- **Decisiones:** sin tree-sitter (el patrón por línea de `definition.rs` alcanza y no suma tiempo de parseo); sin índice (la lectura de los archivos mostrados y sus carpetas cuesta 35–75 ms); la skill no cambia (el anexo se explica solo).
- Tests: `a_called_definition_related_to_the_query_is_annexed`, `a_definition_already_shown_is_not_repeated`, `an_unrelated_definition_needs_similarity_over_the_threshold`, `a_field_or_another_language_is_not_the_definition`, `a_definition_query_counts_its_callers`, `the_annex_respects_its_budget`.
- Medición en [bench-dev/blink.md](../../docs/bench-dev/blink.md#relaciones-de-código-2026-12-04-paso-05).

Docs: cli (anexo `-- related:` en la salida por etapas y `related_tokens`).
