# 01 · Barra de sistema pegada arriba

## Resultado

La barra superior del Manager (`components/TitleBar.svelte`) ocupa todo el ancho de la columna derecha y queda pegada arriba (`top: 0`), sin borde redondeado ni sombra de tarjeta. El padding interno a los costados alinea su contenido con el contenido centrado de la página, como hoy. Sigue fija al scrollear. Tiene la misma altura y el mismo espacio hasta el contenido, que sube porque desaparece el hueco de arriba.

## Contexto

- Hoy, `app.css`: `.main { padding: 18px 38px 40px; overflow: auto }`, `.main > .inner { max-width: 1200px; margin: auto }` y `.topbar { … border-radius: 14px; margin-bottom: 18px; box-shadow; position: sticky; top: 0 }`. La barra está **dentro** de `.inner`, por eso queda centrada, flota y, como `.main` tiene 18px de padding arriba, se ve el contenido pasando por encima de ella.
- `App.svelte` monta `<TitleBar>` dentro de `<div class="inner">` en los cuatro layouts: desinstalado, cargando, asistente y app.
- Responsive: `@media (max-width: 1000px) { .main { padding: 18px 22px } }`.

## Decisión

- La barra pasa a ser hija directa de `.main` (fuera de `.inner`), `position: sticky; top: 0`, ancho completo.
- El relleno horizontal sale de `.main` y va a `.inner` (`padding-inline: 38px`; 22px en ≤1000px). Así la barra llega a los bordes.
- Padding interno de la barra: vertical como hoy (8px, misma altura) y horizontal `max(38px, calc((100% - 1200px) / 2 + 38px))`, para que el texto y los botones queden alineados con el contenido. Supuesto: si se ve mejor que los botones de ventana queden en la esquina, se ajusta solo el lado derecho en la revisión.
- Fondo: el mismo `var(--panel)`, opaco o con `backdrop-filter`, para que el contenido no se lea por detrás. Solo un borde inferior `var(--line)`, sin radio ni sombra de tarjeta.
- `.main` sin padding arriba. El espacio entre la barra y el contenido sigue siendo de 18px (`margin-bottom`).

## Tareas

- [x] `App.svelte`: mover `<TitleBar>` fuera de `.inner` en los cuatro layouts.
- [x] `app.css`: `.main`, `.main > .inner`, `.topbar` y la media query, según la decisión. Tema oscuro: revisar `.dark .topbar`, si existe.
- [x] Ver que `OperationToast`, `.toast` y `.modal-bg` (z-index 20) sigan por encima de la barra (z-index 5).
- [x] `.litespec/docs/instalador.md`: una línea sobre la barra (si la pantalla está descrita ahí).

## Aceptación

- Requerido: `npm run check` y `npm run build` sin errores.
- Usuario (ventana real): abrir Memorias o Avanzado y scrollear. La barra queda pegada arriba, sin hueco y a todo el ancho; su texto queda alineado con el borde del contenido; se arrastra la ventana desde la barra; el doble clic maximiza; minimizar, maximizar y cerrar funcionan; con la ventana angosta (<1000px) no se corta. Ver también el asistente de instalación (layout `solo`) y el tema oscuro.

## Estado: done (2026-12-06)

- Checks: `npm run check` (0 errores, 0 avisos) y `npm run build` ok. La revisión en la ventana queda a cargo del usuario.
- Notas: no había `.dark .topbar`; `--panel` ya cambia con el tema. `.modal-bg` (z 20) y los avisos siguen arriba de la barra (z 5).

Docs: instalador.md › Ventana. La barra es hija de `.main`, sticky `top: 0` y a todo el ancho; `--gutter` (38px, 22px en ≤1000px) y `(100% - 1200px) / 2` alinean el relleno con `.inner`.
