# 01 · Barra como panel fijo

## Resultado

La barra de título es una fila fija arriba de la columna derecha. El contenido scrollea en su propio contenedor, debajo de la barra, así que la barra de scroll empieza bajo ella. Los botones de ventana quedan pegados al borde derecho, y «Unicorn › sección» queda a la izquierda, con un margen chico (unos 14px). El aspecto es el de hoy: fondo `--panel` y una línea inferior.

## Contexto

- `app.css`: `.main { height: 100vh; overflow: auto; padding: 0 0 40px; --gutter }`, `.main > .inner { max-width: calc(1200px + 2 * var(--gutter)); padding: 0 var(--gutter) }` y `.topbar { position: sticky; top: 0; --side: max(...); padding: 8px calc(var(--side) + 12px) 8px calc(var(--side) + 18px) }`. El relleno con `--side` alinea la barra con el contenido; eso es lo que se reemplaza.
- `App.svelte`: `<main class="main"><TitleBar …/><div class="inner">…</div></main>` en los cuatro layouts (desinstalado, cargando, asistente y app).
- `.windowbtn` mide 31×34 y `.top-actions` tiene `gap: 3px`.

## Decisiones

- `.main` pasa a ser `display: grid; grid-template-rows: auto minmax(0, 1fr); height: 100vh; overflow: hidden`. Un contenedor nuevo `.scroll` (`overflow: auto; padding-bottom: 40px`) envuelve a `.inner`. La barra deja de ser `sticky`.
- Relleno de la barra: `8px 4px 8px 14px`. Los botones quedan casi contra el borde (4px, para que el hover del cerrar no se corte) y el título a 14px.
- Los 18px entre la barra y el contenido pasan a ser `padding-top` de `.scroll`.
- Los otros elementos de la barra («Solo local», versión y tema) se mantienen en `.top-actions`, antes del divisor.

## Tareas

- [x] `App.svelte`: en los cuatro layouts, `<main class="main"><TitleBar/><div class="scroll"><div class="inner">…</div></div></main>`.
- [x] `app.css`: `.main`, `.scroll`, `.inner` y `.topbar` según las decisiones; quitar `--side`; media query de ≤1000px.
- [x] Revisar estilos que dependan del scroll de `.main` (`grep "\.main"` en vistas y componentes).
- [x] `instalador.md` › Ventana: barra en una fila fija, scroll en `.scroll`, botones al borde derecho.

## Aceptación

- Requerido: `npm run check` y `npm run build`.
- Usuario: al scrollear Memorias o Avanzado, la barra de scroll empieza debajo de la barra de título y el contenido no pasa por detrás. Los botones quedan contra el borde derecho y el título a unos 14px del borde izquierdo. La ventana se sigue arrastrando, el doble clic maximiza y el asistente y el tema oscuro se ven bien.

## Estado: done (2026-12-07)

- Checks: `npm run check` (0 errores, 0 avisos) y `npm run build` ok. No había estilos que dependieran del scroll de `.main`.

Docs: instalador.md › Ventana. `.main` es una grilla (barra + `.scroll`); los botones van contra el borde derecho (relleno 4px) y el título a 14px.
