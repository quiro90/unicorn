# 02 · Tarjetas de Tavily y Exa en el Manager

Estado: done. Requiere: 01.

## Resultado

En el asistente y en la pantalla API, la etapa de búsqueda muestra Brave Search, Tavily, Exa y Perplexity Search, en ese orden. Cada tarjeta tiene su ayuda, el enlace para sacar la clave y la ventana Añadir/Editar de siempre (clave, «Conexión» Oficial/Personalizada y Restablecer).

## Cambios

- `installer/providers.go`: dos entradas `stageSearch`, entre `brave` y `perplexity-search`.
  - **Tavily:** `name: "tavily"`, `keyID: "UNICORN_KEY_TAVILY"`, `label: "Tavily"`.
    - Ayuda (es): «Creá una cuenta y copiá la clave del panel. Trae 1.000 búsquedas gratis por mes, sin tarjeta.»
    - Ayuda (en): «Create an account and copy the key from the dashboard. It includes 1,000 free searches a month, no card needed.»
    - Enlace: `https://app.tavily.com/home`.
  - **Exa:** `name: "exa"`, `keyID: "UNICORN_KEY_EXA"`, `label: "Exa"`.
    - Ayuda (es): «Creá una cuenta y generá la clave en el panel. Trae crédito gratis cada mes, sin tarjeta.»
    - Ayuda (en): «Create an account and generate the key in the dashboard. It includes free credit every month, no card needed.»
    - Enlace: `https://dashboard.exa.ai/api-keys`.
  - Sin `account`: no comparten la clave con ninguna API inteligente.
- La interfaz no cambia. `ProviderRows.svelte` ya trata cualquier proveedor `search` como «Conexión» y el catálogo sale de `unicorn apis`.

## Decisiones locales

- Los cupos van en la ayuda («1.000 por mes», «crédito mensual») sin precios exactos: cambian seguido y el enlace lleva al detalle.
- Enlaces del panel confirmados el 2026-12-07: `app.tavily.com/home` y `dashboard.exa.ai/api-keys`.

## Tareas

- [x] Entradas en `providers.go`.
- [x] `keys_test.go` con la lista nueva de nombres.
- [x] `gofmt -l .`, `go vet ./...` y `go test ./...`. Bindings sin cambios (no cambia ningún tipo).

## Aceptación

`cd installer && gofmt -l . && go vet ./... && go test ./...`, y `npm run check` en `installer/frontend`.
