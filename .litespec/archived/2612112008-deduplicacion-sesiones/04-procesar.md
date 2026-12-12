# 04 · Revisar y combinar desde la tarjeta «Procesar»

**Resultado.** La persona puede analizar, inspeccionar y decidir qué combinar sin salir de Memoria de sesiones. Requiere las dos operaciones de 03: un análisis de solo lectura con grupos comprobados y posibles identificados por huella, y una combinación atómica de las huellas elegidas.

## Tareas

- [x] Conectar el servicio Go en `installer/sessions_topics.go` con `memoryJSON` y regenerar los bindings de Wails. En `installer/frontend/src/views/Sessions.svelte`, reutilizar la tarjeta «Procesar», sus estilos, traducciones ES/EN, diálogos y sondeo. Una sola selección y una única acción de aplicar, compartidas por la tarjeta y la ventana.
- [x] En reposo mostrar «Analizar duplicados» junto a «Procesar ahora». Mientras analiza, cambiar su texto a «Analizando…» y bloquear ambos botones, con la ventana interactiva. El análisis es estado local de la vista: no figura en `status.running` ni ofrece «Cancelar». Durante una corrida normal, deshabilitar el análisis y conservar «Cancelar».
- [x] Al terminar, mostrar bajo los botones un resumen compacto con notas analizadas, líneas repetidas y grupos por categoría. Con resultados, sustituir la acción de análisis por «Aplicar combinación». Abrir los detalles al pulsar el resumen o «Ver detalles». Con cero, informarlo y permitir otro análisis. Distinguir una base sin notas de un error de lectura.
- [x] Usar el patrón de `components/Modal.svelte` y `SessionsTopic.svelte` para los detalles. Separar «Comprobados» y «Posibles», agrupar por proyecto y tema, y desplegar cada copia con origen, fecha o «Sin fecha», motivo y resultado. Explicar que un posible puede ser un hecho que ocurrió dos veces y que combinarlo conserva sus fechas. Comprobados marcados y posibles desmarcados al inicio. Conservar la selección al cerrar y reabrir la ventana. Al salir de la vista, la propuesta se descarta.
- [x] Sin selección, desactivar «Aplicar combinación». Solo un clic explícito en ese botón escribe. Bloquear repeticiones al aplicar. Al terminar, actualizar totales y temas, descartar la propuesta y permitir otro análisis. Si falla o caducó, explicar el motivo y recuperar los controles. Permitir analizar de nuevo sin aplicar. Si empieza una corrida, deshabilitar la aplicación; al terminar, exigir otro análisis.
- [x] Mantener resumen y acciones dentro de la tarjeta, con salto de línea si hace falta. Documentar el flujo en `.litespec/docs/instalador.md` y enlazar las reglas de memoria.

## Verificación requerida

- [x] Extender `installer/memory_test.go` con CLI simulada: selección, respuesta, errores y reintentos. Probar la interfaz con análisis lento, cero, solo posibles, varios grupos, ninguno marcado, propuesta caducada y corrida simultánea. Una respuesta tardía no restaura un resumen obsoleto. Tarjeta y ventana envían las mismas huellas una sola vez. Abrir detalles nunca aplica.
- [x] Revisar el flujo en el Manager compilado. Lo hizo el usuario el 2026-12-12 y lo aceptó («parece andar todo OK»).
- [x] Ejecutar las verificaciones de frontend y Go de [AGENTS.md](../../../AGENTS.md) en un entorno aislado con dependencias disponibles o autorizadas.

**Evidencia.** `installer/memory_test.go` y `installer/frontend/tests/duplicates.test.mjs`. La vista se abrió en un navegador con el servicio simulado: estados, selección, fallo, corrida, español e inglés, tema oscuro y 600×400.

**Excluido del cierre.** La aceptación del usuario fue general. No hay registro por separado de teclado, lector de pantalla ni escala del sistema.
