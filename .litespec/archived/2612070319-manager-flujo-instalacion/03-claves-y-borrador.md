# 03 · Guardar claves y conservar el borrador

**Resultado.** La persona puede cancelar, cambiar una credencial o editar una preferencia sabiendo qué se aplicará. Una revisión de modelos u otra operación independiente conserva una clave pendiente.

**Punto de partida.** `components/ProviderRows.svelte` usa el mismo formulario para credencial, modelo y URL. `resolveProviders` en `installer/providers.go` y `installKeys` en `installer/keys.go` ya conservan una clave almacenada cuando el proveedor sigue elegido y llega un valor vacío. Una deselección explícita sí quita la credencial al aplicar. En `lib/app.svelte.ts`, `run()` vacía todas las claves tras cualquier operación exitosa y `load()` sin conservación reconstruye el borrador. `lib/actions.ts` usa esas rutas tanto para aplicar como para mantenimiento.

| Acción del usuario | Resultado |
|---|---|
| Agregar o reemplazar solo la clave, campo vacío o con espacios | Aviso visible junto al campo, por ejemplo «Ingresá una clave o cancelá». El diálogo queda abierto y conserva lo anterior. |
| Cambiar modelo o URL con una clave ya almacenada o pendiente | Se acepta el cambio de preferencia. Dejar el campo vacío conserva la credencial. |
| Elegir reutilizar la clave de otro servicio de la misma cuenta | La interfaz identifica el servicio de origen y la elección. El vacío por sí solo no expresa esa intención al agregar un proveedor. |
| Introducir una clave válida | Se incorpora al borrador en memoria. El diálogo indica que queda pendiente hasta **Aplicar cambios** o **Instalar**, según la pantalla. |
| Cancelar la edición o volver a abrir un proveedor pendiente | Cancelar conserva el borrador anterior. Reabrir permite conservar la clave pendiente con el campo oculto y vacío. |
| Quitar el proveedor y aplicar | Se elimina mediante la acción explícita existente. Cerrar y descartar elimina únicamente los cambios pendientes. |

**Tareas**

- [x] Implementar los estados y mensajes de la tabla en el diálogo compartido, en ES/EN. Mantener el secreto oculto y el orden de prioridad de clave nueva, propia guardada y reutilización elegida. Evitar que un botón desactivado sea la única explicación.
- [x] Mostrar el estado **Cambios pendientes de aplicar** junto al botón existente de Agentes/Servicios API cuando corresponda. Conservar el guardado conjunto, la navegación entre secciones y el diálogo de cambios al cerrar.
- [x] Vincular la limpieza de claves a la aplicación de esas claves o al descarte explícito. Revisar las recargas de estado después de mantenimiento. Si se edita durante una operación independiente, conservar también esa edición. Si el almacén seguro rechaza la escritura, informar que la clave sigue pendiente en la sesión y permitir reintentar, sin anunciarla como guardada.
- [x] Expresar en el contrato vigente de aplicación cuándo conservar, reemplazar o reutilizar la credencial. Si cambia `ApplyRequest`, actualizar juntos el formulario, la aplicación de cambios, `Reapply`, los bindings y las pruebas. Comprobar que reinstalar conserva la clave. Usar el almacén seguro como única persistencia y dejar solo identificadores o nombres de servicio en mensajes, eventos y registros.
- [x] Documentar la diferencia entre editar el borrador y guardar en el almacén en `.litespec/docs/instalador.md`.

**Comprobaciones requeridas.** Probar la tabla, incluido un campo con espacios, con un proveedor nuevo y uno configurado. Regresión principal: agregar clave → cerrar el diálogo → Instalados → Revisar modelos → volver a Servicios API → aplicar. La clave llega al almacén de prueba una vez y el indicador de cambios pendientes desaparece tras el éxito. Repetir con cancelación, error de aplicación y fallo de escritura sobre una clave ya existente. Reusar `installer/keys_test.go` y `TestModifyKeepsStoredKeyAndDropsDeselected`; probar el borrador y la presentación en frontend. Usar credenciales ficticias y keyring simulado.

**Ejecución.** Hecho el 2026-12-07. Pruebas cubiertas y pendientes en la verificación global de [spec.md](spec.md).
