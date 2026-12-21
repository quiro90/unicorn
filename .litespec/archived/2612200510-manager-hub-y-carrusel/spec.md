# Unicorn Hub en la barra superior y carrusel en Resumen

Estado `done` · Explore confirmado y archivado el 20/12/2026

## Objetivo

Agregar un acceso discreto y destacado a **Unicorn Hub** (`https://hub.unicornhub.cloud/`) en el centro de la barra superior de Unicorn Manager, y convertir el cartel principal de **Resumen** en un carrusel automático de dos carteles que alterne el mensaje actual del espacio local con un cartel inverso que presenta Unicorn Hub y el botón para conectar MCP.

## Alcance

**Entra:**
- Botón central `🦄 Unicorn Hub` con ícono de enlace externo (`↗`) en [TitleBar.svelte](../../../installer/frontend/src/components/TitleBar.svelte) que abre `https://hub.unicornhub.cloud/` en el navegador del sistema.
- Estilo destacado pero discreto (acento menta/turquesa, no gris) en [app.css](../../../installer/frontend/src/app.css) para modo claro y modo oscuro, preservando el arrastre de la ventana y el doble clic para maximizar.
- Carrusel de 2 carteles en [Home.svelte](../../../installer/frontend/src/views/Home.svelte):
  - Cartel 1: el actual (*Tu espacio de trabajo*, texto a la izquierda y logo a la derecha).
  - Cartel 2: diseño inverso con [unicorn.pet.runner.png](../../../assets/unicorn.pet.runner.png) a la izquierda y texto + botón **Conectar MCP** (`https://hub.unicornhub.cloud/`) a la derecha.
- Rotación automática cada 5 s, pausa al pasar el mouse o enfocar con teclado, respeto por `prefers-reduced-motion: reduce`, y puntos indicadores debajo para cambiar manualmente.
- Helper de estado/temporizador del carrusel ([carousel.svelte.ts](../../../installer/frontend/src/lib/carousel.svelte.ts), nuevo) y pruebas unitarias en `installer/frontend/tests/`.
- Actualización de [.litespec/docs/instalador.md](../../docs/instalador.md).

**Fuera de alcance:**
- Instalar o configurar servidores MCP localmente en los agentes o dentro de *Avanzado › Modelos* (esa pestaña gestiona solo los modelos locales Blink y Unicorn no guarda credenciales).
- Cambios en Go (`installer/backend/`) o en la CLI en Rust (`crates/`).

## Continuidad

- `extend` · `required`: [TitleBar.svelte](../../../installer/frontend/src/components/TitleBar.svelte) (mantiene breadcrumb, `ReleaseButton`, `Solo local`, versión, tema, botones de ventana, arrastre y doble clic), [Home.svelte](../../../installer/frontend/src/views/Home.svelte) (mantiene el primer cartel intacto y el resto de tarjetas de Resumen), [app.svelte.ts](../../../installer/frontend/src/lib/app.svelte.ts) y [release.test.mjs](../../../installer/frontend/tests/release.test.mjs).
- Sin migraciones ni cambios de formato o bindings Go/TS.

## Requisitos

- **R1.** `app.svelte.ts` centraliza la URL `https://hub.unicornhub.cloud/` y el método `openHub()` usando `Browser.OpenURL` de `@wailsio/runtime`; si falla, avisa mediante `app.say(..., true)` sin romper la ventana.
- **R2.** [icons.ts](../../../installer/frontend/src/lib/icons.ts) agrega el ícono `external` (flecha diagonal de enlace externo).
- **R3.** [TitleBar.svelte](../../../installer/frontend/src/components/TitleBar.svelte) muestra en el centro entre `.crumb` y `.top-actions` un botón `🦄 Unicorn Hub` con el ícono `external` que llama a `app.openHub()`, con `--wails-draggable: no-drag`, sin propagar `dblclick` al header y con un color de acento discreto (no gris) legible en tema claro y oscuro.
- **R4.** En [Home.svelte](../../../installer/frontend/src/views/Home.svelte), la tarjeta `.hero` rota entre 2 carteles con apariencia homogénea y sin saltos de altura:
  - Cartel 1 (actual): texto a la izquierda, `.hero-art` con `Logo` a la derecha.
  - Cartel 2 (inverso): `.hero-art` con `assets/unicorn.pet.runner.png` a la izquierda y texto + botón `Conectar MCP` / `Connect MCP` (con ícono `external`, llama a `app.openHub()`) a la derecha.
- **R5.** El carrusel cambia cada 5 000 ms, se pausa mientras el cursor está encima (`mouseenter`/`mouseleave`) o hay foco dentro (`focusin`/`focusout`), reanuda al salir y no rota automáticamente si `prefers-reduced-motion: reduce` está activo.
- **R6.** Debajo del cartel se muestran 2 puntos indicadores clicables que reflejan el cartel activo, permiten cambiar de uno a otro en cualquier momento (también con movimiento reducido) y reinician el temporizador de 5 s.
- **R7.** Todos los textos visibles y `aria-label` nuevos tienen versión en español e inglés (`app.t(es, en)`).
- **R8.** Existen tests unitarios del frontend que cubren rotación a 5 s, pausa/reanudación, selección por punto, `prefers-reduced-motion`, limpieza del temporizador y llamada a `openHub()` (éxito y error), y los tests existentes siguen pasando.
- **R9.** [.litespec/docs/instalador.md](../../docs/instalador.md) documenta el enlace a Unicorn Hub en la barra de título y el carrusel de Resumen.

## Decisiones y supuestos

- **Textos propuestos (corregibles por el usuario):**
  - Botón superior: `🦄 Unicorn Hub` (`aria-label`/`title`: «Abrir Unicorn Hub en el navegador» / «Open Unicorn Hub in your browser»).
  - Cartel 2 (ES, voseo coherente con el resto del Manager):
    - Eyebrow: `Gestioná memoria y conexión web`
    - Título: `Dale memoria y contexto online eficiente.`
    - Cuerpo: `Creá tu cuenta gratis en la plataforma y disfrutá la magia, con total respeto por tu privacidad.`
    - Botón: `Conectar MCP`
  - Cartel 2 (EN):
    - Eyebrow: `Manage memory and web access`
    - Título: `Give your agents efficient online memory and context.`
    - Cuerpo: `Create your free account on the platform and enjoy the magic, with full respect for your privacy.`
    - Botón: `Connect MCP`
- **Visibilidad en `TitleBar` (supuesto):** el botón `Unicorn Hub` se muestra en todas las vistas que renderizan `TitleBar` (incluido el asistente), porque es un enlace compacto no intrusivo que no interfiere con el arrastre.
- **Color del botón superior (supuesto):** acento suave menta/turquesa coherente con la paleta del Manager (claro: fondo `#dff8f1`, borde `#9fe5d4`, texto `#076b5a`; oscuro: fondo `#173f37`, borde `#2e6e60`, texto `#96f2da`), distinto del gris neutro de `Solo local` y con estado `:hover` sutil.
- **Apertura de URL:** `Browser.OpenURL` de `@wailsio/runtime` (v3.1.0) evita agregar un método Go y regenerar bindings.
- **Estabilidad de altura:** ambos carteles se renderizan dentro de la misma grilla superpuesta (`grid-area: 1 / 1`, ocultando el inactivo con `opacity` / `visibility` / `inert` y transición suave) para que la tarjeta conserve siempre la misma altura exacta en cualquier ancho y texto (ES/EN), sin saltos de layout.

## Acuerdo

Confirmado el 20/12/2026:
- Botón `🦄 Unicorn Hub` con flecha de URL externa en el centro del panel superior hacia `https://hub.unicornhub.cloud/`, resaltado con color discreto no gris.
- Carrusel en Resumen alternando cada 5 s entre el cartel actual y el inverso con `assets/unicorn.pet.runner.png` a la izquierda y texto + botón para conectar MCP (`https://hub.unicornhub.cloud/`) a la derecha, pausa al pasar el mouse y puntos indicadores abajo.
- El usuario indicó que los textos son orientativos y autorizó pulirlos sin errores.

## Paso único (inline)

**Estado:** `done` · **Cubre:** R1, R2, R3, R4, R5, R6, R7, R8, R9

**Resultado visible:** la barra superior del Manager muestra en el centro el botón `🦄 Unicorn Hub ↗` destacado en menta suave y la vista Resumen alterna suavemente cada 5 s entre el cartel local y el cartel inverso de Unicorn Hub con `unicorn.pet.runner.png`, pausa en hover/foco y puntos de navegación debajo.

**Archivos afectados:**
- [installer/frontend/src/lib/app.svelte.ts](../../../installer/frontend/src/lib/app.svelte.ts) — `HUB_URL` y `openHub()` usando `Browser.OpenURL`.
- `installer/frontend/src/lib/carousel.svelte.ts` *(nuevo)* — controlador reactivo del carrusel (`index`, `select`, `pause`, `resume`, `start`, `stop`, reloj inyectable para tests).
- [installer/frontend/src/lib/icons.ts](../../../installer/frontend/src/lib/icons.ts) — ícono `external`.
- [installer/frontend/src/components/TitleBar.svelte](../../../installer/frontend/src/components/TitleBar.svelte) — botón `🦄 Unicorn Hub` centrado con `no-drag` y `stopPropagation` en `dblclick`.
- [installer/frontend/src/views/Home.svelte](../../../installer/frontend/src/views/Home.svelte) — carrusel de 2 carteles con `assets/unicorn.pet.runner.png` importado desde `../../../../assets/unicorn.pet.runner.png`, pausa en hover/foco y puntos debajo.
- [installer/frontend/src/app.css](../../../installer/frontend/src/app.css) — estilos del botón `.hub-link` (claro/oscuro), layout centrado en `.topbar`, carrusel `.hero-carousel` / `.hero-slide` / `.hero-reverse` / `.hero-dots` (claro/oscuro y `prefers-reduced-motion`).
- [installer/frontend/tests/release.test.mjs](../../../installer/frontend/tests/release.test.mjs) — sumar `Browser` al mock de `@wailsio/runtime`.
- `installer/frontend/tests/hub.test.mjs` *(nuevo)* — tests de `Carousel`, `openHub()` y render SSR de `TitleBar` y `Home` (ES/EN).
- [.litespec/docs/instalador.md](../../docs/instalador.md) — actualizar secciones «Ventana» y «Resumen y Estadísticas».

**Tareas:**
- [x] Agregar `HUB_URL` y `openHub()` en `app.svelte.ts`, y el ícono `external` en `icons.ts`.
- [x] Crear `src/lib/carousel.svelte.ts` con intervalo de 5 s, pausa/reanudación por hover y foco, selección manual con reinicio del temporizador y soporte de `prefers-reduced-motion`.
- [x] Incorporar el botón `🦄 Unicorn Hub` centrado en `TitleBar.svelte` y sus estilos claro/oscuro en `app.css`.
- [x] Implementar el carrusel de 2 carteles (con diseño inverso, `unicorn.pet.runner.png` a la izquierda y puntos debajo) en `Home.svelte` y `app.css`.
- [x] Actualizar el mock de `tests/release.test.mjs` y agregar `tests/hub.test.mjs`.
- [x] Actualizar `.litespec/docs/instalador.md` y correr verificaciones del frontend.

**Resultado de verificaciones (20/12/2026):**
- `npm --prefix installer/frontend run check`: 0 errores, 0 advertencias.
- `npm --prefix installer/frontend test`: 32/32 tests en verde (`hub.test.mjs` + suite completa).
- `npm --prefix installer/frontend run build`: compilado sin errores en `installer/backend/dist/` (incluye `unicorn.pet.runner-*.png`).
- `go -C installer/backend vet ./...`: sin errores (verifica el embebido de `dist/`).
- Pendiente de revisión visual/manual del usuario en la ventana real del Manager: centrado del botón en la barra superior, arrastre/doble clic, apariencia claro/oscuro, pausa con mouse y apertura del navegador.

`Docs:` [instalador.md](../../docs/instalador.md) — botón `🦄 Unicorn Hub` centrado en `TitleBar.svelte` (`app.openHub()` vía `Browser.OpenURL` hacia `https://hub.unicornhub.cloud/`), carrusel de 2 carteles cada 5 s en `Home.svelte` controlado por `src/lib/carousel.svelte.ts` con `assets/unicorn.pet.runner.png` y puntos inferiores.

## Verificación global

```
npm --prefix installer/frontend run check
npm --prefix installer/frontend test
npm --prefix installer/frontend run build
```

*(Sin cambios en Rust ni en Go; el build de Vite regenera `installer/backend/dist/`.)*

## Documentación viva actualizada

- [instalador.md](../../docs/instalador.md): botón **Unicorn Hub** en la barra superior (`TitleBar.svelte`, `app.openHub()` vía `Browser.OpenURL`), carrusel de 2 carteles en Resumen (`Home.svelte`, `carousel.svelte.ts`, `assets/unicorn.pet.runner.png`) y pendiente de prueba visual en ventana real bajo «Sin verificar».
- [index.md](../../docs/index.md): sin cambios necesarios (ya enlaza `instalador.md` sin afirmaciones obsoletas).

## Autorizaciones

| Qué | Estado |
|---|---|
| Implementación | Dada el 20/12/2026 |
| Descargas | No hace falta |
| Archivar | Dada el 20/12/2026 |
| Commit o push | Pendiente |
