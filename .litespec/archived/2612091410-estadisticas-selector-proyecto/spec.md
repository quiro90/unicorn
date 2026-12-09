# Estadísticas: selector de proyecto a todo el ancho y con búsqueda aproximada

Estado del cambio: **done** (2026-12-09).

## Pedido y acuerdo (Explore confirmado, 2026-12-09)

Pedido: en Estadísticas, con una ruta de proyecto larga el selector se sale de la pantalla, deja **Recargar datos** fuera de vista y rompe la página (captura del usuario: scroll horizontal y título cortado). El usuario quiere ordenar la cabecera y poder buscar proyectos escribiendo.

Acordado con el usuario:

- **Cabecera:** «Actividad local», «Estadísticas» y su texto a la izquierda; **Recargar datos** a la derecha, a la altura del título. Debajo del texto, el selector de proyecto en su propia fila, **siempre al 100 % del ancho** y sin salirse.
- **Cerrado:** muestra lo elegido; por defecto «Todos los proyectos», como hoy.
- **Abierto:** se escribe en el mismo campo del selector, que pasa a decir «Escribí para filtrar» (placeholder) en lugar del texto elegido. La lista se despliega debajo del campo.
- **Lista:** «Todos los proyectos» siempre primero, también al filtrar; después los proyectos en el orden de hoy (`stats.projects`). Al escribir se ven solo los que coinciden.
- **Filtro aproximado** (no exacto) sobre la ruta: partes de la ruta o palabras clave sin escribirlas completas. Primero los que contienen lo escrito tal cual, después los que coinciden solo de forma aproximada; dentro de cada grupo, el orden de hoy.
- **Rutas largas:** se ven bien y no rompen nada. Cada opción muestra la carpeta del proyecto destacada y la ruta completa más tenue debajo, cortada con «…» si no entra (la ruta entera en el `title`).
- Calidad (preferencia del usuario): estética igual a lo existente, sin duplicar código, una responsabilidad por pieza.

Interpretación registrada: «al escribir desaparece "Todos los proyectos"» se refiere al **texto del campo** (lo reemplaza el placeholder al abrir), no a la opción de la lista, que el usuario pidió que siga primera siempre.

Autorizaciones: implementación autorizada el 2026-12-09 («Sí, implementá»). Archivo autorizado el 2026-12-09 («ok archiva el spec»).

## Hallazgos verificados

- `views/Stats.svelte`: el `<select class="inline">` y el botón están en el `action` de `Heading` (`views/Heading.svelte`, `.heading` es flex con `justify-content: space-between` y sin `min-width: 0`). Un select nativo toma el ancho de su opción más larga: eso empuja la fila y crea el scroll horizontal. Un select nativo no admite un campo de búsqueda.
- `selected` (`''` = todos, si no la ruta) también lo cambia la tabla «Por proyecto» (clic en una fila): el selector nuevo tiene que reflejarlo.
- `lib/filter.ts` `matches(text, query)` ya es el filtro aproximado de proyectos de Memorias (`Memory.svelte`, `Sessions.svelte`): sin mayúsculas ni tildes, `\` = `/`, cada palabra en cualquier orden, tal cual o como letras en orden. Devuelve solo sí/no: para ordenar hace falta saber si fue tal cual.
- Estilos existentes que sirven: `.search` y `select.inline` (borde `--line`, radio 10px, fondo claro/oscuro en `app.css`), `.mono`, `--muted`.

## Decisiones

- **Un filtro, dos usos:** `lib/filter.ts` suma `rank(text, query): 0 | 1 | null` (0 = todas las palabras tal cual, 1 = alguna solo aproximada, `null` = no coincide) y `matches` pasa a ser `rank(...) !== null`. Memorias no cambia de comportamiento.
- **Componente nuevo `components/ProjectPicker.svelte`:** `value` enlazable (`''` = todos), `projects: string[]`, `allLabel`. No sabe de estadísticas, así sirve para otra vista con proyectos. Combobox accesible (`role="combobox"`, `aria-expanded`, `listbox`/`option`, `aria-activedescendant`): al abrir, el foco queda en el campo; las flechas recorren la lista, Enter elige, Esc cierra sin cambiar (y no cierra otra cosa), y un clic afuera cierra. Al cerrar, el texto escrito se descarta.
- **Carpeta y ruta:** la carpeta es el último segmento de la ruta (`\` o `/`). El campo cerrado muestra la ruta elegida con «…» si no entra.
- **Lista:** panel debajo del campo, con el ancho del campo, alto máximo con scroll, por encima del contenido (`z-index`), con fondo y sombra de las superficies existentes en claro y oscuro. Sin coincidencias: «Todos los proyectos» y «Ningún proyecto coincide».
- `Heading` no cambia: `Recargar datos` queda solo en su `action`; el selector va debajo de `<Heading>` en `Stats.svelte`. Se va el `.actions` de `Stats.svelte` si queda sin uso.
- **Continuidad:** `replace` el `<select>` de Estadísticas por `ProjectPicker`; `extend` `lib/filter.ts` (`rank`); `preserve` `matches` y sus usos, la tabla «Por proyecto» y `selected`. Compatibilidad: `not-applicable`.

## Paso único (inline)

Estado: **done**.

Tareas:

- [x] `lib/filter.ts`: `rank` y `matches` basado en él.
- [x] `components/ProjectPicker.svelte` (nuevo).
- [x] `views/Stats.svelte`: cabecera con solo Recargar datos y el selector debajo a todo el ancho.
- [x] Docs: `instalador.md` › Resumen y Estadísticas (selector con búsqueda aproximada, «Todos» siempre primero).

Aceptación:

- Requeridos: `npm run check` y `npm run build` sin errores ni avisos.
- Revisión: un solo filtro (`rank`) para Memorias y Estadísticas; el componente sin referencias a estadísticas; solo variables y clases existentes.
- Prueba en la app (usuario): con rutas largas no hay scroll horizontal y Recargar datos se ve; abrir, escribir `desa uni` y ver primero «Todos los proyectos» y después los que coinciden (los tal cual arriba); elegir con teclado y con mouse; Esc y clic afuera cierran; clic en una fila de la tabla actualiza el selector; tema claro y oscuro; ventana angosta (900 px).

Resultados:

- `rank` en `lib/filter.ts` (`matches` = `rank !== null`); `components/ProjectPicker.svelte` (combobox con `.search` y `.glass` existentes, chevron del set de íconos, activo con el color de hover de `.windowbtn`); `Stats.svelte` deja solo Recargar datos en la cabecera y el selector debajo (`.filter`); se fue `.actions`.
- Revisión de calidad (2026-12-09): ids con `$props.id()` en `ProjectPicker` y `Modal` (se van los dos contadores de módulo repetidos), resultados de `rank` tipados sin `??`, rutas como `$derived` en `Stats.svelte`.
- `npm run check`: 0 errores, 0 avisos; `npm run build` ok. Prueba en la app: pendiente (usuario).

Docs: instalador.md › Resumen y Estadísticas — Recargar datos junto al título, `ProjectPicker` a todo el ancho con el filtro aproximado de Memorias (`rank`: lo exacto primero), «Todos los proyectos» siempre primero.

## Cierre (2026-12-09)

- Paso único hecho; `npm run check` (0 errores, 0 avisos) y `npm run build` ok después de la revisión de calidad.
- Docs: `instalador.md` › Resumen y Estadísticas actualizado (selector, filtro con `rank`, «Todos» primero).
- Limitación: la prueba en la app (rutas largas, teclado, tema oscuro, ventana angosta) la hace el usuario y no fue reportada antes de archivar.
