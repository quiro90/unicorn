# estadisticas-ahorro

**Estado:** done (2026-12-09). Explore confirmado (2026-12-08).

## Objetivo

Que las estadísticas muestren, de forma aproximada y barata, **cuánto ahorra Unicorn y en qué**:

1. **Tokens ahorrados = crudo − entregado**, medido en cada llamada con lo que la herramienta ya tiene en memoria antes de recortar. Reemplaza al estimado del "archivo top" (`tokens_avoided`, `top_bytes`).
2. **Desglose por tipo** de llamada: búsqueda, listado, lectura, documento, web, otros y hook. Así se ve dónde ahorra y dónde no.
3. **Filtro por proyecto** en el Manager (Todos o uno), además de la vista general.

Fuera de alcance: separar por agente. No se puede saber con seguridad en todos los agentes; queda como propuesta a futuro.

## Acuerdo (usuario, 2026-12-08)

- "no me importa si es aproximado, no espero precisión quirúrgica"; "que no haga sentir lento unicorn… con los datos que ya lee y recolecta, sin sumar demasiada complejidad".
- "si no es seguro saber qué agente es lo dejamos general… sino por Proyecto al menos… un filtro por eso".
- Sumar web y documentos: "el total comparado contra lo que trae".
- Llamadas seguidas: se aceptó la regla propuesta (crudo una vez por búsqueda, el mayor de sus intentos; entregado siempre).
- "sin retro compatibilidad, el archivo de métrica anterior lo borro y ya… empezamos de 0".
- "código limpio, buenas prácticas, separar responsabilidades, no duplicar métodos o clases, abstrae y sé organizado".
- Autorizaciones:
  - Spec: "si armemos el litespec".
  - **Implementación: autorizada** ("haz el propose (o aplica si es necesario)", 2026-12-08).
  - Commit: solo si el usuario lo pide.
  - **Archivo: autorizado** ("perfecto archiva ese spec", 2026-12-09), después de revisar el ajuste de lecturas.

## Diseño (una responsabilidad por pieza, un dato en un solo lugar)

- **Núcleo, `stats.rs` → carpeta `stats/`**. Las rutas públicas (`unicorn_core::stats::…`) no cambian: `mod.rs` reexporta.

| Archivo | Qué hace |
|---|---|
| `mod.rs` | API: `Stats`, `Sample`, `apply`, `record*`, `reset`, `file`, `project_root`, `key`, `enabled` |
| `project.rs` | `Project`: acumulado, intentos, p95 y suma de proyectos; `track_search` decide intento y crudo a sumar |
| `usage.rs` | `Kind` y `Usage { calls, raw, out }`: suma, ahorro y %; la única cuenta de ahorro |
| `measure.rs` | La anotación por hilo de una consulta (`measure`, `note_*`, caché, huella en curso) |
| `fingerprint.rs` | Huella de palabras o de rutas leídas (`of_paths`) y `similar` |
| `store.rs` | Lectura y escritura de `stats.json` (versión, bloqueo, temporal y renombrado) |

- **Un solo dato por cosa:**
  - `Project.kinds: BTreeMap<Kind, Usage>` es la única fuente del entregado y del crudo. Se van `tokens_out`, `tokens_avoided`, `reduced_runs` y `reduced_tokens`.
  - "Tokens entregados" = la suma de los tipos de consulta (todo menos `hook`), en `Project::queries_usage()`.
  - Una consulta sin anotación (error, ayuda, descarga) es `Kind::Other` con crudo = entregado, o sea ahorro 0. Así cada consulta cae en un tipo.
- **Crudo de una salida local:** `Found::raw_chars()` (nuevo, en `run/found.rs`) da lo que la herramienta habría impreso. El tipo lo decide una sola función en `run/mod.rs` (`note_found`), en el mismo `match` que elige la página. Las páginas no anotan crudo: solo dibujan.
- **Web:** `read_url` anota su página y `compose` suma en `Wsm.raw_chars` las páginas que mostró. Se anota en un solo lugar por camino.
- **Tope:** `RAW_CAP_TOKENS = 25 000` por llamada, en `usage.rs`. Es aproximadamente lo máximo que da de una vez una herramienta nativa de lectura; es una suposición y no se midió.
- **Misma búsqueda** (la regla existente, `similar` dentro de `SAME_SEARCH_SECS`): el entregado se suma siempre; el crudo solo suma lo que **supera al mayor** de la búsqueda en curso (`raw_cur`). En `read` y `document`, la huella son los archivos leídos (`Sample::search_key`, `fingerprint::of_paths`): así un `cat` cortado seguido de `sed -n` con el resto no cuenta como ahorro lo que la IA terminó leyendo (ajuste del 2026-12-09, pedido por el usuario).
- **Hook:** `record_reduced(root, before, after)` → `Kind::Hook`, exacto, sin tope ni regla de búsqueda.
- **Escritura:** `store::update_in` toma `stats.lock` con `File::try_lock`. Si está ocupado, la muestra se descarta sin esperar. Un archivo con otra `v` se descarta y se empieza de cero. Se van `#[serde(default)]` de `Stats` y `Project`: la versión ya separa formatos.
- **Manager:**
  - Go replica `Usage` una vez (`statsUsage`, con `add` y `saved`) y la usa para el proyecto, el total y cada tipo.
  - Los porcentajes se calculan en Go (`finish`), no en cada vista.
  - El filtro por proyecto es solo del frontend.

## Continuidad

- `replace`:
  - `stats.rs` → `stats/`.
  - `stats.json` `v: 1` → `v: 2`. **Compatibilidad: `breaking-approved`**, sin migración.
  - `note_page(files, parts, top)` → `note_page(files, parts)`.
  - Las secciones "Tokens avoided" y "Reduced outputs" de la vista se unen en "Tokens saved".
- `extend`: `Sample` (`kind`, `raw_chars`), `run/found.rs`, `run/mod.rs::local`, `web/online.rs`, `hook.rs`, `stats_view`, `installer/stats.go`, `Stats.svelte`, `Home.svelte`.
- `preserve`: la salida para la IA, byte a byte; `UNICORN_STATS=0`; la huella; `tries_*`; caché, latencia e índice; las rutas públicas de `stats::`.

## Aceptación general

- Un `cat` de un archivo grande anota `read` con crudo ≈ el archivo y entregado ≈ el tope.
- `web URL` anota `web` con crudo ≈ el texto de la página.
- Dos `rg` parecidos seguidos suman el crudo una vez y los dos entregados.
- Un `cat` cortado y la lectura del resto del mismo archivo suman el crudo una vez.
- `unicorn stats` y el Manager muestran los tokens ahorrados con el desglose por tipo. El Manager filtra por proyecto.
- Sin I/O nuevo en el camino de la consulta (sale el `metadata()` del archivo top; entra solo el bloqueo al escribir).

## Verificación global

Los comandos de `AGENTS.md` § Verificar (Rust, frontend y Go). No hace falta correr benchmarks.

## Estado de cierre

Los tres pasos están hechos. La verificación global quedó limpia el 2026-12-08. El ajuste de lecturas del 2026-12-09 se verificó con `cargo fmt --all --check`, `cargo clippy -p unicorn-core --all-targets -- -D warnings` y los tests de `stats`. Docs: [cli.md](../../docs/cli.md) (§ Estadísticas). Archivado el 2026-12-09. Sin commit.

Límites: el tope de 25 000 tokens y la comparación de la web contra la página entera son supuestos sin medir.

## Pasos

| ID | Paso | Requiere | Estado |
|---|---|---|---|
| 01 | [Medir crudo por tipo en el núcleo](01-medicion-nucleo.md) | none | done |
| 02 | [Vista de `unicorn stats`](02-vista-cli.md) | 01 | done |
| 03 | [Manager: ahorro por tipo y filtro por proyecto](03-manager.md) | 01 | done |
