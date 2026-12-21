# 05 · Nombrar las acciones que recargan información

**Resultado.** El usuario distingue entre releer los datos de una sección e instalar el software que trae otro ejecutable.

**Punto de partida.** `views/Stats.svelte`, `views/Memory.svelte` y la pestaña Programas de `views/Installed.svelte` usan «Actualizar» para llamar a `refresh`. La búsqueda de releases de Unicorn está simulada en `installer/design/unicorn-manager-v3.html`. El frontend Svelte ofrece el reemplazo local en `views/Update.svelte`.

**Tareas**

- [x] Cambiar a **Recargar datos** en Estadísticas y Memorias y a **Recargar lista** en Instalados › Programas. Ajustar la etiqueta en inglés al mismo significado. Mantener sus callbacks, ubicación y alcance.
- [x] Conservar **Revisar modelos** y las acciones explícitas de descarga de dependencias. Dejar la instalación de una versión de Unicorn en el recorrido del ejecutable externo (paso 01).
- [x] Revisar títulos, botones y ayudas del frontend ejecutable por si algún texto todavía sugiere buscar releases de Unicorn. Solo corregir los que describan estas mismas acciones. Actualizar las referencias de interfaz pertinentes en `.litespec/docs/instalador.md`.

**Comprobaciones requeridas.** En cada sección, activar la recarga y verificar con datos de prueba que se relee su origen y que la acción sigue en la misma pantalla. Verificar los nombres accesibles ES/EN. En Instalados, alternar Modelos y Programas y comprobar que cada pestaña ofrece su propia acción. Una recarga no debe invocar `Apply`, `Update` ni una búsqueda de versiones.

**Ejecución.** Hecho el 2026-12-07. Pruebas cubiertas y pendientes en la verificación global de [spec.md](spec.md).
