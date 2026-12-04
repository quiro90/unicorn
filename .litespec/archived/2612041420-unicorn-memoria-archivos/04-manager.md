# 04 · Pestaña Memorias en el Manager

**Recorrido actual.** `installer/frontend/src/views/Memory.svelte` es la pestaña **Memorias**, hoy en gris ("En diseño"), con tres ideas: Explorar, Revisar y Controlar. El Manager lanza el binario con `exec.CommandContext` y oculta la ventana en Windows (`proc_windows.go`). `unicorn.toml` lo escribe Go (`unicorn_toml.go`).

- [x] Go (`installer/memory.go`): lanzar `unicorn memory explore` **desprendido** (`Start`, sin esperar), con ventana oculta en Windows; leer `explore.json` para el progreso; cancelar terminando el PID; llamar `memory status` y `memory forget`. Escribir `[memory] relations_mb` en `unicorn.toml`. El acceso a archivos y procesos se inyecta en `environment`, como el resto.
- [x] Al abrir el Manager con una exploración en curso, retomar su progreso. Cerrar el Manager no corta la exploración.
- [x] La pestaña **Memorias** existente pasa a tener dos subpestañas: **Relaciones de archivos** (activa) y **Sesiones** (en gris, "En diseño"). Se reemplazan las tres tarjetas de ideas por lo real.
  - **Relaciones de archivos, resumen:** siempre activa, sin interruptor; botón **Explorar relaciones** (también limpia los archivos que ya no existen) con progreso por fase (agentes, proyectos, Git, limpieza, guardado) y **Cancelar**; fecha de la última exploración; espacio usado contra el tope, con un control para el tope (300–1024 MB); lista de proyectos con archivos, relaciones y fecha, cada uno con **Excluir** y **Borrar**; botón **Vaciar memoria** con confirmación (`memory forget --all`); la memoria sigue activa y vuelve a aprender desde cero.
  - **Relaciones de archivos, Controlar:** elegir un proyecto, buscar por texto de la ruta (filtro mientras se escribe, con paginado para miles de registros), ver cada archivo con sus relaciones (archivo relacionado, puntaje, si viene de Git, de uso o de ambos, último uso). **Borrar un archivo** borra el archivo y todas sus relaciones; **borrar una relación** borra solo ese par. Con confirmación liviana (deshacer no hay). Lo borrado puede volver a aprenderse con uso o commits nuevos, nunca de lo ya explorado.
  - **Sesiones:** en gris, "En diseño".
- [x] Borrar o excluir durante una exploración: se pide cancelarla primero.
- [x] Textos en español e inglés con `app.t`, como el resto. Bindings TS regenerados y versionados.
- [x] Pruebas Go con un binario falso y `UNICORN_HOME` temporal: lanzar sin esperar, leer progreso, listar con filtro, borrar archivo y relación, cancelar, retomar al reabrir, vaciar, escribir `relations_mb` con valores válidos y rechazar los de fuera de rango. `npm run check` y `npm run build` en verde.

**Aceptación.** La interfaz responde durante toda la exploración y la retoma después de cerrarse y volver a abrirse.

**Verificación (2026-12-04).** `memory.go` y `memory_test.go` (estado, lanzar sin esperar y cancelar, sin exploración no termina nada, argumentos de listar y borrar, errores del binario, tope en rango conservando el resto de `unicorn.toml`); `startDetached` en `proc_windows.go` y `proc_unix.go`; bindings regenerados; `npm run check` y `npm run build` en verde. **Sin probar a mano** en la ventana.
