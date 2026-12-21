# 04 · Asistente de instalación

Estado: done · Requiere: 02, 03 · Prueba a mano excluida del cierre (usuario, 2026-12-04)

## Resultado

Sin instalación detectada (`State().installed == false`), la ventana muestra el asistente del template con pasos **Bienvenida → Agentes → Servicios API → Confirmar → Instalación**, conectado al servicio real, usable entero con teclado o con mouse.

## Pantallas (referencia: `installer/design/unicorn-manager-v3.html`, función `wizard`)

- **Bienvenida:** logo, texto, tres puntos (instalación por usuario, modelos locales, integraciones), selector de idioma (cambia la GUI al instante).
- **Agentes:** tarjetas de los 14 clientes con su tipo (`hook + skill`, `skill`, `sin ruta de skill` deshabilitado-gris pero visible), filtro de texto, preselección de `State`; Claude Code y Codex con "N perfiles · editar" que abre un modal con casillas.
- **Servicios API:** búsqueda integrada (siempre, sin clave), respuestas inteligentes (Brave Answers, Gemini, Perplexity, OpenAI, Grok) y motores (Brave Search, **Perplexity Search**, que falta en el template), cada uno con "Obtener clave" (abre la URL en el navegador del sistema) y "Añadir" (modal con campo oculto). Aviso de que precios y cupos dependen del proveedor. Se puede omitir.
- **Confirmar:** destino, agentes, perfiles, modelos Blink (~318 MB), servicios, búsqueda web; toggles "Añadir al PATH" (on) y "Crear acceso directo" (off).
- **Instalación:** barra de progreso y registro desde los eventos `manager:log`/`manager:progress`; al terminar, "Abrir administrador" (pasa al modo instalado). Error → mensaje y "Reintentar".

## Teclado y accesibilidad

- Orden de Tab lógico; Enter avanza, Alt+← / Alt+→ (o los botones) para atrás/adelante; Espacio marca casillas y toggles; flechas recorren tarjetas y la lista de pasos; Esc cierra modales con foco atrapado mientras están abiertos; foco visible en todo; roles/`aria-*` en toggles, pasos y modales.
- Sin hover-only: todo lo que el mouse ve, el teclado lo alcanza.

## Tareas

- [x] Store de estado en Svelte (paso actual, selección, claves pendientes en memoria solo hasta `Apply`).
- [x] Componentes compartidos con el paso 05: tarjeta, toggle, tag, modal, nota, fila de proveedor, i18n (es/en).
- [x] Las cinco pantallas con los textos del template adaptados a lo real (sin "simulación"/"demo").
- [x] Atajos y foco según arriba.
- [ ] Prueba con `UNICORN_HOME` de prueba y `wails3 dev`. Excluida del cierre: queda para el usuario.

## Aceptación

- Requerido (manual, Windows, `UNICORN_HOME` de prueba): instalar solo con teclado eligiendo Claude Code y un proveedor con clave de prueba; al terminar existen `bin/unicorn.exe`, `bin/unicorn-manager.exe`, la skill y el hook, y la clave está solo en el almacén.
- Requerido: `npm run check` (svelte-check) sin errores.

## Verificación

- `views/Wizard.svelte` y componentes compartidos (`AgentCards`, `ProviderRows`, `Modal`, `Toggle`, `OperationLog`). Perplexity Search incluido.
- Revisado en el navegador con un servicio simulado (fuera del repo): los cinco pasos, Enter y Alt+→ para avanzar, flechas entre tarjetas, Espacio marca, Esc cierra modales, clave de Brave Search reutilizando la de Brave Answers, progreso y registro. `npm run check` sin errores.
- Pendiente (requerido, usuario): instalar de verdad en Windows solo con teclado.

Docs: instalador.md — flujo del asistente y atajos de teclado.

## Continuación

Archivado sin la prueba a mano (usuario, 2026-12-04). Guía en el paso 06; un problema que aparezca va a un spec nuevo.
