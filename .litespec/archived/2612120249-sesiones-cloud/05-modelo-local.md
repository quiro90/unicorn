# 05 · Modelo local recomendado según el equipo

**Resultado.** Al activar la memoria, el Manager ofrece Gemma 4 E4B y 12B, marca el adecuado para el equipo, explica por qué y deja elegir cualquiera.

## Contexto

`installer/llama.json` tiene un solo `model`; `sessions.go` y la vista Instalados usan `catalog.Model`. La build fijada es `b12999`. La calibración ya mide lectura y escritura por segundo.

**Modelos**

| | E4B (predeterminado) | 12B (opcional) |
|---|---|---|
| Archivo | `gemma-4-E4B-it-Q5_K_M.gguf`, el actual | `gemma-4-12b-it-qat-q4_0.gguf` |
| Repositorio | `unsloth/gemma-4-E4B-it-GGUF` | `google/gemma-4-12B-it-qat-q4_0-gguf` |
| Revisión | la actual | `29d097773436b69ff9feafd636ab4cf873786537` |
| Tamaño | 5.481.798.784 bytes | 6.975.879.296 bytes |
| sha256 | el actual | `93567e57a8fe10b23569b9d9ec38cd005deedf71e29477c421a4b83f418a538b` |
| Memoria en uso | 7,4–8,2 GB medidos | 9–10 GB **estimados** |

Para el 12B se elige la versión de Google entrenada para cuantización: pesa menos que Q5_K_M (8,41 GB). Ambos son Apache 2.0. Sin medir con nuestro prompt.

## Detección

**El problema.** `llama-server --list-devices` informa 20.292 MiB para la Iris Xe de referencia, porque cuenta RAM compartida. Decidir con ese número recomendaría el 12B a una PC que no puede usarlo bien. Hay que medir memoria **dedicada**.

Archivo nuevo `installer/hardware.go`, con lecturas por sistema inyectables como `llamaSystem`:

| Sistema | Fuente de memoria dedicada |
|---|---|
| Windows | Registro, clase de adaptadores de video: `HardwareInformation.qwMemorySize` (`golang.org/x/sys` ya es dependencia). `AdapterRAM` de WMI no sirve: tiene un tope de 4 GB |
| Windows y Linux con NVIDIA | `nvidia-smi --query-gpu=memory.total`, si está instalado |
| Linux con AMD | `/sys/class/drm/card*/device/mem_info_vram_total` |
| macOS con Apple Silicon | `hw.memsize`: memoria unificada |

Comprobado en la PC de referencia: la Iris Xe no tiene `qwMemorySize` y no hay `nvidia-smi`. Queda como «sin GPU dedicada».

**Regla**, función pura:

- **12B** si la build usa GPU y hay **12 GB o más dedicados en una misma GPU** y 16 GB o más de RAM; o si es Apple Silicon con 24 GB o más.
- **E4B** en cualquier otro caso: GPU integrada, menos memoria, dato ausente, ilegible o contradictorio, error o tiempo agotado (3 s por consulta).

No se suma la memoria de varias GPU. Un adaptador del registro que ya no está presente no cuenta: se cruza con los dispositivos activos del sistema. Los umbrales tienen margen sobre los 9–10 GB estimados y se revisan al medir.

**Segunda comprobación, con datos reales.** Tras calibrar, se calcula el tiempo por bloque con la fórmula de `calibrate.rs::choose` (450 tokens escritos, 6.000 leídos). Si el 12B supera 5 minutos por bloque, se avisa el tiempo y se ofrece E4B. No cambia solo: la decisión es de la persona.

## Interfaz

Paso «Modelo» de `Sessions.svelte`, con dos opciones como las del motor:

- «Recomendado para este equipo» en una sola, ya marcada, con el motivo: «Sin GPU dedicada detectada», «GPU con 16 GB».
- Tamaño de descarga, memoria aproximada y si ya está descargado.
- En el 12B, siempre: «Mejor calidad esperada. Usa más memoria y puede tardar mucho más». Si no es el recomendado, se agrega el motivo, sin bloquear.
- Con la memoria activa, se puede cambiar de modelo. Confirma la descarga, calibra y recién entonces reemplaza el anterior. Si falla la descarga o la calibración, sigue el anterior.
- El archivo viejo se conserva; se borra desde Instalados.

## Tareas

- [x] `llama.json` con `models`; adaptar `SessionsPlan`, `SessionsEnable`, Instalados, borrado y desinstalación. El modelo activo se reconoce por la ruta de `[sessions] model`.
- [x] `hardware.go` y la regla, con pruebas por sistema a partir de textos de ejemplo.
- [x] Interfaz, cambio de modelo y aviso tras calibrar. El nombre del modelo deja de estar fijo en los textos.
- [ ] Nota sobre RAM: `no_resources` ya usa el tamaño del archivo más 1 GB. Comprobar si alcanza para el 12B.
- [ ] **Antes de publicar el 12B:** confirmar que `b12999` lo carga y medir memoria y velocidad. Requiere autorizar la descarga de 6,98 GB. Si la build no lo soporta, frenar y consultar el cambio de versión.
- [x] Documentar en `memoria.md`, `instalador.md` y los README.

## Aceptación

| Equipo simulado | Recomienda |
|---|---|
| Iris Xe, 40 GB, dispositivo Vulkan de 20 GB | E4B |
| RTX de 12 GB, 32 GB de RAM | 12B |
| RTX de 8 GB, 32 GB | E4B |
| Dos GPU de 8 GB | E4B |
| GPU de 24 GB en un equipo con build de CPU | E4B |
| Apple Silicon de 16 GB / 32 GB | E4B / 12B |
| Lectura fallida, vacía o imposible | E4B |

- En los siete casos se puede elegir el otro modelo.
- Cambiar a 12B con una descarga interrumpida deja E4B funcionando.
- Borrar el modelo inactivo no desactiva la memoria; borrar el activo, sí (como hoy).
- Reinstalar conserva el modelo elegido.

## Resultado

Estado `done` (12 de diciembre de 2026), con el 12B sin probar: no se autorizó la descarga.

- La interfaz pública de Hugging Face informa la arquitectura `gemma4` para el 12B, la misma de E4B, y las bibliotecas de `b12999` la incluyen. No reemplaza la prueba.
- En la PC de referencia se detectan 40 GB de RAM y ninguna GPU dedicada: recomienda E4B.
- Los cortes dejan pasar lo que los equipos informan de menos: 11,5 GB para una GPU de 12 y 15 GB para 16 de RAM.
