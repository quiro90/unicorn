# 04 · Presupuestar la condición junto con el ejemplo

**Hallazgo.** `distill/mod.rs::select` gasta el presupuesto en bloques y `with_context` busca dependencias con lo sobrante. `context.rs::needs` mezcla antecedente, presentación del código y definición de sigla. `render` agrega ruta y ancla después del cálculo de costo. La selección debe saber qué dependencias afectan el sentido y cuánto cuesta mostrarlas de verdad.

- [ ] Distinguir en las reglas existentes dependencia directa (oración previa para anáfora o introducción del código de la misma sección) y auxiliar (definición de sigla). Evitar ampliar listas lingüísticas en este paso. Con ventanas del paso 03, comprobar origen y contigüidad en el documento antes de usar una oración como antecedente.
- [ ] Al considerar un bloque en el orden vigente, estimar el costo incremental del bloque y su dependencia directa, con ruta de sección, ancla, saltos de línea y marcas que realmente aparecerán en el contenido. Reutilizar la contabilidad para decidir y renderizar; conservar el pie web separado. Si la dependencia ya está visible, cobrarla una vez. Si el paquete no cabe, probar el siguiente bloque independiente. Mantener tablas y código íntegros. Añadir definiciones auxiliares únicamente con el espacio sobrante. Sin reserva porcentual fija.
- [ ] Preservar orden original, texto literal y anclas al reunir la selección. Calcular `answered` a partir de evidencia efectivamente elegida por relevancia; agregar contexto auxiliar no demuestra por sí mismo que se respondió. Conservar el resumen estructural cuando no haya candidatos útiles y verificar que ese fallback no reintroduzca el ejemplo sin condición como respuesta válida.
- [ ] Caso: párrafo con condición «Only enable retries for idempotent requests.» seguido de código y un bloque competidor independiente. A un presupuesto que admite condición + código, pedir ambos una sola vez y en orden, incluso si para ello sale el competidor. A uno que solo admite código, exigir que no se entregue como ejemplo aislado. Repetir con párrafo anafórico, sigla opcional, dependencia ya seleccionada, encabezado largo y dos secciones contiguas con nombres distintos. Verificar caracteres/tokens del contenido final con rutas reales.
- [ ] Actualizar `.litespec/docs/fuentes.md` con prioridad de las dependencias y qué sucede si el par no cabe.

- [ ] Control de integración: código precedido por un párrafo japonés o chino con varias cláusulas separadas por `。`. Con el segmentador vigente, la dependencia directa puede ser el párrafo entero. Cobrar ese texto real y probar ambos lados del límite. Usar la regla estructural que presenta código sin suponer que la lista de anáforas reconoce el idioma.

**Aceptación.** En el fixture se ve el par completo o se omite el ejemplo. Ninguna condición se toma de otra sección. El texto de contexto no desplaza evidencia mediante un cobro doble.

**Verificación pendiente.** Registrar pruebas de límites, deduplicación y comparación contra 00.
