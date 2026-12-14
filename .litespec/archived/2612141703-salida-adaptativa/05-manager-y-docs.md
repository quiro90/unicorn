# 05 — Manager (`Advanced.svelte`), tests y documentación viva

## Objetivo

Reflejar el nuevo catálogo de configuración en Unicorn Manager (ES/EN), verificar el reemplazo limpio de `unicorn.toml` incompatibles al reinstalar y actualizar toda la documentación viva afectada en el mismo cambio.

## Cambios

### 1. Frontend del Manager (`installer/frontend/src/views/Advanced.svelte`)

- Eliminar del mapa `texts` las claves retiradas: `output.content_tokens`, `output.total_tokens`, `output.massive_trigger`, `output.massive_factor`, `output.after_trigger`, `web.content_tokens`, `web.answer_content_tokens`.
- Agregar en `texts` (título y descripción en español e inglés) las claves nuevas de `config/catalog.rs`:
  - `output.min_tokens` (piso mínimo desde el que aplica el recorte porcentual; debajo solo reordena).
  - `output.max_tokens` (techo de seguridad indicativo para salidas masivas).
  - `output.search_high_percent` (% máximo del original para resultados de alta relevancia).
  - `output.search_rest_percent` (% máximo del original para resultados de baja relevancia).
  - `output.list_percent` (% máximo del original para listados filtrados).
- Actualizar la descripción de `web.answer_tokens` y `recall.tokens` (techo indicativo, defecto `1500`).
- Asegurar que el formateador de unidades en `Advanced.svelte` muestre correctamente `"percent"` (`%`).

### 2. Tests del Manager (`installer/`)

- Revisar `installer/advanced_test.go` e `installer/install_test.go`:
  - Actualizar fixtures que nombren claves eliminadas.
  - Verificar con un test explícito que un `unicorn.toml` viejo (con `content_tokens`/`total_tokens`/`massive_trigger`) es rechazado por `unicorn settings --check FILE --compatible` y reemplazado por defaults al reinstalar.

### 3. Documentación viva (`.litespec/docs/`)

Actualizar en el mismo cambio (describiendo el comportamiento vigente, sin arrastrar claves viejas):

- `.litespec/docs/cli.md` (sección «Salida por etapas» y «`unicorn.toml`»).
- `.litespec/docs/fuentes.md` (sección «Flujo» y «Límites por defecto»).
- `.litespec/docs/reduccion.md` (presupuesto indicativo y guarda `salida ≤ original`).
- `.litespec/docs/hook.md` (sección `post-tool`: unificación con `min_tokens`, porcentajes y `max_tokens`).
- `.litespec/docs/memoria.md` (sección `En caliente`: techo indicativo de `1500` en `recall`, sin `massive_trigger`/`massive_factor`).
- `.litespec/docs/instalador.md` (si menciona las opciones viejas de Avanzado).
- `.litespec/docs/index.md` (agregar en «Pendientes abiertos» la medición comparativa en `bench/general/` del nuevo modelo de salida).

## Criterios de aceptación

1. `Advanced.svelte` tiene textos ES/EN para todas las claves de `config::BOUNDS` y ninguna clave huérfana.
2. `cd installer/frontend && npm ci && npm run check && npm run build` pasa sin errores.
3. `cd installer && gofmt -l . && go vet ./... && go test ./...` pasa sin errores.
4. `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pasa sin errores.
5. No quedan referencias a `content_tokens`, `total_tokens`, `massive_trigger`, `massive_factor`, `after_trigger` ni `answer_content_tokens` en código ni en `.litespec/docs/`.
