# 05 · Desinstalar sabiendo qué se borra

**Resultado.** Antes de confirmar, el diálogo muestra qué se quita de cada agente, qué claves, la tarea programada y qué datos de `~/.unicorn` se pierden con su tamaño. La desinstalación termina primero los procesos de Unicorn que siguen corriendo, para que la carpeta se pueda borrar.

**Punto de partida.**
- El diálogo ([Settings.svelte:66](../../../installer/frontend/src/views/Settings.svelte)) nombra categorías genéricas; no menciona notas de sesiones, memoria de archivos, Gemma, `llama-server` propios ni la tarea programada.
- Go ya arma la lista (`detect` + `describe`, [uninstall.go:22, 65](../../../installer/uninstall.go)) pero la escribe en el registro después de confirmar ([uninstall.go:97](../../../installer/uninstall.go)).
- `uninstall` detiene solo el daemon. Una exploración (`unicorn memory explore`, desprendida) o una corrida de sesiones con su `llama-server` siguen vivas; en Windows bloquean el borrado de `~/.unicorn`. El CLI ya conoce sus PID (`explore::running`, `sessions_run::running` en `crates/unicorn-cli/src/memory.rs:235, 270`).
- `found.any()` es falso si solo queda `~/.unicorn` sin `bin/` (por ejemplo, modelos o notas sueltas): dice «nada para desinstalar» y no borra la carpeta.

**Tareas**

- [x] `UninstallPreview()` en el servicio: reutiliza `detect` y devuelve una estructura (no texto) con integraciones (cliente, tipo, ruta), claves (ids del almacén), acceso directo, PATH, tarea programada (si existe) y datos de `<home>` agrupados con tamaño: notas de sesiones (`sessions.db`), memoria de archivos, modelos Blink, Gemma, `llama/` propios, el resto. `describe` desaparece; el registro de la operación usa la misma estructura.
- [x] El diálogo de desinstalación pide la vista previa al abrirse y la muestra (lista agrupada, tamaños con `fmt.mb`, «No se puede deshacer»). Un `llama-server` externo se menciona como «no se toca».
- [x] Antes de borrar `<home>`: terminar la exploración y la corrida de sesiones en curso (PID de `memory status`/`sessions-status`) con el `llama-server` que lanzó la corrida (`killTree`: árbol en Windows, grupo de procesos en Unix). Explorar primero cómo exponer sus PID al Manager (el estado JSON de `unicorn memory status`/`sessions-status` o una orden `unicorn memory stop`); preferir una orden del CLI que termine lo suyo, para que el Manager no conozca archivos de bloqueo. Si hace falta tocar Rust, con su test.
- [x] `found.any()` cuenta también `<home>` existente.
- [x] Docs: `instalador.md` §Desinstalación y, si cambia el CLI, `cli.md`/`memoria.md`.

**Comprobaciones.** Test Go: la vista previa lista skill, hook, clave, acceso directo y los grupos de datos con tamaños de archivos de prueba; con solo `<home>` sin `bin/`, la desinstalación lo borra; con un proceso simulado registrado, se pide terminarlo antes de `removeHome` (entorno inyectado). En ventana real (Windows): desinstalar con una exploración corriendo.
