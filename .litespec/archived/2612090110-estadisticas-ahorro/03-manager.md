# 03: Manager: ahorro por tipo y filtro por proyecto

Requiere 01: `stats.json` `v: 2`.

- `projects.<ruta>`: `since`, `last`, `queries`, `ms_total`, `ms_hist`, `files`, `parts`, `searches`, `tries_*`, `raw_cur`, `last_words`, `cache_*`, `index_*` y `kinds`.
- `kinds.<tipo> = { calls, raw, out }`, con tipos `search|list|read|document|web|other|hook`.

## Resultado

- La vista Estadísticas tiene un selector **Todos | proyecto…**. Todo responde al proyecto elegido.
- La tarjeta principal pasa a **Tokens ahorrados**, con su % de lo que habría recibido.
- Una tabla por tipo muestra llamadas, crudo, entregado, ahorro y %.
- Inicio muestra el mismo % general.

## Diseño

- `installer/stats.go`:
  - `statsUsage { Calls, Raw, Out }` con `add` y `saved`: la única cuenta de ahorro en Go.
  - `ProjectStats` gana `TokensRaw`, `TokensSaved`, `SavedPct` y `Kinds []KindStats`.
  - `KindStats` lleva `Kind`, `Calls`, `Raw`, `Out`, `Saved` y `SavedPct`, en el orden fijo de `statsKinds` y solo los que tienen llamadas.
  - `TokensOut` = la suma de los tipos de consulta (todo menos `hook`), como en el núcleo.
  - El total suma los `Kinds` por nombre.
  - Se van `TokensAvoided`, `ReducedRuns` y `ReducedTokens`.
  - Sigue en solo lectura.
- `Stats.svelte`:
  - `selected` ('' es Todos) y `view = selected ? proyecto : total`;
  - el selector va en la acción de `Heading`;
  - un clic en una fila de "Por proyecto" la elige;
  - nombres de tipo en un mapa local.
- `Home.svelte`: usa `total.savedPct` y `total.tokensSaved`, sin calcular.
- Bindings TS regenerados con `wails3 generate bindings -clean -ts -i -d frontend/bindings` (desde `installer/`).

## Tareas

- [x] `stats.go` y `TestStatsReadsTheFileWithoutWriting`:
  - un v2 con dos proyectos suma tipos y ahorro;
  - un v1 da `format`;
  - el archivo no se escribe.
- [x] Bindings regenerados.
- [x] `Stats.svelte` y `Home.svelte`.
- [x] Docs: `.litespec/docs/instalador.md` (Resumen y `stats.go`).

## Aceptación

- `cd installer && gofmt -l . && go vet ./... && go test ./...` limpio.
- `cd installer/frontend && npm ci && npm run check && npm run build` limpio.

## Hecho

Hecho (2026-12-08).

- **Checks:** `gofmt`, `go vet` y `go test` limpios; `npm ci`, `npm run check` (0 errores) y `npm run build`. Bindings regenerados: solo cambian los modelos de estadísticas.
- **Detalles:**
  - El selector usa `select.inline`.
  - La fila elegida se resalta con un estilo local.
  - Un clic en un proyecto ya elegido vuelve a Todos.
- **Pendiente del usuario:** mirar la pantalla en el Manager (`wails3 dev`).
- **Docs:** `instalador.md` (Resumen y § Estadísticas).
