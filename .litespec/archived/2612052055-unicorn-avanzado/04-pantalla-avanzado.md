# 04 · Pantalla Avanzado

Estado: done. Requiere: 03 (`AdvancedSettings`, `SetAdvanced`, `ResetAdvanced` en los bindings).

## Resultado

Última entrada del menú lateral, **Avanzado** / **Advanced** (Ctrl+8), con dos pestañas y una advertencia fija. Quien no conoce los nombres técnicos entiende qué cambia cada valor.

## Diseño

- **Advertencia** arriba de las pestañas (se ve en ambas), con el componente `Note` en tono de aviso: «Modificá estos valores solo si sabés qué hacen: cambiarlos puede producir resultados no deseados.» / «Only change these values if you know what they do: changing them can lead to unwanted results.» Debajo, una línea: «Se guardan en ~/.unicorn/unicorn.toml; el unicorn.toml de un proyecto puede pisarlos.»
- **Pestañas:** *Búsqueda y lectura* (grupos `output`, `noise`, `exclude`, `extras`, `recall`, `run`, `strikes`, `semantic`) y *Web* (`web`, `answers`, `sources`), cada grupo con su `h2` como en `Settings.svelte`.
- **Fila** (`listrow`): título en lenguaje común + descripción de una línea (qué hace y en qué afecta) + control a la derecha (número con unidad; los pesos como deslizador 0.1–1.0 con su valor; las exclusiones como lista editable de globs). `title`/tooltip: nombre técnico (`output.max_candidates`), rango y valor por defecto. Marca visible si el valor difiere del defecto, con botón de restablecer por fila; «Restablecer todo» al pie.
- **Guardar:** cambios en borrador y `ApplyBar` para aplicar o descartar (mismo patrón que el resto del Manager); el error de Rust va al toast.
- Textos es/en en un mapa por clave dentro de la vista (no en Go ni en Rust). Las claves que vengan del catálogo sin texto se muestran con su nombre técnico (no se ocultan).

## Tareas

- [x] `views/Advanced.svelte` (nueva); `Page` y `pages` en `lib/app.svelte.ts`; entrada en `components/Sidebar.svelte` (icono existente de `lib/icons.ts`, p. ej. `settings`/`sliders` si existe) y texto `Ctrl+1…8` ahí y en `App.svelte`.
- [x] Mapa de textos es/en para todas las claves del paso 01.
- [x] Reusar estilos de `app.css`; nada de estilos sueltos que no estén en el diseño (`installer/design/` como referencia).
- [x] Docs: `instalador.md` (sección Avanzado: pestañas, advertencia, qué escribe).

## Aceptación

- `cd installer/frontend && npm ci && npm run check && npm run build`.
- Revisión en la app (la corre el usuario o con `run`): cambiar «Resultados con contenido» a 5 → `unicorn rg` muestra como mucho 5 bloques en `high relevance`; restablecer → vuelve a 10 y la clave desaparece del archivo; poner 0 → error visible y el archivo no cambia; la advertencia se ve en las dos pestañas; tooltips con nombre técnico, rango y defecto.

## Resultado de la aplicación

- `views/Advanced.svelte` (nueva), `Page`/`pages` (`lib/app.svelte.ts`), `App.svelte`, `components/Sidebar.svelte` (ícono nuevo `sliders` en `lib/icons.ts`), Ctrl+1…8.
- Guardar con botones propios al pie (Descartar, Guardar, «N cambios sin guardar») en vez de `ApplyBar` (que aplica lo de Agentes); «Restablecer todo» con `Modal` de confirmación. Advertencia como `notice warn` (colores de `.tag.warn`).
- Checks: `npm run check` → 0 errores, 0 avisos. Pendiente, a cargo del usuario: revisión en la app (abajo).

Docs: instalador — Avanzado: dos pestañas, advertencia fija, textos por clave en la vista, borrador hasta Guardar, restablecer por fila o todo.
