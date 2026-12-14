# Salida adaptativa por relevancia y techo de seguridad

Estado `done` · Archivada el 14 de diciembre de 2026 a pedido de la persona («perfecto, archiva los spec entonces»). Pendiente de medir con agentes: sigue en [index.md](../../docs/index.md#pendientes-abiertos).

## Objetivo

Reemplazar los topes fijos de tokens (`700` / `1000`) y el escalado por múltiplos (`massive_trigger`, `massive_factor`, `after_trigger`) por un modelo de salida adaptativo, coherente y sin duplicación de lógica:

- **Búsqueda general y listados** (`rg`, `grep`, `git grep`, `Select-String`, `findstr`, `find`, `ls`, `fd`, `tree`, `Get-ChildItem`, `post-tool` y futuras fuentes estructuradas como MCP): porcentajes máximos sobre el tamaño original con piso mínimo (`min_tokens`), freno de relevancia y techo de seguridad (`max_tokens`).
- **Web y documentos** (`web URL`, `web "pregunta"`, `curl`/`iwr`, `cat`/`head`/`tail`/`sed`, `.docx`/`.xlsx`/`.pptx`/ODF): extracción guiada por matching y relevancia sin recorte forzado de información útil, acotando solo los refuerzos (URLs extra, otras secciones, pie) y aplicando el techo de seguridad indicativo.
- **Memoria de sesiones (`unicorn recall`)**: relevancia temática y orden por proyecto como hoy, con techo de seguridad indicativo propio (`1500` tokens por defecto, configurable) y sin depender de `[output]`.

El objetivo es reducir turnos extra de los agentes sin sacrificar el ahorro de contexto ni permitir volcados descontrolados.

## Acuerdo

- **Sin retrocompatibilidad ni código legacy:** no se mantienen claves viejas, alias ni migradores de `unicorn.toml`. Se conserva `#[serde(deny_unknown_fields)]` y la validación `unicorn settings --check --compatible`; un `unicorn.toml` del formato anterior se considera incompatible y se pisa con los valores por defecto (como hoy).
- **Invariante universal «nunca más pesado que el original»:** en toda operación que filtra o formatea una entrada cruda (búsqueda, listados, lectura/documentos, web, `post-tool`), si la salida armada por Unicorn (incluidos extractos, cabeceras y notas) supera en tokens/caracteres a la salida original, se descarta el recorte y se devuelve el original (reordenado si aplica).
- **Ningún techo obliga a rellenar:** tanto el piso (`min_tokens`), los porcentajes máximos y el techo de seguridad (`max_tokens`) son **máximos indicativos**, nunca metas de relleno. Si lo relevante es el 10 %, se entrega el 10 %.
- **Sin señal de relevancia (sin `--words`, `--weight` ni pregunta):** Unicorn no inventa qué recortar por relevancia; reordena por pesos/heurísticas cuando aplica y solo frena ante salidas enormes con el techo de seguridad.
- **Piso mínimo (`min_tokens`, defecto `600`, configurable):** por debajo de ese tamaño no se aplica recorte por porcentaje, pero **sí se reordena**. Por encima de `min_tokens`, el techo porcentual nunca cae por debajo del piso (`clamp(% × original, min_tokens, max_tokens)`), evitando que una entrada de 700 tokens reciba menos techo que una de 600.
- **Techo indicativo (corte limpio por unidad):** al alcanzar un techo de seguridad, se corta limpiamente en límite de bloque, línea u oración; no se parte una frase o bloque a la mitad para clavar un número exacto de tokens.
- **Freno de relevancia en local:** la etapa alta y la etapa baja de búsquedas locales dejan de rellenar el 100 % del presupuesto con coincidencias débiles; incorporan un corte por caída de relevancia análogo al `KNEE` de `distill/`.
- **Web y documentos usan una regla distinta de búsqueda/listados:**
  - La extracción del contenido útil responde al matching (`distill/` con `KNEE` en web; secciones que matchean en documentos), sin forzar un tope chico de tokens ni un porcentaje que ampute pasajes relevantes.
  - Sí se acotan y categorizan los refuerzos: `top`, `suggestions`, `answer_top`, `answer_suggestions`, `-- other sections:`, `-- related:` y pie.
  - Sigue aplicando `salida ≤ original` y el techo de seguridad indicativo `max_tokens`.
- **Memoria de sesiones (`recall`):** mantiene relevancia temática (`0,39`/`0,5`), proyecto actual primero y después otros proyectos, `[recall] topics` e índice de otros temas coincidentes. Sube `[recall] tokens` por defecto a `1500` (configurable) como techo de seguridad indicativo y elimina su acoplamiento con `[output]`.
- **Memoria de archivos (`-- often used with:`):** sin cambios (`often_used_max = 3`).
- **Calidad de código:** sin duplicación de fórmulas de presupuesto, responsabilidades claras (SOLID), arquitectura limpia y eliminación de código muerto y claves obsoletas dentro del mismo cambio.

### Interpretaciones a confirmar durante la revisión

| Tema | Elección propuesta | Motivo | Paso |
|---|---|---|---|
| Valor por defecto de `output.max_tokens` | `5000` tokens (rango `1500..=16000`, paso `500`) | Permite entregar ~2500–4500 tokens relevantes en salidas medianas/grandes sin explotar el contexto ante salidas de 100k+ tokens | 01 |
| Porcentajes por defecto en `[output]` | `search_high_percent = 40`, `search_rest_percent = 20`, `list_percent = 40` (paso `5`; rangos `10..=80`, `0..=50` y `10..=90`) | Mantiene la proporción 2:1 entre alta relevancia y resto (máx. 60 % en búsqueda) y 40 % máx. en listados filtrados | 01, 02 |
| Salidas enormes *sin* `--words` (`cat`, `find`, `ls`) | Aplican `output.max_tokens` como techo de seguridad (en listados agrupando por carpeta; en `cat`/docs cortando limpio con `sed -n` o índice de títulos) | Evita que un `find .` de 30.000 rutas o un `cat` de 10 MB sin `--words` sature la ventana del agente | 02, 03 |
| Corte por relevancia en local (`page.rs`) | `KNEE` relativo al mejor puntaje (0,35 en etapa alta cuando hay señal; tope de líneas en etapa baja y exclusión de puntaje marginal) | Evita que aumentar el techo porcentual llene `-- low relevance:` con ruido | 02 |
| `web.answer_tokens` | Se conserva (defecto `1500`, rango `300..=6000`) como techo indicativo de la respuesta de una API inteligente (corte por oración, sin `massive_budget`) | La respuesta de una API ya es texto generado; tener su propio techo indicativo evita cortar respuestas largas en 900 | 01, 03 |
| `recall` con título exacto | Sigue mostrando las líneas más nuevas del tema dentro del nuevo techo de `1500` tokens (sin el tope chico de `600` y subiendo `LINES_PER_TOPIC` cuando se pide un solo tema por título) | Al pedir `unicorn recall "<título>"` explícitamente, la IA quiere la historia completa de ese tema dentro del techo | 04 |

## Ajustes posteriores a la revisión

| Tema | Decisión |
|---|---|
| Búsqueda chica con `--words` | Si los extractos pesan más que el original, salen las líneas originales reordenadas **más** `-- related:` y `-- often used with:`, aunque los anexos superen el original. |
| Extracto junto a una API inteligente | Se conserva `web.answer_content_tokens` (300): es un refuerzo y queda acotado. |
| Listado agrupado | El espacio que sobra se reparte en más nombres por carpeta. |
| Primera línea mayor que el techo | Se corta al techo: es el único caso en que se parte una línea. |
| Guarda de `post-tool` | No usa `keep_if_smaller`: reemplazar la salida exige ahorrar tokens (no solo no pesar más) y, si no, no interviene y borra la copia guardada. |
| `recall` por período | Hasta 5 líneas por tema; solo un tema pedido por título se extiende a 25. |

Donde este spec y sus pasos nombran `run/page.rs`, hoy es la carpeta `run/page/` (un archivo por tipo de salida). Donde dicen que `web.answer_content_tokens` se elimina o nombran `SafetyCeiling`, vale esta tabla (hoy es `budget::take_lines`).

## Fuera de alcance

- Integración del protocolo MCP (solo dejamos el motor de presupuesto desacoplado y listo para reutilizarse cuando se especifique MCP).
- Cambios en el algoritmo de scoring léxico (BM25F, bonos, pesos), embeddings Blink, MMR, `distill/` scoring o extracción de sesiones con LLM.
- Migración automática de `unicorn.toml` viejos (se rechazan como incompatibles y se pisan con defaults).
- Nuevas herramientas CLI o cambios en `skills/unicorn/SKILL.md` que excedan el límite de 450 tokens.

## Continuidad

- `preserve` · `required`: interfaz CLI (`unicorn <herramienta> [--words] [--weight]`), formato de etapas (`-- high relevance`, `-- low relevance`, `-- omitted`, `-- related:`, `-- often used with:`, `TRY:`, `STOP:`), `strikes`, memoria corta (`memory/recent.rs`), memoria de archivos, estadísticas (`stats/`), `unicorn settings --check --compatible` y comportamiento de `#[serde(deny_unknown_fields)]`.
- `extend`: `crates/unicorn-core/src/budget.rs` (nuevo módulo único de políticas de presupuesto y guarda `salida ≤ original`), freno de relevancia en `run/page.rs`, agrupación por carpeta compartida entre `run/page.rs` y `run/after/`.
- `replace` · `breaking-approved`:
  - En `[output]` de `unicorn.toml`: se **eliminan** `content_tokens`, `total_tokens`, `massive_trigger`, `massive_factor`, `after_trigger`; se **introducen** `min_tokens`, `max_tokens`, `search_high_percent`, `search_rest_percent`, `list_percent`.
  - En `[web]` de `unicorn.toml`: se **eliminan** `content_tokens` y `answer_content_tokens`; se ajusta `answer_tokens` (techo indicativo).
  - En `[recall]` de `unicorn.toml`: `tokens` pasa de defecto `600` a `1500` (techo indicativo).

## Hechos verificados

- `crates/unicorn-core/src/config/mod.rs`: `Output` define hoy `content_tokens` (700), `total_tokens` (1000), `massive_trigger` (9), `massive_factor` (2.5), `after_trigger` (1.2) y los métodos `massive_budget` y `after_budget`. `WebLimits` define `content_tokens` (700), `answer_tokens` (900) y `answer_content_tokens` (300).
- `crates/unicorn-core/src/config/layer.rs`: todas las tablas `Raw*` usan `#[serde(deny_unknown_fields)]`; `unicorn settings --check FILE --compatible` devuelve `false` ante claves eliminadas o fuera de rango, lo que hace que el instalador pise el archivo incompatible con defaults.
- `crates/unicorn-core/src/config/catalog.rs`: `BOUNDS` y `Config::numbers()` son la única fuente de verdad del catálogo que consume el Manager por `unicorn settings`.
- `crates/unicorn-core/src/run/page.rs`: `content_plain` corta fijo en `total_tokens - 70` (930); `paths` corta fijo en 930 sin agrupar; `lines` rellena `-- low relevance:` hasta agotar `total_tokens` sin freno de relevancia; `content_words` corta en 700/1000.
- `crates/unicorn-core/src/run/after/mod.rs`: usa `after_budget` y `massive_budget`, y ya implementa agrupación por carpeta en `run/after/paths.rs` y la regla de no entregar más que el original.
- `crates/unicorn-core/src/run/web/online.rs`: `page_budget` aplica `massive_budget(web.content_tokens, raw)` (techo 1750); `compose` reparte `tokens` fijo entre `top` resultados. `distill/mod.rs` ya tiene `KNEE = 0.35`.
- `crates/unicorn-core/src/memory/sessions/recall.rs`: `MAX_TOKENS = 600`; `Query` recibe `output: config::Output` solo para llamar a `massive_budget` sobre el índice.
- `installer/frontend/src/views/Advanced.svelte`: mapea cada clave de `BOUNDS` a sus textos ES/EN.

## Arquitectura

Principios aplicados (SOLID y cero duplicación):

```
config::Output / WebLimits / Recall
        │
        ▼
  budget.rs  (única fuente de verdad de políticas de tamaño)
   ├── ProportionalBudget   → cálculo clamp(% × raw, min_tokens, max_tokens) para búsqueda y listados
   ├── SafetyCeiling        → techo indicativo (corte limpio por unidad) para web, docs, recall y volcados sin filtro
   └── keep_if_smaller()    → invariante universal: si salida_formateada > original, devuelve original
        │
        ├──► run/page.rs + run/after/   (búsqueda, listados y post-tool; comparten agrupación de rutas)
        ├──► run/page.rs (content)      (lectura de archivos y documentos Office/ODF)
        ├──► run/web/online.rs          (web URL, web búsqueda, API answers)
        └──► memory/sessions/recall.rs  (techo indicativo propio, desacoplado de [output])
```

- **Responsabilidad única (SRP):** `budget.rs` encapsula toda la matemática de presupuestos, pisos, porcentajes, techos indicativos y la guarda `salida ≤ original`. Ningún consumidor (`page.rs`, `after/`, `web/`, `recall.rs`) vuelve a escribir fórmulas de `chars_for` / `massive_budget` / `clamp`.
- **Abierto/cerrado sin sobre-abstracción (OCP):** nuevas fuentes (como MCP) simplemente construyen un `BudgetPolicy` (proporcional o matching+techo) usando `budget.rs`, sin traits innecesarios ni duplicar lógica de recorte.
- **Desacoplamiento (DIP / ISP):** `recall.rs` recibe únicamente `config::Recall` (se elimina su dependencia de `config::Output`). `run/after/paths.rs` extrae la agrupación de rutas por carpeta a un helper reutilizable que también usa `run/page.rs` para listados masivos sin filtro.
- **Sin código muerto:** al eliminar `massive_budget`, `after_budget` y las claves obsoletas de `config/`, `catalog.rs` y `Advanced.svelte`, no queda ninguna rama muerta ni adaptador de compatibilidad.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Configuración nueva y módulo único `budget.rs`](01-config-y-presupuesto.md) | — | done |
| 02 | [Búsqueda local, listados y `post-tool` adaptativos](02-busqueda-y-listados.md) | 01 | done |
| 03 | [Web y documentos guiados por matching + refuerzos](03-web-y-documentos.md) | 01 | done |
| 04 | [Memoria de sesiones (`recall`) con techo indicativo de 1500](04-memoria-sesiones.md) | 01 | done |
| 05 | [Manager (`Advanced.svelte`), tests de integración y documentación viva](05-manager-y-docs.md) | 02, 03, 04 | done |

01 es la base; 02, 03 y 04 pueden implementarse en paralelo o en orden sobre 01; 05 cierra la UI del Manager, verificación integral y docs.

## Aceptación global

1. Un `unicorn.toml` con claves del formato anterior (`content_tokens`, `total_tokens`, `massive_trigger`, `massive_factor`, `after_trigger`, `web.content_tokens`, `web.answer_content_tokens`) falla validación y `unicorn settings --check FILE --compatible` devuelve `false` (el instalador lo pisa con defaults).
2. En cualquier operación local, documental, web o `post-tool`, la salida formateada nunca pesa más que el original crudo cuando hay señal de recorte; si el formato con extractos agranda el texto, se entrega el original (reordenado si aplica).
3. En búsquedas/listados con `--words`/`--weight`:
   - con entrada `≤ min_tokens` (600), no recorta por porcentaje pero sí reordena;
   - con entrada `> min_tokens`, el techo escala con `clamp(% × raw, min_tokens, max_tokens)` y nunca baja de `min_tokens`;
   - si solo el 10 % es relevante, entrega ~10 % (no rellena hasta el techo).
4. En búsquedas/listados sin `--words`/`--weight`: no recorta por relevancia, solo reordena; si supera `max_tokens`, frena limpiamente (agrupando por carpeta en listados).
5. En web y documentos con pregunta/`--words`: entrega todo lo relevante que pasa el matching (`KNEE`/coincidencia) sin estrangular a 700 tokens, acotando solo refuerzos (`top`, `suggestions`, otras secciones, pie) y respetando el techo indicativo `max_tokens` y `salida ≤ original`.
6. En `unicorn recall`: defecto `1500` tokens indicativos (corte limpio por línea), sin acoplamiento a `[output]`, manteniendo umbral de relevancia, orden de proyectos e índice de temas.
7. El Manager muestra exactamente las claves nuevas en ES/EN, valida con `unicorn settings --check` y guarda/resetea sin referencias a claves viejas.

## Verificación global

Comandos de [AGENTS.md](../../../AGENTS.md#verification):

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd installer/frontend && npm ci && npm run check && npm run build
cd installer && gofmt -l . && go vet ./... && go test ./...
```

Todo test aislado con `UNICORN_HOME` temporal, red en `127.0.0.1` y `keyring.MockInit()`.

**Pendiente de medir tras implementar:** comparar con `bench/general/` (en particular casos de documentos, web y Godot) la reducción de turnos y el balance total de tokens frente a la versión anterior.

## Riesgos

- **Calibración del freno de relevancia local:** un `KNEE` demasiado estricto en `rg` podría ocultar coincidencias secundarias útiles; uno demasiado laxo dejaría entrar ruido en la etapa baja. Se valida con tests unitarios sobre salidas con alta y baja dispersión de puntajes y queda pendiente medir en `bench/general/`.
- **Tests existentes que asumían topes fijos de 700/1000:** varios tests en `run/page.rs`, `run/after/`, `run/web/`, `config/tests.rs` y `recall.rs` tendrán que actualizarse al nuevo contrato en sus respectivos pasos.

## Cierre

- **Verificado:** `cargo fmt`, `clippy` y 816 tests; `npm run check` y `build`; `gofmt`, `go vet` y `go test`. Solo en Windows.
- **Docs:** cli.md, hook.md, estado.md, instalador.md.
