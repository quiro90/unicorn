# 05 · Manager y documentación

**Resultado:** el usuario ajusta la ventana desde Avanzado → Memoria con un texto claro, y la documentación viva describe la memoria corta por agente.

Requiere: `memory.recent_secs` en `BOUNDS` (02) y el comportamiento final (03, 04).

## Tareas

- [x] `installer/frontend/src/views/Advanced.svelte`: entrada `'memory.recent_secs'` junto a `memory.relations_mb`:
  - es: «Memoria corta» — «Cuánto recuerda Unicorn lo que ya le entregó a cada agente. Si el agente vuelve a buscar dentro de este tiempo, ve primero lo que no vio.»
  - en: «Short-term memory» — «How long Unicorn remembers what it already gave each agent. If the agent searches again within this time, it sees what it missed first.»
  - Revisar que la unidad `secs` tenga etiqueta; si no existe, agregarla.
- [x] Bindings o catálogo del Manager, si `BOUNDS` no llega solo (verificar `SetAdvanced` / `catalog`).
- [x] Docs vivas:
  - `memoria.md`: sección «Memoria corta» (clave proyecto + agente, identidad, ventana, bajar y no sacar, `kind`).
  - `cli.md`: línea `-- already shown` y aviso de nada nuevo; `[memory] recent_secs`.
  - `hook.md`: el `post-tool` deja de comparar comandos.
  - `estado.md`: `recent.json` en el estado temporal; se van `after/recent.json` y `memory-shown.json`.
  - `instalador.md`: la opción en Avanzado → Memoria.
  - `index.md`: enlaces y pendientes (Linux/macOS sin probar; variables de OpenCode y Gemini si no se confirmaron).

## Aceptación

- `npm run check && npm run build` y `go test ./...` verdes.
- El usuario ve la opción en Avanzado → Memoria, la cambia y queda en `unicorn.toml` (verificación del usuario).
- Verificación global de `AGENTS.md`.

## Evidencia

- `Advanced.svelte`: `memory.recent_secs` con el texto acordado (es/en); la unidad `secs` ya existía. El catálogo llega solo desde `config::BOUNDS` (sin cambios en Go).
- Docs: `memoria.md` (sección «Memoria corta» y la línea de sugerencias), `hook.md` (repetición), `estado.md` (`tmp/recent.json`; se van `tmp/memory-shown.json` y `after/recent.json`), `cli.md` (`recent_secs` y la línea de la página), `instalador.md` (opción), `index.md` (pendiente Linux/macOS y otros agentes), `AGENTS.md` (mapa).
- `npm run check` (0 errores) y `npm run build` verdes; `gofmt -l .` vacío, `go vet` y `go test ./...` verdes. Sin `npm ci` (no se descargó nada; `node_modules` ya estaba).
- Pendiente del usuario: ver la opción en Avanzado › Memoria y que se guarde en `unicorn.toml`.

Estado: done.

Docs: instalador — `memory.recent_secs` en Avanzado › Memoria, grupo de la memoria de archivos.
