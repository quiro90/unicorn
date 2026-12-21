# Manager · Barra de sistema, popups en Memorias y llama-server en Avanzado

Estado del cambio: **done** (2026-12-07). Iniciado el 2026-12-06. Explore confirmado el 2026-12-06. Implementación autorizada el 2026-12-06 («Sí, aplicalo»: pasos 01–03). Archivo autorizado el 2026-12-07 («corresponde cerrar el spec actual como OK, todo»).

## Objetivo

Tres ajustes de presentación del Manager, sin cambiar funcionalidades ni la API de Go:

1. La barra superior (título, «Solo local», versión, tema, minimizar/maximizar/cerrar) deja de verse como una tarjeta flotante: va pegada arriba y ocupa todo el ancho de la columna derecha.
2. En Memorias, las listas de proyectos se pueden filtrar en vivo y el detalle de un proyecto («Controlar» / «Ver») se abre en un popup.
3. Los flags de llama-server salen de Memorias › Sesiones y pasan a una sección propia en Avanzado.

Fuera de alcance: endpoints de Go, `unicorn memory …`, el formato de `unicorn.toml` y el comportamiento de calibrar, guardar o restablecer flags.

## Acuerdo (Explore)

Charla del 2026-12-06 (pedido del usuario y respuestas a las preguntas):

- **Barra:** `top: 0`, ancho 100 % de la sección derecha, con padding interno a izquierda y derecha para que respire y para que su contenido quede más o menos donde está hoy (alineado con el contenido centrado). Sigue **fija al hacer scroll**, como barra del sistema (se arrastra y tiene los botones de ventana). Misma altura que hoy y el mismo espacio entre la barra y el contenido. El contenido sube: desaparece el hueco de arriba de la barra.
- **llama-server:** sale la sección «Avanzado» del final de Memorias › Sesiones. Pasa al menú **Avanzado**, en su propia sección «llama-server». Si la memoria de sesiones está desactivada, la sección **se ve pero deshabilitada** (no se puede entrar ni editar), con una línea que diga cómo habilitarla. Así se sabe que existe.
- **Buscador de proyectos:** en el encabezado «Proyectos» de las dos subpestañas (Relaciones de archivos y Sesiones). Filtra la lista en vivo, sin distinguir mayúsculas ni tildes, «medio fuzzy».
- **Popup:** la lupa («Controlar» en archivos, «Ver» en sesiones) ya no despliega una tarjeta abajo: abre un popup sobre todo, con una cruz para cerrar. Ahí se ve y se gestiona lo mismo que hoy. También se cierra con `Esc` y con un clic afuera. El fondo queda desenfocado. **Ancho fijo**, cerca del 80 % de la ventana. El alto se adapta al contenido hasta ~80 % y, si no alcanza, el popup scrollea por dentro, con su buscador.
- Pidió proponer el spec («procede a hacer un litespec») y después lo autorizó («Sí, aplicalo»).

## Decisiones compartidas

- **Solo frontend** (`installer/frontend/src`). Se reusan los métodos existentes: `SessionsStatus`, `SessionsSetArgs`, `SessionsResetArgs`, `SessionsRecalibrate`, `MemoryList`, `SessionsList`, `SessionsTopic` y los `*Forget*`/`*Exclude`. Los bindings TS no cambian.
- **Un único `Modal.svelte`** para todo: suma la cruz de cerrar y el clic afuera, que valen para todos los diálogos, y un tamaño `large` para los popups de proyecto. Nada de un segundo componente de diálogo.
- **Diálogos encimados:** «Abrir tema» y los «¿Borrar…?» se pueden abrir desde el popup de proyecto. Se renderizan **después** del popup en el DOM para quedar arriba, y `Esc` o el clic afuera cierran solo el de arriba.
- **Sin test runner de frontend:** el proyecto no tiene uno, y agregarlo implica descargar dependencias. Se valida con `npm run check`, `npm run build` y una revisión en la ventana a cargo del usuario. Si se quiere test del filtro, se pide aparte (con el aviso de descarga).
- Textos en es/en con `app.t`, como el resto del Manager.

## Continuidad

- `replace` la barra flotante (`.topbar` sticky dentro de `.inner`, con borde redondeado y sombra) por una barra de sistema de ancho completo. `preserve`: arrastre (`--wails-draggable`), doble clic para maximizar, botones, cierre bloqueado durante una operación y layouts `solo` (asistente, desinstalado, carga).
- `replace` las tarjetas inferiores «Controlar»/«Temas» por popups, y el `<details>` «Avanzado» de Sesiones por la sección llama-server de Avanzado. `extend` `Modal.svelte` (cruz, clic afuera, tamaño `large`). `preserve` la API de Go y los bindings. Compatibilidad: `not-applicable`, porque no cambia ningún formato ni ningún consumidor externo.

## Aceptación general

- Al scrollear cualquier sección, la barra queda pegada arriba, a todo el ancho de la columna derecha, sin hueco arriba ni a los costados. Su contenido queda alineado con el contenido de la página.
- En Memorias, escribir en el buscador de Proyectos filtra la lista al instante en las dos subpestañas. «Controlar» y «Ver» abren un popup ancho que se cierra con la cruz, con `Esc` o con un clic afuera.
- En Sesiones ya no está «Avanzado». En el menú Avanzado aparece la sección llama-server: activa si la memoria de sesiones está activada y deshabilitada, con su aviso, si no lo está.
- Verificación: `npm run check` (0 errores, 0 avisos) y `npm run build` en `installer/frontend`. Revisión en la ventana real a cargo del usuario (pasos en cada step).
- Docs: `.litespec/docs/instalador.md` al día.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [01](01-barra-sistema.md) | Barra superior pegada arriba, a todo el ancho y fija | — | done |
| [02](02-memorias-popups.md) | Buscador de proyectos y popups «Controlar»/«Ver» en Memorias | — | done |
| [03](03-llama-avanzado.md) | Flags de llama-server en una sección de Avanzado, deshabilitada sin memoria de sesiones | — | done |

Los tres pasos son independientes. Conviene hacer 02 antes que 03 porque los dos tocan `Sessions.svelte` (02 la lista; 03 quita el bloque de flags).

Nota: hay otro spec activo, `2612061748-unicorn-modelos-api` (implemented, sin archivar). Toca `ProviderRows.svelte` y Servicios API, no estos archivos.

## Verificación global (2026-12-06)

- `installer/frontend`: `npm run check` (0 errores, 0 avisos) y `npm run build` ok. No se tocaron Rust ni Go, así que no hacen falta sus checks.
- Ventana real: el usuario la revisó y la dio por buena («los cambios … están bien», 2026-12-07; lo informó el usuario, no lo verificó el agente). Los ajustes que pidió después (botones de ventana contra el borde, crumb y scroll debajo de la barra) van en un spec nuevo.

## Cierre

- Docs: `.litespec/docs/instalador.md` (sección Ventana, Memorias, Memoria de sesiones y Avanzado). `index.md` no cambia.
- Límites: el frontend no tiene test runner; el filtro tiene solo una prueba de humo con Node.
- Closure: done.
