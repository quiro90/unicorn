# 02 · Configuración al actualizar o reinstalar

**Resultado.** Un reemplazo admitido por el paso 01 conserva las preferencias personalizadas que usan el formato vigente. Si un cambio de formato vuelve incompatible una configuración administrada, el instalador la recrea con los predeterminados del binario entrante y avisa cuál se restableció. Las claves API permanecen en el almacén seguro.

**Entrada.** `ManagerService.Reapply` reconstruye la selección de agentes, perfiles y proveedores. `installer/install.go:install` copia el CLI y aplica esa selección. Los puntos de lectura y escritura de preferencias son `installer/unicorn_toml.go`, `installer/advanced.go` e `installer/apis.go`. En `installer/keys.go`, omitir un proveedor del plan puede borrar su clave: al recrear preferencias hay que conservar la selección de proveedores configurados.

**Tareas**

- [x] Aplicar la regla después de admitir la versión local para actualización o reinstalación. Un cambio de número de versión por sí solo no restablece la configuración.
- [x] Leer la configuración con el contrato vigente. Si es válida, conservar sus personalizaciones. Si su formato cambió y resulta incompatible, recrear la configuración afectada con los predeterminados vigentes; alcanza con los mecanismos de lectura y validación de esta versión. No importar campos del formato descartado ni introducir esquemas históricos.
- [x] Acotar la escritura a la configuración afectada. Mantener las claves existentes en el almacén seguro y preservar los datos ajenos al restablecimiento. Si falla el acceso al archivo o la ejecución del validador, informar el error. Ese fallo no demuestra un cambio de formato.
- [x] Informar en ES/EN qué configuración se restableció, sin exponer secretos. Documentar el comportamiento en `.litespec/docs/instalador.md`.

**Comprobaciones requeridas.** Partir de `TestReapplyKeepsTheConfiguration`, `TestReapplyKeepsTheChosenModels` y los casos de `installer/advanced_test.go`. Usar un directorio temporal y un almacén seguro simulado.

| Entrada | Resultado observable |
|---|---|
| Misma versión y configuración vigente con un ajuste personalizado | Reinstala y conserva el ajuste y la clave API. |
| Versión superior que admite el formato existente | Actualiza y conserva los valores personalizados, incluido un modelo de API válido. |
| Formato de preferencias de API incompatible, clave guardada y otra configuración válida | Recrea las preferencias afectadas con los predeterminados entrantes, informa el restablecimiento y conserva la clave y la otra configuración. |
| Segundo intento con la configuración ya recreada | Lee el formato vigente y no vuelve a anunciar un restablecimiento. |
| Error de permisos durante la lectura | Informa el fallo y conserva los datos. |

**Ejecución.** Hecho el 2026-12-07. Pruebas cubiertas y pendientes en la verificación global de [spec.md](spec.md).
