# unicorn-stats

**Estado:** done, archivado (2026-12-03). Versión **0.2.2**. Queda fuera el benchmark comparativo del usuario (pasos 00 y 05), que pasa al bench nuevo. Nota: lo que este spec dice del MCP (escritura después de responder, carpeta del servidor) quedó obsoleto en v0.3.0, cuando se quitó `unicorn mcp` ([unicorn-hooks](../2612031030-unicorn-hooks/spec.md)).

Autorización: usuario, 2026-12-02 ("ahora sí apliquemos el spec"). El benchmark de referencia (paso 00) no se corrió antes; la línea de base es el commit `0968040`.

## Objetivo

Estadísticas **locales** de uso, sin telemetría externa y con impacto mínimo en el rendimiento:

1. Medir lo que Unicorn ya sabe en cada consulta (tiempo, archivos, fragmentos, tokens, caché) y la indexación.
2. Contar **búsquedas e intentos**: cuántas consultas seguidas y parecidas hace la IA para lo mismo (promedio, mínimo, máximo).
3. Una **estimación conservadora** de tokens evitados, presentada como estimación y no como ahorro real del agente.
4. Verlas por proyecto y globales, con reinicio, en `unicorn admin stats`.
5. De paso: que los **strikes** cuenten por proyecto y solo entre consultas parecidas.

## Acuerdo (usuario, 2026-12-02)

- **Sin telemetría ni contenido:** no se guardan consultas, palabras ni código; solo números y una huella de palabras (hashes).
- **Aproximado está bien:** "si se pierde uno nadie nos va a crucificar". Dos ejecuciones en paralelo pueden pisarse y perder un incremento; no se agregan bloqueos.
- **Un solo archivo** `~/.unicorn/stats.json` y no uno por métrica: con varios archivos el costo sube (cada apertura en Windows son decenas o cientos de µs, más el antivirus) y las pisadas no bajan.
- **Escritura segura:** temporal + renombrar encima. Si el renombrado falla o `stats.json` no se puede leer, se descarta esa actualización y no se toca el archivo: se pierde una consulta, nunca lo acumulado.
- **Fuera del camino de la IA:** por MCP se escribe después de responder, en un hilo aparte; por CLI, después de imprimir el resultado y antes de salir. El tiempo de búsqueda se toma antes de escribir.
- **Estimación sin chamullo:** no se usa "la IA buscaría 3 a 6 veces". Tokens evitados = archivo top completo − lo entregado, sin bajar de 0, una vez por búsqueda. Los intentos por búsqueda se **miden**. Sin porcentajes inventados.
- **Por proyecto:** la cuenta va por la raíz del proyecto, no por la subcarpeta buscada. Dos agentes en proyectos distintos no se mezclan; dos en el mismo proyecto suman juntos (aceptado).
- **Strikes:** una consulta vacía o débil suma strike solo si se parece a la anterior del mismo proyecto. Siguen sin bloquear (solo la línea `STOP:`); un acierto sigue reiniciando la cuenta (caso límite aceptado).
- **Comando:** `unicorn admin stats` y no `--stats` suelto, que choca con los flags que pasan a la herramienta real.
- **Benchmark:** el usuario corre uno de referencia antes de implementar y lo repite después para comparar.

## Continuidad

- `extend`: `run/mod.rs::local` y `run/web.rs` (devolver números además del texto), `run/strikes.rs` (clave por proyecto, similitud), `run/analyze.rs::tokens_and_roots` (huella), `index/write.rs::update` (tiempo de indexación), `neural.rs`/`semantic.rs::VectorCache` y `sources/store.rs` (aciertos de caché), `unicorn-cli/src/admin.rs` (subcomando), `unicorn-cli/src/mcp.rs` (escritura después de responder).
- `preserve`: salida de búsqueda (byte a byte igual), topes de `unicorn.toml`, strikes 2 vacías / 3 débiles y su texto, ejecución sin shell.
- Compatibilidad: `stats.json` nuevo; `strikes.json` cambia de clave (cwd → raíz de proyecto), sin migración (expira a los 10 minutos).

## Raíz de proyecto

Desde la carpeta de trabajo hacia arriba: la primera con `.unicorn/index.db` o `.git`; si no hay ninguna, la carpeta de trabajo. Se usa para stats y strikes.

Riesgo: el MCP usa la carpeta de trabajo del proceso servidor. Si un cliente lo lanza desde el home (instalación de usuario), todo cae en un solo "proyecto". Se documenta; no se resuelve en este spec.

## Formato de `stats.json` (forma, no contrato final)

```json
{ "v": 1,
  "projects": { "C:/…/unicorn": {
    "since": 1764700000, "last": 1764790000,
    "queries": 412, "ms_total": 15656, "ms_hist": [0, 3, 40, …],
    "files": 1730, "parts": 2513,
    "tokens_out": 410000, "tokens_avoided": 1900000,
    "searches": 229, "tries_min": 1, "tries_max": 3, "tries_cur": 1,
    "last_words": [123456, 789012],
    "cache_hit": 300, "cache_miss": 120,
    "index_runs": 12, "index_ms": 16800 } } }
```

Unos 300 bytes por proyecto; crece con la cantidad de proyectos, no de consultas.

## Superficie (boceto)

`▓` = el unicornio en pixel art (con color, en una terminal ancha). Títulos en color/negrita, métricas debajo, un espacio discreto entre secciones.

```
🦄 Unicorn · stats · este proyecto, desde 2026-12-02
   Búsquedas locales: qué tan rápido y cuánto texto le ahorró a tu agente.

Consultas                                  ▓▓▓▓▓▓▓▓▓▓▓▓▓▓
412 · búsquedas 229 · intentos 1.8           ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
(mín 1, máx 3)                              ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
                                           ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
Tiempo                                     ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
38 ms promedio · p95 120 ms                 ▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓
                                             ▓▓▓▓▓▓▓▓▓▓▓▓▓▓
Por consulta                                 ▓▓  ▓▓   ▓▓  ▓▓
4.2 archivos · 6.1 fragmentos

Tokens entregados                          <frase easter egg,
~410 k (promedio ~1 000)                    línea 2>

Tokens evitados
~1.9 M · estimado: archivo top no leído entero

Caché
71 % aciertos

Índice
12 actualizaciones · 1.4 s promedio

☕ https://cafecito.app/juanquiroga
💌 https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE
```

Es indicativo: el reparto exacto del espacio y los textos se fijan en el paso 04.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| 00 Benchmark de referencia (usuario) | none | pending (línea de base: commit `0968040`) |
| [01 Registro y métricas de consulta](01-registro-y-consulta.md) | 00 | done |
| [02 Búsquedas, intentos y strikes por similitud](02-busquedas-y-strikes.md) | 01 | done |
| [03 Caché e indexación](03-cache-e-indice.md) | 01 | done |
| [04 `unicorn admin stats`](04-admin-stats.md) | 01, 02, 03 | done |
| [05 Documentación y benchmark comparativo](05-docs-y-benchmark.md) | 04 | en curso |

## Verificación global

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (también `--no-default-features`), `cargo test --workspace`, en verde.
- La salida de búsqueda no cambia (mismos tests de `run::` y mismo primer acierto en `admin eval`).
- El benchmark del usuario después de implementar no empeora de forma apreciable respecto al de referencia.
- `stats.json` nunca contiene texto de consultas ni de código (test).

## Resultado de la verificación global (2026-12-02)

- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` con y sin `--no-default-features`, `cargo test --workspace` (252 del núcleo, 14 web, 11 del CLI) y con `--no-default-features` (209), `go vet` y `go test` del instalador: en verde. Build release ok.
- La salida de búsqueda no cambia: los tests de `run::` y del CLI pasan sin tocarlos.
- `stats.json` no guarda texto (tests en el núcleo y en el CLI).
- El aviso del linker (`Creando biblioteca unicorn.lib`) ya estaba en `0968040`.
- Pendiente: benchmark del usuario contra `0968040`.
