# 04 · Mostrar qué terminó y cómo continuar

**Resultado.** El título, la barra, el motivo y el botón describen el mismo estado. La persona entiende si debe revisar lo que eligió, reintentar un reemplazo o abrir un programa ya instalado.

**Punto de partida.** En `views/Wizard.svelte`, un error combina «Algo falló» con «Preparando tu unicornio…». En `components/OperationLog.svelte` toda operación detenida recibe 100 % visual y accesible. El botón «Volver a intentar» del asistente vuelve al resumen y espera un clic posterior en Instalar. El paso 01 aporta una acción de apertura independiente.

| Estado | Presentación y acción |
|---|---|
| Instalación en curso | Título de actividad. Avance indeterminado durante etapas sin medición y porcentaje identificado con la descarga que se está midiendo. |
| Primera instalación interrumpida | «La instalación se interrumpió» y el motivo disponible. **Volver al resumen** recupera las elecciones para revisar. Solo **Instalar** reanuda con un nuevo intento. |
| Reemplazo interrumpido | Mensaje que identifica el reemplazo y la causa. **Reintentar la instalación** ejecuta el reemplazo. |
| Copia instalada, fallo al abrir | Indicar que ya está instalada y que falló la apertura. **Volver a abrir el administrador** usa el resultado del paso 01. |
| Éxito | Indicador completo y texto de finalización. Las advertencias de una etapa siguen disponibles. |

**Tareas**

- [x] Derivar título, progreso y acciones del resultado real en el asistente y el flujo de reemplazo. Mantener los detalles útiles del error cerca de su acción de recuperación y el registro técnico consultable.
- [x] Ajustar la barra compartida en `OperationLog.svelte`. Una descarga individual que llegó al 100 % y después falló en validación no equivale a una instalación completa. En estado interrumpido usar una presentación de error, sin forzar la barra al 100 % ni anunciarlo a lectores de pantalla.
- [x] Comprobar teclado, foco y bloqueo de doble activación al pasar de resultado a resumen y al reintentar. Mantener mensajes equivalentes en español e inglés y las operaciones en tarjeta y modal que comparten el registro.
- [x] Documentar los resultados y botones de recuperación en `.litespec/docs/instalador.md`.

**Comprobaciones requeridas.** Simular fallo antes del primer evento de avance, fallo a mitad de descarga y fallo posterior al último byte. En cada caso verificar texto, acción y atributos accesibles del indicador. Volver al resumen debe conservar las elecciones y no invocar Apply. Contrastar con éxito y con fallo exclusivo de apertura. Revisar también una operación exitosa y una fallida del administrador que usen el registro compartido.

**Ejecución.** Hecho el 2026-12-07. Pruebas cubiertas y pendientes en la verificación global de [spec.md](spec.md).
