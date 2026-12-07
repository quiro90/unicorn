# 01 · Abrir la copia correcta del Manager

**Resultado.** La pantalla inicial depende de cómo se abrió el programa. Un reemplazo ocurre una vez, por acción de la persona. Una instalación ya terminada se puede abrir aunque el primer intento de lanzamiento falle.

**Punto de partida.** En `installer/frontend/src/views/Wizard.svelte`, `finish()` relee el estado en el mismo proceso. Después de instalar desde Descargas, `installer/state.go:currentState` lo marca como `Foreign` y `App.svelte` elige `Update` antes que el asistente o el administrador. `ManagerService.Update` en `installer/service.go` ya combina `Reapply` y `env.launch`. Esa operación completa es incorrecta para un botón cuya única promesa es abrir.

| Situación | Pantalla y acción esperadas |
|---|---|
| Primera apertura, sin instalación | Asistente actual. **Instalar** ejecuta el plan elegido. |
| Primera instalación terminada desde una copia externa | **Abrir administrador** lanza la copia instalada. Al confirmar el lanzamiento, cierra la ventana de origen. |
| Ejecutable externo de la misma versión | **Reinstalar** reemplaza el CLI y el Manager con los del archivo local y abre el instalado. |
| Ejecutable externo de versión superior | **Actualizar** muestra el cambio de versión y, al pulsarlo, realiza el reemplazo y abre el instalado. |
| Ejecutable externo de versión inferior | Mostrar ambas versiones y «Ya tenés una versión más reciente instalada». El reemplazo queda bloqueado. |
| Ejecutable externo y versión instalada ilegible | Aviso de que no se pudo comprobar la versión. **Reinstalar** repara la instalación. |
| Inicio desde la propia copia instalada | Resumen y navegación normal. No se invoca la reinstalación. |

**Tareas**

- [x] Separar la apertura de la copia instalada del acto de reinstalar. Go resuelve el destino con `binDir` y `managerName` y lanza con `env.launch`. La ventana usa ese resultado para navegar o cerrar. Resolver el caso de estar ya en la ruta instalada sin lanzar otra instancia innecesaria. Si se sustituye una operación del servicio, actualizar sus llamadas y regenerar los bindings TS en este paso, retirando la operación sustituida.
- [x] En `installer/state.go`, representar los tres resultados de comparar la versión del ejecutable externo con la instalada. El booleano `Upgrade` actual agrupa versión igual y anterior. Reutilizar `compareVersions` y la convención vigente para builds de desarrollo. `views/Update.svelte` muestra ambas versiones y la acción de la tabla.
- [x] Hacer cumplir el bloqueo en el servicio Go antes de iniciar el reemplazo, incluida una invocación directa o un reintento. Si la versión instalada pasó a ser superior desde que se abrió la ventana, informar el bloqueo antes de detener el motor, copiar binarios o tocar datos.
- [x] Durante cada operación impedir la doble activación por teclado o clic. Si el lanzamiento falla después de copiar, la ventana queda abierta con **Volver a abrir el administrador**. Reintentar usa solo la apertura. Si la copia está bloqueada en Windows, conservar la instrucción de cerrar el Manager instalado y reintentar el reemplazo.
- [x] Actualizar el flujo en `.litespec/docs/instalador.md` y mantener equivalencia ES/EN.

**Comprobaciones requeridas.** Extender `TestCompareVersions` y `TestForeignManagerOnlyUpdatesAndCopiesBothBinaries` en `installer/service_test.go`. Verificar cada fila de la tabla con estado y servicio simulados. En el caso inferior, comprobar también que la llamada directa al servicio rechaza la operación y conserva binarios, configuración y claves. Cubrir doble clic, transición a `Foreign` tras el primer Apply y fallo de lanzamiento seguido de apertura exitosa con `env.launch`. En ventana de prueba aislada, comprobar que la copia abierta muestra Resumen.

**Ejecución.** Hecho el 2026-12-07. Pruebas cubiertas y pendientes en la verificación global de [spec.md](spec.md).
