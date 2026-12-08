# Benchmark corto con y sin Unicorn

Estado: **implementing**. Explore confirmado el 2026-12-08. El usuario eligió comparar **el mismo agente y modelo** resolviendo las mismas pruebas, pidió trasladar el kit anterior y dejar especificado el recorrido completo. Apply autorizado el 2026-12-08 para los pasos 01–04, incluido el traslado del histórico versionado a `bench/archive/`, preservando clones, privados y cambios concurrentes. La repetición de la verificación offline se retoma tras la indicación de continuar. La ejecución real con crédito queda a cargo del usuario. Sin Archive de LiteSpec, commit ni push.

**Resultado esperado.** Desde la raíz del repo, la persona elige su agente y modelo. Un comando comprueba los requisitos, prepara los datos, lanza las dos variantes y entrega un informe por caso. Son siete consignas, una pasada por variante y catorce sesiones independientes. El modo normal conserva la instalación de Unicorn y la configuración personal. Se entrega un adaptador automático verificado para Codex CLI y un recorrido manual con idénticos datos y calificación para otros agentes que admitan aislamiento verificable.

**Continuidad.** `preserve` el contenido histórico y los archivos locales del usuario. `replace` la ubicación pública del kit anterior por `bench/archive/`. Compatibilidad requerida para la consulta de sus artefactos y la resolución de sus enlaces y datos, con cambio de rutas solicitado. `new` suite autónoma en `bench/general/`. Ninguna pregunta, respuesta, medición, caché ni dependencia ejecutable del kit anterior alimenta el nuevo.

| Paso | Depende de | Estado |
|---|---|---|
| [01 · Archivar el kit anterior](01-archivo.md) | — | pending |
| [02 · Preparar los siete casos](02-escenarios.md) | — | pending |
| [03 · Ejecutar ambas variantes](03-corridas.md) | 02 | pending |
| [04 · Calificar y entregar el recorrido](04-informe.md) | 01, 02, 03 | pending |

**Aceptación global.** En una instalación que ya usa Unicorn, el preflight demuestra el aislamiento de ambos perfiles antes de gastar una consulta de evaluación. Una corrida completa produce siete pares emparejados por identificador, evidencia y estado de cada intento. Se puede distinguir un fallo de infraestructura de una respuesta incorrecta y reconocer cuándo la API configurada aportó la respuesta. El chequeo corto, offline y con agente simulado recorre el mismo punto de entrada. Una medición real consume tiempo y puede consumir crédito del agente y del proveedor web: se solicita antes de correrla. Los comandos y los resultados de verificación quedan en sus pasos.
