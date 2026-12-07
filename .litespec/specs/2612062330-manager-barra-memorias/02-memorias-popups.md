# 02 · Buscador de proyectos y popups en Memorias

## Resultado

En Memorias, las dos subpestañas tienen un buscador en el encabezado «Proyectos» que filtra la lista en vivo. «Controlar» (Relaciones de archivos) y «Ver» (Sesiones) abren un popup grande con lo que hoy aparece en la tarjeta de abajo: buscador por ruta o título, páginas de 25, borrar archivo, relación o tema y «Abrir» tema. Las tarjetas inferiores desaparecen.

## Contexto

- `views/Memory.svelte`: la lista `status.projects` está en la tarjeta «Proyectos». `open(root)` asigna `project` y llama a `load()` (`ManagerService.MemoryList(project, filter, offset, PAGE)`). `{#if project}` dibuja la tarjeta «Controlar» al final. Los «¿Borrar…?» usan `confirm` con `<Modal>`.
- `views/Sessions.svelte`: `projects` (derived, con temas o excluidos) y la tarjeta «Proyectos». `open(root)`/`load()` (`SessionsList`) y `{#if project}` dibujan la tarjeta «Temas». `show(id)` abre el tema en un `<Modal wide>`, que ya existe.
- `components/Modal.svelte`: atrapa el foco, `Esc` cierra y devuelve el foco; `.modal { width: min(520px,100%); max-height: 90vh; overflow: auto }` y `.wide` 680px. No tiene cruz ni cierra con un clic afuera. El fondo `.modal-bg` ya tiene `backdrop-filter: blur(5px)`.

## Decisiones

- **`Modal.svelte` (extend):**
  - Encabezado con título y botón cruz (`aria-label` «Cerrar»). Vale para todos los diálogos.
  - Clic en el fondo (solo si el `target` es el `.modal-bg` mismo) llama a `onclose`.
  - Prop nueva `size: 'normal' | 'wide' | 'large'`, que reemplaza a `wide: boolean`; se actualizan los usos de `wide`. `large`: `width: min(80vw, 1100px)` **fijo**, `max-height: 80vh`, alto según el contenido. Encabezado y pie fijos; solo el cuerpo scrollea.
  - Supuesto: el clic afuera también cierra los «¿Borrar…?» (equivale a Cancelar). `OperationModal` no usa `Modal` y no cambia.
- **Filtro fuzzy (new `lib/filter.ts`):** `matches(text, query)`. Normaliza los dos lados: minúsculas, sin tildes (`normalize('NFD')` sin marcas diacríticas) y `\` igual a `/`. Separa la búsqueda por espacios: cada palabra tiene que aparecer en el texto, en cualquier orden. Si no aparece literal, vale como subsecuencia (las letras en orden, p. ej. `uncrn` → `unicorn`). Query vacía = todo.
- **Buscador de proyectos:** `<input class="search" type="search">` en un `.subhead` con el `<h2>Proyectos</h2>`, como el de «Controlar» hoy. Filtra `p.root` en el cliente, sin debounce porque la lista ya está en memoria. Sin coincidencias: «Ningún proyecto coincide.».
- **Popup de proyecto:** `<Modal size="large" title={…}>`: el título dice «Controlar» o «Temas», con la ruta del proyecto en `mono` debajo. Adentro van el buscador, la lista y la paginación de hoy. Cerrar pone `project = ''` (y `listing = null`).
- **Orden en el DOM:** el popup de proyecto se dibuja antes que `{#if topic}` y que `{#if confirm}`. Así «Abrir» tema y «¿Borrar…?» quedan encima y `Esc` cierra solo el de arriba (cada `Modal` corta la propagación en su `keydown`).

## Tareas

- [x] `components/Modal.svelte`: cruz, clic afuera, `size` (`large` incluido); estilos en `app.css` (`.modal.large`, encabezado y cuerpo con scroll); claro y oscuro.
- [x] Reemplazar `wide` por `size="wide"` donde se use (`grep "Modal .*wide"`).
- [x] New `lib/filter.ts` con `matches`.
- [x] `views/Memory.svelte`: buscador de proyectos y «Controlar» en popup; borrar la tarjeta inferior.
- [x] `views/Sessions.svelte`: buscador de proyectos y «Ver» en popup; borrar la tarjeta inferior. El modal del tema sigue igual, encima.
- [x] `.litespec/docs/instalador.md`: Memorias (buscador y popups) y la línea de Controlar.

## Aceptación

- Requerido: `npm run check` y `npm run build` sin errores.
- Usuario (ventana real):
  - En Relaciones de archivos, escribir `UNICORN` (o parte de una ruta con otra capitalización o con tilde) filtra la lista al instante. Con `xyz` aparece «Ningún proyecto coincide.». Lo mismo en Sesiones.
  - «Controlar» abre un popup ancho, con el fondo desenfocado. Al buscar por ruta, el ancho no cambia, solo el alto. Con muchas filas, el popup scrollea por dentro. Borrar una relación actualiza la lista sin cerrarlo.
  - En Sesiones, «Ver» abre el popup de temas. «Abrir» un tema abre su modal encima; `Esc` cierra solo el tema y otro `Esc` cierra el popup.
  - La cruz y el clic afuera cierran. Los «¿Borrar…?» de otras pantallas también muestran la cruz.

## Estado: done (2026-12-06)

- Checks: `npm run check` y `npm run build` ok. Prueba de humo de `matches` con Node: `UNICORN` en una ruta de Windows, `cancion` contra `canción`, `uncrn` → `unicorn`, palabras en cualquier orden y `\` = `/` dan verdadero; `desa xyz` da falso.
- Ajustes: la paginación va en el pie fijo del popup (`actions`). El rango «0–0 de 0» de Controlar quedó corregido, como en Sesiones. `OperationModal` usa `closable={!op.running}`. Cada `Modal` tiene un id de título propio, porque se pueden encimar.

Docs: instalador.md › Memorias y Ventana. Filtro en `lib/filter.ts`; popups con `Modal size="large"` (ancho fijo, solo el cuerpo scrollea); cruz, `Esc` y clic en el fondo cierran.
