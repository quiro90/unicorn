# 02 — Descarga y verificación de modelos

Estado: done (verificado solo por compilación; tests escritos sin ejecutar, por decisión del usuario) · Prerrequisitos: 01
Execution: medium | review: nunca dejar un archivo con sha256 incorrecto donde unicorn lo cargue

## Resultado

Con `Plan.Engine` en `potion` o `qwen`, el instalador deja el modelo en `~/.unicorn/models/<carpeta>/`, verificado y con su `manifest.json`. Con `none` no descarga nada. Si el modelo ya está y su sha256 coincide, no lo vuelve a descargar. Si en una reinstalación se cambia de motor, ofrece borrar el modelo anterior.

## Diseño

- **Catálogo embebido:** `installer/models.json` (nuevo), con los datos de `~/.unicorn/models/*/manifest.json`, que fueron verificados en unicorn-mvp:

  | Carpeta | Repo | Revisión | Archivos |
  |---|---|---|---|
  | `potion-code-16m-v2` | `minishlab/potion-code-16M-v2` | `e9d2a44ca6a05ac6685f3b23709ea57eb7352d5b` | `config.json`, `tokenizer.json`, `model.safetensors`, con size y sha256 de cada uno |
  | `qwen3-embedding-0.6b-q8_0` | `Qwen/Qwen3-Embedding-0.6B-GGUF` | `370f27d7550e0def9b39c1f16d3fbaa13aa67728` | `Qwen3-Embedding-0.6B-Q8_0.gguf`, guardado como `model.gguf`, sha256 `06507c7b…` |
  | `qwen3-reranker-0.6b-q8_0` | — | — | copiar repo, revisión, URL, size y sha256 de su `manifest.json` local |

- **URLs:** `https://huggingface.co/<repo>/resolve/<revisión>/<archivo>`, siempre con revisión fija.
- **Antes de descargar:** se muestra el total ("Se descargarán 639 MB de huggingface.co") y se confirma. Con `--yes` se confirma sin preguntar.
- **Descarga:**
  1. Se escribe a `<archivo>.part`, calculando el sha256 en streaming, con barra de progreso (o líneas de porcentaje en `--plain`).
  2. Si el sha256 coincide, se renombra al nombre final. Si no coincide, se borra el `.part` y se devuelve un error.
  3. Al final se escribe `manifest.json` en el mismo formato que hoy.
- **Reutilización:** un archivo existente con el size y el sha256 correctos se salta.
- **Cambio de motor:** se pregunta "¿borrar el modelo <x> (N MB) que ya no se usa?". Con `--yes` se conserva.
- **Red en los tests:** la URL base es un campo que los tests reemplazan con `httptest.Server`.

## Tareas

- [x] `models.json` embebido, con los datos de los tres manifests locales.
- [x] Descarga con `.part`, verificación de sha256, progreso y reutilización.
- [x] Oferta de borrar el modelo anterior en la reinstalación.
- [x] Tests con `httptest`:
  - descarga correcta;
  - sha256 incorrecto: error y sin archivos finales ni `.part`;
  - reutilización sin hacer peticiones;
  - motor `none` sin peticiones.

## Aceptación

- `go test ./...` en `installer/`.
- Prueba real, solo en el paso 05 y con permiso del usuario: potion (~32 MB) descargado desde Hugging Face con sha256 correcto. Qwen no se descarga en las pruebas; ya está en la máquina, así que se verifica la reutilización.

## Continuación

Implementado (2026-11-28). Verificación acordada con el usuario: solo compilación y análisis estático; los tests se escribieron pero **no se ejecutaron**, y no se descargó nada.

- `go build ./...`, `go vet ./...` y `gofmt -l .` sin errores en los archivos de este paso. En el árbol compartido, `install.go` llamaba a `installSkills(plan, ui)` mientras el paso 03 cambió la firma a `installSkills(plan, env, ui)`, así que el build conjunto falla hasta ajustar esa llamada (se verificó en una copia con la llamada corregida). `gofmt` también señalaba `mcpconfig.go` (paso 04).
- Pendiente: `go test ./...` y la prueba real del paso 05.

Archivos: `models.go`, `models.json` (embebido; copiado de los tres `manifest.json` locales; sizes de los archivos locales), `models_test.go`.

Diseño:

- `installModels` carga el catálogo y delega en `modelDownloader{host, client}.install(catalog, plan, home, ui)`; los tests usan un `httptest.Server` como `host`.
- Calcula qué archivos faltan o no coinciden (size y sha256) y confirma el total ("Se descargarán N MB de huggingface.co"; `Confirm` con default sí, así que `--yes` sigue). Rechazar devuelve error antes de hacer peticiones.
- Descarga a `<archivo>.part` con sha256 en streaming y progreso (solo cuando cambia el porcentaje); renombra si coincide y, si no, borra el `.part` y devuelve error. Después escribe `manifest.json` con el formato del manifest de potion (unicorn no lo lee).
- Cambio de motor: `install.go` escribe `config.toml` antes de llamar a `installModels`, así que el motor anterior ya no se puede leer. En su lugar, al final se ofrece borrar cada carpeta del catálogo presente en `<home>/models` que el plan no usa (`Confirm` con default no, así que `--yes` la conserva). Solo se tocan carpetas del catálogo.

- Integración (principal): sin cambios de firma; compila en el árbol conjunto.

Executed: executor; corrections: 0.
Docs: instalador — `installer/models.json` embebido con revisión, size y sha256. La descarga va a `.part` y se renombra solo si el sha256 coincide. Al cambiar de motor se ofrece borrar los modelos que ya no se usan (por defecto se conservan).
