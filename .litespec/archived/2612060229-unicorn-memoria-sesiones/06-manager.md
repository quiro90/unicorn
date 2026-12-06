# 06 · Manager: activar, `llama-server`, modelos y programación

**Recorrido actual.** La pestaña **Memorias** tiene la subpestaña **Sesiones**. `models.go` descarga los Blink desde un catálogo embebido (`installer/models.json`) con revisión fija, tamaño y sha256, a `<archivo>.part` y renombra si coincide. El Manager no abre bases: usa `unicorn memory …` con salida JSON.

## Activar (en Memorias → Sesiones)

1. [x] **`llama-server`:** se busca uno instalado (`<home>/llama/*`, PATH, enlaces de winget, Homebrew) y se lee su build con `--version`; uno más viejo que el catálogo se marca. Si no hay o se prefiere, se **propone la build** del catálogo (`installer/llama.json`, `b12999`) con su tamaño, y se puede elegir un archivo a mano en Avanzado.
   - Detección: sistema y arquitectura; en Windows y Linux, cargador Vulkan presente → build Vulkan (NVIDIA, AMD e Intel), si no → CPU (elige sola AVX2/AVX-512 al arrancar); macOS Apple Silicon → Metal; macOS Intel → CPU.
   - Descarga verificada (tamaño y sha256) desde los releases de `ggml-org/llama.cpp` a `~/.unicorn/llama/<vulkan|cpu|metal>/`.
   - CUDA: **descartado por ahora** (2026-12-05, a pedido del usuario): Vulkan ya cubre NVIDIA y CUDA pesa 230–600 MB más.
2. [x] **Modelo:** Gemma 4 E4B Q5_K_M desde el catálogo (Hugging Face, revisión fija, sha256) a `~/.unicorn/models/gemma-4-e4b/`, con el tamaño a la vista antes de confirmar.
   - MLX con `mlx-lm`: **descartado por ahora** (2026-12-05): macOS ya usa la build Metal.
3. [x] **Calibración al activar** (y con «calibrar de nuevo»): `unicorn memory sessions-calibrate` prueba con `llama-server` y una entrada del tamaño de un bloque, de la más rápida a la más segura: `-ngl 99 -ub 256|128|64 -fa off` → CPU, siempre `-np 1`. Elige la más rápida que termina (un proceso caído o un error descarta esa configuración) y la guarda en `[sessions] args`; las pruebas, en `memory/sessions-setup.json`. Sin `llama-fit-params`: la escalera ya encuentra lo que entra.
   - [x] **En uso** (`run.rs process/step_down`, `calibrate::below`): si un bloque falla y el servidor se cayó (proceso terminado; sin proceso propio, `/health` no contesta), baja al siguiente escalón que levante, lo guarda en `[sessions] args` (`config::save_sessions_args`), lo anota en el estado `stepped_down` y en `Summary.stepped_down`, y reintenta el bloque. Flags a mano o el último escalón: no baja; el bloque cuenta como fallido y el resto espera a la próxima corrida.
     Evidencia: `cargo test -p unicorn-core --lib -- sessions::run sessions::calibrate config::` (21 ok; servidor falso en 127.0.0.1).
4. [x] **Personalizar:** en Avanzado se cambian el `llama-server` y los flags (texto separado por espacios), se vuelve a lo calibrado o se calibra de nuevo.
5. [x] **Programación:** tarea de usuario que lanza `unicorn memory sessions` cada N minutos (15 por defecto; 5, 15, 30 o 60): `schtasks` en Windows (vía `unicorn-manager.exe --sessions`, sin ventana de consola), temporizador de systemd de usuario en Linux (también 5 min después de arrancar), LaunchAgent en macOS (también al iniciar sesión). Se quita al desactivar y al desinstalar.

## Verificación y desactivación automática

- [x] Al abrir la subpestaña, si estaba activada y falta `llama-server` o el modelo, la memoria queda **desactivada** con el motivo visible, los datos intactos y la tarea quitada; activar de nuevo vuelve a descargar lo que falta.

## Subpestaña Sesiones

- [x] Estado: activada o no (y por qué), `llama-server`, modelo y flags en uso, última corrida (bloques, notas, pendientes, fallidos), temas y notas guardados, tamaño contra tope.
- [x] Acciones: procesar ahora, cancelar, intervalo, tope (300–3072 MB, 500 por defecto), excluir proyecto, borrar (nota, tema, proyecto, todo).
- [x] Explorar: proyectos → temas (búsqueda por título o tag, páginas de 25) → notas con fecha, agente y sesión, líneas reemplazadas tachadas y fragmentos sin respaldo.

## Desinstalar

- [x] Quitar la tarea programada. `~/.unicorn` se borra entero (con `llama/`, el modelo y `sessions.db`); un `llama-server` que ya estaba en el equipo nunca se borra.

## Pruebas

Go con `environment` inyectado: detección de `llama-server` existente y versión vieja; calibración con un `llama-server` falso que se cae con ciertas configuraciones (elige la siguiente y la guarda); elección de build por sistema y GPU simulados; descarga con sha256 contra un servidor en `127.0.0.1`; desactivación automática con faltantes sin borrar datos; alta y baja de la tarea programada (comando generado, sin tocar el sistema real). Frontend: `npm run check` y `npm run build`.

Docs: instalador — CUDA y MLX descartados por ahora; la corrida baja un escalón si `llama-server` se cae. memoria — escalón en uso guardado en `[sessions] args` y estado `stepped_down`.

**Aceptación.** En una PC sin nada, activar la memoria propone una build y un modelo con su tamaño, los descarga verificados y deja la tarea programada. Borrar el modelo a mano hace que la memoria se desactive sola y el Manager ofrezca bajarlo de nuevo.
