# 04 · Selector en la ventana de cada proveedor

Estado: done. Requiere: 03.

## Resultado

En la ventana Añadir/Editar de cada proveedor (`installer/frontend/src/components/ProviderRows.svelte`, la misma en el asistente y en API), debajo de la clave, un selector de una sola elección. Nada más cambia en la pantalla: la lista, las etiquetas y los botones siguen como hoy.

## Ventana

- **API inteligentes:** campo «Modelo» con las opciones que haya:
  - «Recomendado (`gemini-3.5-flash-lite`)»
  - la alternativa, si existe (`gemini-3.8-flash`)
  - «Personalizado»
- **Motores de pago y Brave Answers** (sin alternativa de modelo): campo «Conexión» con «Oficial» y «Personalizada».
- **Personalizado** muestra dos campos de texto: «Modelo» (solo en las API inteligentes) y «URL (opcional)», más una línea: «La clave de esta API se envía a esta URL.» (es/en). Al guardar se exige al menos uno de los dos.
- **Restablecer:** botón visible siempre en la ventana; vuelve a Recomendado y borra la entrada (`ResetApis([name])`).
- Por defecto, la opción que corresponde a lo guardado (sin entrada → Recomendado; `model` igual a la alternativa sin `url` → alternativa; cualquier otra cosa → Personalizado con sus valores).

## Problemas

- **Entrada inválida:** la fila muestra la etiqueta «Revisar» (estilo de error) en vez de «Configurada»; la ventana muestra el problema de Rust y el botón Restablecer.
- **Archivo ilegible** (`ApisError`): un aviso arriba de las tarjetas de proveedores con el motivo y un botón «Restablecer» que llama a `ResetApis()` tras confirmar en un modal («Se borran los modelos y URL personalizados de todas las API»). Mientras no se restablezca, los selectores quedan deshabilitados.

## Decisiones locales

- Textos es/en con `app.t`, como el resto de la ventana; nombres técnicos (`gpt-6-luna`) tal cual.
- Estilos y componentes existentes (`field`, `notice`, `tag`, `Modal`); sin componentes nuevos salvo que el selector lo pida.

## Tareas

- [x] Selector, campos de Personalizado y aviso de URL.
- [x] Restablecer por proveedor y del archivo entero.
- [x] Etiqueta «Revisar» y detalle del problema.
- [x] `npm run check` y `npm run build`.
- [ ] Revisión en la app (a cargo del usuario): elegir alternativa, personalizado y recomendado; romper `apis.toml` a mano y restablecer.

## Aceptación

`cd installer/frontend && npm ci && npm run check && npm run build`.
