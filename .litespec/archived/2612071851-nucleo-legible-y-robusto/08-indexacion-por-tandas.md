# 08 · Indexación por tandas, si la medición lo justifica

**Resultado.** El pico de memoria de una indexación grande no depende del volumen total cambiado. **Condicionado:** se implementa solo si la medición de abajo muestra un pico que importa. Si no, el paso se cierra con la medición registrada y sin cambios de código.

**Punto de partida.** `index::update` ([write.rs:73](../../../crates/unicorn-core/src/index/write.rs)) procesa todos los cambios en paralelo y junta sus `Record` en un `Vec` antes de escribir. Cada `Record` de texto retiene texto, `outline`, `line_tokens` y `stems` ([write.rs:237](../../../crates/unicorn-core/src/index/write.rs)). El peor caso es la primera indexación.

**Medición (antes de decidir; pedir autorización si tarda más de ~1 minuto).** Primera indexación, con el índice borrado, de un proyecto grande que elija el usuario (por ejemplo este repo con `installer/frontend/node_modules` excluido o no, según las reglas del walk). Registrar el pico de memoria del proceso y el tiempo total. Umbral propuesto: un pico de más de ~500 MB, o más de 3× el pico de una tanda de 256 archivos, justifica el cambio.

**Decisiones (si se implementa).**
- `changes.chunks(N)`: en cada tanda, `par_iter` para leer y escritura secuencial, todo dentro de la misma transacción (la actualización sigue siendo atómica). N fijo (por ejemplo 256), constante con comentario del porqué; sin configuración.
- Los contadores `added`/`updated`/`unchanged` se acumulan igual que hoy.

**Tareas**

- [x] Medir y registrar el resultado en este paso.
- [-] (no aplica: bajo el umbral) Si supera el umbral: tandas en `update` y test de que un proyecto con más archivos que N queda completo.
- [x] Si no: anotar `Docs: none` con la cifra medida y cerrar.

**Comprobaciones.** Requeridas: tests de `index` pasan. Si se implementa, repetir la medición (pico y tiempo) y registrar las dos cifras.

**Medición (2026-12-07).** Primera indexación de este repositorio con el binario de debug y el índice en una carpeta temporal: 1044 archivos, pico de memoria 85 MB, 10,6 s (7,8 s de indexación). Muy por debajo del umbral: **sin cambios de código**. Límite: medido en un solo proyecto mediano; repetir en un monorepo grande si aparece un caso real.
Docs: none.
