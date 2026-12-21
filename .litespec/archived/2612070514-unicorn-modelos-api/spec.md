# Unicorn · Modelos y URL de cada API

Estado del cambio: **done** (2026-12-07). Iniciado el 2026-12-06. Explore confirmado el 2026-12-06. Implementación autorizada por el usuario el 2026-12-06 («Sí, aplicalo»: pasos 01–05). Archivo autorizado el 2026-12-07 («el spec está perfecto, archivalo»).

## Objetivo

Cada API inteligente usa por defecto su modelo **más liviano y reciente**. En el Manager, cada API y cada motor de pago permite elegir entre el recomendado, una alternativa (si la hay) o **uno personalizado** (modelo y URL escritos a mano). Lo elegido queda en un archivo propio, `~/.unicorn/apis.toml`, que también se puede editar a mano. Si Unicorn no reconoce algo del archivo, apaga solo lo afectado y el Manager ofrece **Restablecer**.

Así, si sale un modelo nuevo y Unicorn todavía no lo trae, el usuario lo puede poner sin esperar una versión.

## Acuerdo (Explore)

Charla del 2026-12-06:

- **Revisión de las API:** los endpoints están al día. OpenAI usaba su modelo insignia (`gpt-6.2-astra`), el más caro, y Perplexity podía bajar a `effort: "fast"`. Gemini (`gemini-3.5-flash-lite`) ya era el más liviano. Brave Answers tiene un solo modelo (`brave`).
- **Modelos acordados** (recomendado · alternativa):

  | API | Recomendado | Alternativa |
  |---|---|---|
  | Brave Answers | `brave` | — |
  | Gemini | `gemini-3.5-flash-lite` | `gemini-3.8-flash` |
  | Perplexity | effort `fast` | effort `low` |
  | OpenAI | `gpt-6-luna` | `gpt-6.1-terra` |
  | Grok | `grok-4.7` | — («dejá el último solamente») |

- **Personalizado:** uno por API, desde la interfaz: «con 1 basta… no complicamos tanto». La interfaz se mantiene «sencilla, simple como hoy».
- **Lo editable queda en un archivo**, con una entrada reconocible por API. La key sigue en el almacén seguro.
- **Archivo ilegible o algo no reconocido:** se desactiva y la interfaz ofrece **Restablecer** siempre.
- **Respuestas a las dudas** (2026-12-06):
  1. Archivo **propio** (`apis.toml`), no dentro de `unicorn.toml`: un error ahí no frena el resto de Unicorn. Se van `[web.keys]` y `[web.models]` de `unicorn.toml`.
  2. Una entrada que no se reconoce apaga **solo esa API**. Si el archivo entero no se puede leer, se apagan todas.
  3. Los **motores de pago** (Brave Search, Perplexity Search) también admiten URL personalizada; no tienen modelo.

## Decisiones compartidas

- **Rust es la fuente de verdad** de qué API existen, su modelo recomendado, su alternativa y qué campos acepta cada una. El Manager no los repite: los pide a un subcomando oculto (`unicorn apis`, paso 02), como hace Avanzado con `unicorn settings`.
- **Lo recomendado no se escribe.** Una API sin entrada usa el modelo que trae esta versión de Unicorn; así una actualización mejora sola a quien no tocó nada. Solo la alternativa o lo personalizado se guardan, y quedan fijos hasta que el usuario los cambie.
- **Formato de `apis.toml`** (solo el del usuario, no hay archivo por proyecto):

  ```toml
  [openai]
  model = "gpt-6.1-terra"
  [grok]
  model = "grok-5-mini"            # personalizado
  url = "https://mi-proxy.dev"     # opcional: base de la API; ausente = la oficial
  [brave]                          # motor de búsqueda: solo url
  url = "https://mi-proxy.dev/brave"
  ```

  - Secciones reconocidas: `brave-answers`, `gemini`, `perplexity`, `openai`, `grok` (aceptan `model` y `url`) y `brave`, `perplexity-search` (solo `url`).
  - `model`: 1 a 100 caracteres `A-Z a-z 0-9 . _ - : /`; en Gemini sin `/` (va dentro de la ruta). En Perplexity, `fast`, `low`, `medium`, `high`, `xhigh` y `ultra` se mandan como `effort`; cualquier otro valor, como `model`.
  - `url`: la **base**, no el endpoint (la ruta la arma Unicorn según el formato de cada API). `https://`, o `http://` solo para `localhost`, `127.0.0.1` o `[::1]`; sin query ni fragmento. Tiene que hablar el mismo formato que la API oficial.
  - Una entrada con un campo desconocido, un valor inválido o un campo que esa API no acepta queda **inválida**: esa API se apaga. Una sección desconocida se informa y se ignora.
- **Seguridad:** con URL personalizada, la key de esa API viaja a ese servidor. El Manager lo avisa en una línea al elegir Personalizado. El archivo nunca guarda keys.
- **Aviso al agente** (en inglés, una línea solo cuando hay algo apagado): `unicorn web` agrega `-- apis.toml: openai disabled (invalid entry); reset it in Unicorn Manager` o, con el archivo ilegible, `-- apis.toml unreadable: smart answers and paid engines disabled; reset it in Unicorn Manager`.

## Continuidad

- `replace` `[web.keys]` y `[web.models]` de `unicorn.toml` por `apis.toml`: **breaking-approved** (sin retrocompatibilidad; las claves viejas pasan a ser desconocidas y fallan como cualquier otra, como dicta `deny_unknown_fields`). El Manager nunca las escribía. El id de cada key queda fijo (`UNICORN_KEY_*`); también se puede dar por variable de entorno, como hoy.
- `extend` la ventana Añadir/Editar de cada proveedor con un selector. `preserve` el resto: guardar la key, reutilizar la de la misma cuenta, Quitar, el orden de la cadena y la pantalla Avanzado.
- `preserve` la salida sin `apis.toml` salvo el modelo por defecto de OpenAI y Perplexity.

## Aceptación general

- Sin `apis.toml`: OpenAI pide `gpt-6-luna`, Perplexity manda `effort: "fast"`, el resto igual que hoy (tests contra servidor local).
- Elegir la alternativa o Personalizado en el Manager escribe la entrada en `apis.toml`; volver a Recomendado la borra; el archivo queda legible a mano.
- Una entrada inválida apaga solo esa API, `unicorn web` lo dice en una línea y el Manager la marca y ofrece Restablecer. Un archivo ilegible apaga todas y el Manager ofrece restablecerlo entero.
- Verificación global de `AGENTS.md` (cargo fmt/clippy/test, frontend check/build, gofmt/vet/test).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [01](01-apis-nucleo.md) | `apis.toml` leído y validado en el núcleo; modelos nuevos por defecto; URL y modelo aplicados a las API y los motores; fuera `[web.keys]`/`[web.models]` | — | done |
| [02](02-comando-apis.md) | `unicorn apis` oculto: catálogo y estado en JSON, `--check ARCHIVO` | 01 | done |
| [03](03-manager-go.md) | El Manager lee el estado, escribe `apis.toml` validado al aplicar y restablece | 02 | done |
| [04](04-ventana-proveedor.md) | Selector Recomendado / alternativa / Personalizado y Restablecer en la ventana de cada proveedor | 03 | done |
| [05](05-docs.md) | Documentación viva y README al día | 01–04 | done |

## Verificación (2026-12-06)

- `cargo clippy --workspace --all-targets -- -D warnings` limpio. `cargo test --workspace --no-fail-fast`: CLI 25 + 8, núcleo 449, `web_sources` 20, todo ok. Falla solo `syntax_snapshots`, del spec `2612061715-unicorn-lenguajes` que se aplica en paralelo en la misma carpeta (no es de este cambio).
- `cargo fmt --all --check`: los archivos de este cambio están formateados; quedan diferencias solo en `syntax/` (del otro spec).
- `installer`: `gofmt -l .` vacío, `go vet ./...` y `go test ./...` ok. `installer/frontend`: `npm run check` (0 errores, 0 avisos) y `npm run build` ok. Bindings regenerados con `wails3 generate bindings -d frontend/bindings -ts -i`.
- **Pendiente:** revisión en la app (elegir alternativa, personalizado y recomendado; romper `apis.toml` a mano y restablecer) y una prueba con claves reales de los modelos nuevos (`gpt-6-luna`, Perplexity `fast`).

## Resultado de la aplicación

- Núcleo: `sources/apis.rs` (nuevo); `answers.rs` con `model`/`alternative`/`path_model` y Perplexity `effort`/`model`; `configured` y `web::register` reciben `&Client` y `&Apis`; `Auth::key` sin `[web.keys]`; `config.rs` sin `keys`/`models`; aviso al final de `unicorn web` (`online.rs::search`).
- CLI: `unicorn apis` oculto (`crates/unicorn-cli/src/apis.rs`).
- Manager: `apis.go` (`readApis`, `writeApis`, `ResetApis`, `saveApis`); `ProviderState` suma `recommended`, `alternative`, `model`, `url`, `problem` y renombra el enlace de la clave a `keyUrl`; `State.apisError`; `Reapply` conserva modelo y URL. Antes de instalar no hay binario: el selector no aparece.
- Ventana: selector, Personalizado, Restablecer por proveedor, etiqueta «Revisar» y aviso con Restablecer para el archivo ilegible (`ProviderRows.svelte`, `Draft.choices`).
- Docs: `fuentes.md`, `instalador.md`, `estado.md`, `cli.md`, README es/en.
