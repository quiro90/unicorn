# 02 · Página Instalados (Modelos · Programas)

## Resultado

La entrada de la barra lateral **Modelos** pasa a llamarse **Instalados**. Tiene dos pestañas, con el mismo estilo `.tabs` que `Memory.svelte`.

**Pestaña Modelos**
- **Blink código** y **Blink multilingüe:**
  - muestran carpeta, tamaño, licencia e integridad, como hoy;
  - llevan la etiqueta «Requerido»;
  - no tienen botón Borrar;
  - «Revisar modelos» queda como acción de la página.
- **Gemma 4 E4B:**
  - muestra estado, carpeta y tamaño, más la etiqueta «En uso por la memoria de sesiones» si corresponde;
  - **Borrar** abre una confirmación. Si la memoria está activa, el modal dice que se desactiva y que las notas se conservan;
  - si Gemma falta, un enlace «Activar la memoria de sesiones» lleva a Memorias › Sesiones.

**Pestaña Programas**
- Una tarjeta por cada `llama-server` de `LlamaList`, con ruta, build, aceleración (o «desconocida»), origen y las etiquetas «En uso», «Vieja» o «Instalado por Unicorn».
  - **Usar este:** solo con la memoria activa y en uno que no esté en uso. Llama a `SessionsSetServer` y después ofrece «¿Calibrar ahora?» (`SessionsRecalibrate`).
  - **Borrar:** solo si `Own`. Si es el que está en uso, el modal avisa que la memoria se desactiva.
- **Descargar build:** una fila por cada build del catálogo que no esté instalada. La recomendada lleva la etiqueta «Recomendada». Cada fila muestra su tamaño y pide confirmación antes de bajar (`LlamaDownload`, dentro de `app.run`).

## Prerrequisito

Del paso 01: `LlamaList`, `LlamaDownload`, `LlamaRemove`, `SessionsRemoveModel`, y `SessionsStatus.Engine` y `.Enabled`.

## Tareas

- [x] `lib/app.svelte.ts`: `Page` y `pages` cambian `'models'` por `'installed'`, en la misma posición para no mover Ctrl+6.
- [x] `components/Sidebar.svelte`: `installed: ['database', 'Instalados', 'Installed']`.
- [x] Nueva `views/Installed.svelte` con las dos pestañas. La pestaña Modelos lleva lo que hoy hace `Models.svelte`, que se borra.
- [x] `App.svelte`: el ruteo usa `installed`. Actualizar cualquier `app.page = 'models'` (Home, Settings) a `'installed'`.
- [x] Docs: [instalador.md](../../docs/instalador.md). Agregar la página Instalados y qué se puede borrar en cada caso.

## Aceptación y verificación

- `npm run check` y `npm run build` sin errores. `grep -rn "'models'" installer/frontend/src` no devuelve rutas de página.
- Manual, por el usuario o con `run`:
  - con la memoria activa, Programas marca «En uso» el servidor de `[sessions] server`;
  - «Borrar» no aparece en uno del PATH;
  - los Blink no tienen «Borrar».

## Resultado de la aplicación (2026-12-05)

- Nueva `views/Installed.svelte`; se borró `views/Models.svelte`. La página `models` pasó a ser `installed` en `app.svelte.ts`, `App.svelte` y `Sidebar.svelte`, en la misma posición (Ctrl+6).
- `app.go(page, tab)` y `app.takeTab` (nuevos) abren una página en una pestaña; Memorias también los usa. Los estilos `.tabs` pasaron de `Memory.svelte` a `app.css`. Los nombres compartidos de aceleración, origen y motor están en `lib/llama.ts` (nuevo).
- Checks: `npm run check` con 0 errores y `npm run build` ok. `grep "'models'"` solo encuentra el id de la pestaña Modelos de Instalados, no rutas de página.
- Pendiente, a cargo del usuario: revisar la ventana real (Programas marca «En uso»; sin Borrar en externos ni en Blink).

Docs: instalador. Instalados reemplaza a Modelos, con las pestañas Modelos y Programas. Los Blink son «Requerido» y no se borran. Gemma sin descargar lleva a activar la memoria.
