# 01 · `apis.toml` en el núcleo

Estado: done. Requiere: —.

## Resultado

El núcleo lee `~/.unicorn/apis.toml`, valida cada entrada por separado y aplica el modelo y la URL a las API inteligentes y a los motores de pago. Lo inválido se apaga y queda informado; el resto sigue andando. Los modelos por defecto pasan a los acordados.

## Cambios

- **Catálogo** (`sources/answers.rs::PROVIDERS`): cada `Provider` suma `alternative: Option<&'static str>`.
  - OpenAI: `model` `gpt-6-luna`, alternativa `gpt-6.1-terra`.
  - Gemini: alternativa `gemini-3.8-flash`.
  - Perplexity: recomendado `fast`, alternativa `low` (son niveles de `effort`).
  - Brave Answers y Grok: sin alternativa.
- **Perplexity** (`perplexity_request`): un valor de la lista de niveles (`fast`, `low`, `medium`, `high`, `xhigh`, `ultra`) va como `effort`; cualquier otro, como `model` sin `effort`.
- **Lector nuevo** `sources/apis.rs`:
  - `Apis::load(home)` → entradas válidas (`model`, `url` por nombre), problemas por nombre (`unknown field`, `invalid url`…) y, si el archivo no se puede leer o parsear, el motivo a nivel archivo.
  - `Apis::parse(text)` para los tests y para `--check`. Se parsea a `toml::Table` y se valida sección por sección, no con `deny_unknown_fields` sobre todo el archivo: así un error en una entrada no tumba las demás.
  - Reglas de `model` y `url`: las de `spec.md` (Decisiones compartidas). Los nombres válidos salen de `PROVIDERS` y de los `Spec` de `sources/web` que piden key; no se repiten a mano.
- **Aplicar:**
  - `answers::configured` recibe `&Apis`: salta las API apagadas (inválidas o archivo ilegible) y pasa `model` y `url` (`with_base`) de la entrada.
  - `sources/web::register` igual para los motores con key: URL de la entrada o apagado.
  - `AnswerClient::new` toma el modelo de la entrada o el del catálogo, como hoy.
- **Fuera de `unicorn.toml`:** borrar `keys` y `models` de `RawWeb`, `WebConfig`, `Layer::over` y `validate`. `Auth::key` usa siempre `key_id`.
- **Aviso en la salida** de `unicorn web` (inglés, una línea, solo si hay algo apagado): textos de `spec.md`.

## Decisiones locales

- Ruta del archivo: `index::user_dir()` + `apis.toml`, como `unicorn.toml`; en los tests, `UNICORN_HOME` temporal.
- `Apis` se inyecta (no se lee dentro de `configured`/`register`) para testear sin archivos.
- Una sección conocida vacía equivale a no tenerla.

## Tareas

- [x] `alternative` en `Provider` y modelos por defecto nuevos.
- [x] `effort`/`model` en `perplexity_request`.
- [x] `sources/apis.rs` con `load`/`parse` y validación.
- [x] `configured` y `register` usan `Apis` (modelo, URL, apagado).
- [x] Quitar `[web.keys]`/`[web.models]` (código, tests, comentario de cabecera de `config.rs`).
- [x] Aviso de lo apagado en `unicorn web`.
- [x] Tests:
  - Sin archivo: OpenAI pide `gpt-6-luna` y Perplexity manda `effort: "fast"` (`tests/web_sources.rs`, servidor local).
  - `model` y `url` de la entrada llegan al servidor local (una API inteligente y un motor).
  - Perplexity con `low` manda `effort`; con `openai/gpt-6-luna` manda `model`.
  - Entrada con campo desconocido, `url` `http://` a un host externo, `model` vacío o con espacios, `model` en un motor: solo esa se apaga.
  - Gemini con `/` en el modelo: inválida.
  - Sección desconocida: se informa, no apaga nada.
  - Archivo con TOML roto: todas apagadas, motivo a nivel archivo; búsqueda integrada intacta.
  - `[web.models]` en `unicorn.toml` es un error de clave desconocida.

## Aceptación

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
