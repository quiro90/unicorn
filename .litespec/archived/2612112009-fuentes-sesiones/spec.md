# Ocho fuentes adicionales para la memoria de sesiones

Estado `done` · Explore confirmado · Archivada el 12 de diciembre de 2026, sin Devin Local

## Acuerdo y alcance

Incorporar los siete clientes restantes del Manager (Pi, Cline, Hermes Agent, DAEX, Devin Local, OpenClaw y Zed), Copilot Chat de VS Code además de Copilot CLI y el almacén adicional de Cursor. El alcance confirmado se limita a memoria de sesiones. Quedan fuera la memoria de archivos, la captura de herramientas, nuevas integraciones del Manager, la importación remota y los formatos obsoletos.

**Dependencia aprobada.** `ruzstd` 0.9.1 o posterior para leer Zed, con los motivos en [06](06-zed.md). Descarga autorizada por el usuario. También la usa OpenClaw, que comprime sus eventos largos.

**Exclusión.** Devin Local (07) queda fuera de este cambio: no hay una muestra que pruebe cómo guarda el cliente que integra el Manager. No se implementó; sigue en los [pendientes](../../docs/index.md#pendientes-abiertos) y necesita un spec nuevo.

**Autorización.** Implementación autorizada por el usuario. Archivo autorizado por el usuario el 12 de diciembre de 2026, después de probar la versión compilada.

## Continuidad

`extend` · `required` para las funciones vigentes de los diez lectores, perfiles, exclusiones, avance incremental, consultas y procedencia en el **esquema nuevo** de sesiones. `new` · `not-applicable` para las nueve fuentes. Solo formatos activos. Sin lectores antiguos, versiones paralelas, conversiones, migraciones ni escrituras en los clientes.

## Punto de partida

`installer/clients.go` integra 17 clientes. `crates/unicorn-core/src/memory/history.rs` separa `discover` de `discover_for_files`. En `memory/sessions/`, `transcript.rs` y `agents.rs` filtran mensajes y `opencode.rs` ejemplifica una sesión virtual de SQLite, con casos especiales en `transcript::read`, `stamp` y `head_hash`. Extender la prueba `discover_finds_every_agent_and_only_their_histories`. Las rutas y formatos provienen de documentación pública y son hipótesis hasta verificarlos por versión.

## Aceptación global

Cada fuente habilitada entrega aportes recuperables con su proyecto y procedencia. Una segunda pasada sin cambios no repite notas. Dos agentes que continúan trabajos distintos conservan ambos aportes. Una copia con identidad demostrable cuenta una vez. Ningún chat de proyecto incierto se atribuye por proximidad. La exploración de archivos mantiene su cobertura. Una fuente bloqueada figura como pendiente en la documentación, nunca como cubierta.

## Contrato común

Requiere los pasos 01 y 02 de la [deduplicación de sesiones](../2612112008-deduplicacion-sesiones/spec.md) y su [contrato de arquitectura](../2612112008-deduplicacion-sesiones/spec.md#arquitectura-y-calidad). Ese trabajo aporta identidad por mensaje antes de extraer, marca de relectura, proyecto por intercambio, fecha conocida del bloque y procedencias. Rutas relativas a `crates/unicorn-core/src/memory/`.

- Cada lector resuelve descubrimiento, formato y avance propios. Entrega texto, rol, proyecto, fecha, sesión original, ID de mensaje cuando exista y vínculo con otra sesión cuando el cliente lo registre. Sin condiciones por agente en deduplicación, extracción, consulta o interfaz.
- Reutilizar apertura SQLite, filtros, censura, fechas y avance. No copiar el lector de OpenCode ni crear una jerarquía por proveedor.
- Leer solo almacenes locales reconocidos, en solo lectura y con límites de recursos. Respetar raíces configuradas, perfiles, privacidad y exclusiones.
- Para la extracción, solo texto visible del usuario y del asistente. Excluir instrucciones inyectadas, razonamiento, herramientas, resúmenes de compactación, subagentes y secretos. El contenido externo se trata como datos.
- Registrar avance tras guardar. Una lectura parcial o una base ocupada no marcan como procesado lo que no se leyó. Una fuente ausente, ilegible o de versión desconocida no impide procesar las demás.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Pi y Cline](01-pi-cline.md) | Deduplicación 01 y 02 | done |
| 02 | [Hermes Agent y OpenClaw](02-hermes-openclaw.md) | 01 | done |
| 03 | [Copilot Chat de VS Code](03-vscode.md) | 01 | done |
| 04 | [Almacén adicional de Cursor](04-cursor.md) | 02 | done |
| 05 | [DAEX](05-daex.md) | 01 | done |
| 06 | [Zed](06-zed.md) | 02 | done |
| 07 | [Devin Local](07-devin.md) | 02 y muestra verificable | excluido |

## Matriz de verificación por fuente

Con directorios temporales, `UNICORN_HOME` aislado y datos sintéticos, comprobar:

- descubrimiento, proyecto correcto, texto filtrado, sesión e identidad de origen;
- primera ingesta, segunda pasada sin cambios y turno adicional recuperado una vez;
- proyecto excluido, directorio ambiguo, mensaje sin fecha y cambio de proyecto dentro de la sesión;
- fuente dañada junto a otra válida, reanudación tras fallo y ausencia de escrituras en el cliente;
- igual resultado con cualquier orden de descubrimiento;
- consulta final con `recall`.

Reutilizar la infraestructura de `sessions/opencode.rs::root_sessions_are_read_from_the_last_seq` y `sessions/run/tests.rs`, con ejemplos propios de cada formato.

Antes de cerrar, ejecutar las verificaciones Rust de [AGENTS.md](../../../AGENTS.md), comprobar rutas de Windows, Linux y macOS y probar juntos los diez lectores actuales y los nuevos. Confirmar que la exploración histórica de archivos sigue limitada a Claude Code y Codex. Registrar por fuente versión, plataforma y si la evidencia es sintética o real. Actualizar el inventario de `.litespec/docs/estado.md` y la cobertura de `.litespec/docs/index.md`. No descargar dependencias ni consultar chats personales sin autorización.

**Resultado** (12 de diciembre de 2026, Windows). `cargo fmt`, `cargo clippy -D warnings` y `cargo test --workspace` pasan, con los diez lectores anteriores y los nuevos. Toda la evidencia de las fuentes nuevas es sintética. La exploración de archivos sigue limitada a Claude Code y Codex.

**Organización del código** (12 de diciembre de 2026, pedida por el usuario). `sessions/transcript.rs` quedó con los mensajes y su limpieza; `sessions/readers/` ubica y lee todos los clientes, también los diez anteriores; `history.rs`, con lo común y la memoria de archivos. Elegir lector nombra todos los agentes: uno nuevo sin lector no compila. Reemplaza la ubicación de archivos que describen los pasos.

**Prueba del usuario** (12 de diciembre de 2026). Compiló la versión nueva y la encontró funcionando. No se registró con qué clientes.

**Documentación.** `memoria.md` (agentes, identidad, límites, pendientes), `estado.md` (inventario), `index.md` (cobertura y pendientes), `benchmarks.md` (diagnóstico) y los README.

Pendiente de medir: cobertura con sesiones reales, atribuciones incorrectas, omisiones, duplicados, duración y memoria de una pasada con y sin cambios, y tamaño que suma `ruzstd`. Pendiente de verificar: Linux y macOS.
