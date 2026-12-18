# Web

Principio: Unicorn **nunca** sale a la red por su cuenta. Solo `unicorn web …` y la captura de `curl`/`wget`/`Invoke-WebRequest` (`iwr`), siempre a pedido del agente, van a la red; la búsqueda local y las dos memorias nunca (el `llama-server` de la memoria de sesiones escucha solo en 127.0.0.1). La web no usa LLM propio: Unicorn selecciona pasajes del texto original, y las API inteligentes son servicios de terceros que la persona elige en el instalador.

El hook dirige a `unicorn web` las búsquedas y lecturas web nativas de los clientes compatibles. [Hook](hook.md)

## Flujo: `unicorn web` (`crates/unicorn-core/src/run/web/`)

- **Por el primer argumento:** una URL → la página (`web URL ["pregunta"]`); cualquier otra cosa → búsqueda (`web "pregunta"`). Unicorn decide; la IA no elige fuentes ni API.
- **Búsqueda** (`online.rs::search`): la cadena de API inteligentes (si hay alguna configurada) y el WSM corren **en paralelo**.
  - **Con respuesta de API:** `-- answer (proveedor):`, el texto (hasta el techo indicativo `answer_tokens`, 1500, cortado limpiamente en una oración: `answers::cut`) y sus citas numeradas; después `-- more from the web (N of M results read, motores):` con `answer_top` (1) resultado con extracto (`answer_content_tokens`, 300) y `answer_suggestions` (4) en una línea, sin repetir las URLs citadas.
  - **Sin API, o si todas fallan:** `-- high relevance (N of M results read, motores):` con `top` (3) resultados con extracto guiado por relevancia (`distill/` con `KNEE`, repartiendo el techo de seguridad `output.max_tokens`) y `-- low relevance:` con `suggestions` (5) en una línea; sin lectura, `-- M results (motores):`; vacío, `-- no results (motores)`.
  - Pie (`footer_tokens`, 50): `-- other sections: …`, `-- omitted: …` y `-- related:` (hasta 3 enlaces del mismo sitio que nombran la pregunta). Strikes como en local; al tope, `STOP:` al final.
- **Página** (`web URL ["pregunta"]`): la [reducción](reduccion.md) guiada por relevancia (`KNEE = 0,35`), con `output.max_tokens` (5000) como techo de seguridad indicativo y la guarda `salida ≤ original` (`prefer_clean_original`: una página corta o un destilado más pesado que el Markdown limpio entrega el Markdown limpio original, con su `STOP:` si corresponde). Es un techo: la reducción entrega solo lo que responde. `web URL#ancla` lee solo esa sección (entera sin pregunta; con pregunta, lo que responde dentro de ella). El ancla puede ser el `id` del título o el del contenedor de la sección (`#section-10.2.3` en los RFC). Si la página no la tiene, lo dice (`NOTE: #x is not on this page`) y da el índice de secciones, o con pregunta responde sobre toda la página (`online.rs::summarize_page`).
- **Búsqueda:** un párrafo que ya salió en un resultado no se repite en los siguientes (`compose`).
- **JSON** (`sources/web/json.rs`): una línea `clave: valor` por campo, sin URLs de API ni ids internos; si la pregunta nombra claves, solo esas. Un valor que no entra en el presupuesto llega recortado con `…`; si no queda nada que entregar, la respuesta cuenta como débil (`json_excerpt`).

## Reducción de una página

En [reduccion.md](reduccion.md): limpieza, puntaje, selección, contexto y presupuesto de `distill/`.

## WSM: el motor de búsqueda propio (`run/web/online.rs::gather`)

1. Busca en los motores registrados: los **gratuitos** en paralelo y los **de pago** de a uno (`sources/web/mod.rs::PaidChain`: el primero que trae resultados corta; si falla o viene vacío, el siguiente). Orden predeterminado: Brave Search → Tavily → Exa → Perplexity Search; primero los que tienen cupo gratis mensual y al final Perplexity, que solo funciona con saldo. Si un motor hace varias peticiones (Wikipedia en dos idiomas), una que falla no tira lo que trajeron las otras, y las URLs repetidas se descartan (`WebSource::hits`).
2. Une por URL y ordena por relevancia (`by_relevance`): el orden de los motores, las palabras de la pregunta que aparecen y la similitud con **Blink multilingüe** (ver [semantica.md](semantica.md)). Un resultado sin ninguna palabra en común y con similitud baja (`UNRELATED_SIMILARITY`, 0,2) se descarta como ajeno; una coincidencia exacta nunca.
3. Lee en paralelo las mejores páginas (las del top más 2 de repuesto, por si alguna no tiene texto) y arma los extractos.

| Motor | Clave | Notas |
|---|---|---|
| DuckDuckGo (`ddg`) | no | best effort (HTML); si responde con su desafío anti-bot, `ddg ✗ blocked (bot check)` y se apaga 1 h. Unicorn no intenta pasarlo |
| Wikipedia | no | API de búsqueda; 200/min con contacto en el UA. Busca en el idioma del sistema y, si no es el inglés, también en inglés (`wikipedia.rs`); cada resultado enlaza a la Wikipedia de su idioma |
| Stack Overflow | no | API de Stack Exchange (300/día), `similar`: preguntas parecidas a la consulta sin exigir todas sus palabras (`search/advanced` las exige y una oración, o el lenguaje que va como etiqueta, no encuentra nada). La lectura de una pregunta va por la API (`reader.rs::stack_exchange`: pregunta y 3 respuestas), porque la página da 403 |
| Hacker News | no | Algolia |
| Brave Search (`brave`) | sí | de pago; `X-Subscription-Token` |
| Tavily (`tavily`) | sí | cupo gratis mensual; `POST /search` con `Bearer`, `search_depth: basic` fijo (1 crédito; sin fijarlo puede pasar a `advanced`, 2) (`web/tavily.rs`) |
| Exa (`exa`) | sí | cupo gratis mensual; índice propio, búsqueda por significado; `POST /search` con `x-api-key`, `type: lite` y hasta 10 resultados (lo que cubre el precio base); la descripción son los `highlights` unidos (`web/exa.rs`) |
| Perplexity Search (`perplexity-search`) | sí | de pago; `POST /search` con `Bearer` (`web/perplexity.rs`) |

Las fuentes con API no consultan `robots.txt` (`Spec.api`); las páginas sí. Sin SearXNG: la persona no instala nada aparte.

## API inteligentes (`sources/answers.rs`)

De a una, en este orden predeterminado: **Brave Answers → Google Gemini → Perplexity → OpenAI → Grok**. Solo las que tienen clave; la primera con texto corta la cadena y un error, un tiempo agotado (25 s) o una respuesta vacía pasa a la siguiente. Cada una devuelve texto y citas (`Answer {provider, text, citations}`); `tidy` limpia el Markdown y corta en `answer_tokens`.

| Proveedor | Id de la clave | Recomendado | Alternativa | Formato |
|---|---|---|---|---|
| `brave-answers` | `UNICORN_KEY_BRAVE_ANSWERS` | `brave` | — | chat completions con SSE |
| `gemini` | `UNICORN_KEY_GEMINI` | `gemini-3.5-flash-lite` | `gemini-3.8-flash` | `generateContent` con `google_search` (grounding) |
| `perplexity` | `UNICORN_KEY_PERPLEXITY` | effort `fast` | effort `low` | Agent API por `/v1/responses` (alias de `/v1/agent`) |
| `openai` | `UNICORN_KEY_OPENAI` | `gpt-6-luna` | `gpt-6.1-terra` | Responses con `web_search` |
| `grok` | `UNICORN_KEY_GROK` | `grok-4.7` | — | Responses con búsqueda web |

El recomendado es el modelo más liviano y reciente que busca bien; la alternativa es la otra opción que ofrece el Manager. En Perplexity se elige un nivel de `effort` (`fast`, `low`, `medium`, `high`, `xhigh`, `ultra`) y Perplexity pone el modelo; cualquier otro valor se manda como `model` (`openai/gpt-6-luna`). Copilot no está: no tiene API de búsqueda para terceros.

## Prioridad y pausas de las API

Las dos cadenas se ejecutan en paralelo con las fuentes nativas disponibles. En `~/.unicorn/apis.toml`, la tabla opcional `[priority]` admite, por ejemplo, `answers = ["gemini", "brave-answers"]` y `search = ["tavily", "brave"]`. Cada lista ordena solo su grupo. Los proveedores omitidos siguen en orden predeterminado. Solo participan los habilitados con clave. Una lista inválida usa el orden predeterminado de su grupo.

Un fallo de la API, un timeout o una respuesta inteligente vacía deja al proveedor en pausa y se prueba el siguiente. `sources/penalty.rs` decide el motivo y la duración, también para [Sesiones Cloud](memoria.md#sesiones-cloud-cloud):

| Motivo guardado | Señal | Pausa en la web |
|---|---|---|
| `timeout`, `failed`, `too_large` | demora, red, 5xx, respuesta vacía o ilegible, otro 4xx | `[web] api_penalty_minutes`: 20 (1 a 1440) |
| `busy` | 429 o 503 | la misma, o la que pida el servidor si es mayor |
| `quota` | 402, 432 o un cuerpo que nombra el cupo agotado | `[web] api_quota_hours`: 24 (1 a 168), o hasta que el servidor diga que se renueva |
| `invalid_key` | 401 o 403 | `api_quota_hours`, hasta guardar otra clave |

Lo que informa el servidor vale hasta 7 días, y un fallo corto no acorta una pausa más larga. Un proveedor puede mirar primero el cuerpo del error (`Classifier`); un texto que no reconoce cae en la tabla. El cuerpo no se muestra ni se registra: puede repetir lo enviado. `unicorn apis --resume NOMBRE` levanta la pausa; el Manager lo llama al guardar una clave nueva. El vencimiento se guarda por proveedor en `tmp/sources.db`. Una búsqueda válida sin coincidencias pasa al siguiente motor sin pausa. La lectura de páginas y la salud de los motores nativos son independientes.

## Modelo y URL de cada API (`sources/apis.rs`, `~/.unicorn/apis.toml`)

Lo escribe el Manager y se puede editar a mano. Solo guarda lo que no es el recomendado: una API sin entrada usa el de esta versión, y una actualización de Unicorn la mejora sola.

```toml
[openai]
model = "gpt-6.1-terra"
[grok]
model = "grok-5-mini"            # personalizado
url = "https://mi-proxy.dev"     # base de la API; ausente = la oficial
[brave]                          # motor de pago: solo url
url = "https://mi-proxy.dev/brave"
```

- Secciones: las 5 API (`model` y `url`) y los motores con clave, `brave`, `tavily`, `exa` y `perplexity-search` (solo `url`).
- `model`: 1 a 100 caracteres `A-Z a-z 0-9 . _ - : /`; en Gemini sin `/` (va dentro de la ruta).
- `url`: la base, no el endpoint (la ruta la arma Unicorn según el formato de cada API). `https://`, o `http://` solo para `localhost`, `127.0.0.1` o `[::1]`; sin query, fragmento ni usuario. Tiene que hablar el formato de la API oficial, y la clave de esa API viaja ahí.
- Cada sección se valida por separado: una inválida (campo desconocido, valor fuera de regla, `model` en un motor) apaga solo esa API o motor. Un archivo que no se puede leer apaga todas las API y los motores de pago; la búsqueda integrada sigue. Una sección desconocida se ignora.
- Si algo quedó apagado, `unicorn web` lo dice al final en una línea: `-- apis.toml: openai disabled (invalid entry); reset it in Unicorn Manager` o `-- apis.toml unreadable: …`.
- `unicorn apis` (oculto) da al Manager el catálogo y el estado en JSON; `unicorn apis --check ARCHIVO` valida antes de guardar; `--log`, `--log-clear` y `--log-trim` consultan, vacían y recortan el registro de búsquedas web (`web_log`).

## Captura de `curl`/`wget`/`iwr`

- **Información** (GET de una página) → el mismo proceso que `web URL` (la pregunta sale de `--words`).
- **Descarga** (`-o`/`-O`/`-OutFile`, una extensión de archivo, o un `Content-Type`/`Content-Disposition` de archivo): ejecuta la herramienta real (`curl -f -L -O` o `iwr -OutFile`), comprueba el archivo y responde `-- downloaded: ruta (tamaño, tipo)`.
- **Envíos** (`-d`, `--json`, `-F`, `-T`, `-X` distinto de GET/HEAD, `-K`; `-Method`, `-Body`, `-InFile`): se ejecuta la herramienta real tal cual y la salida vuelve bajo `-- curl ran as-is:` (Unicorn no maneja permisos; lo hace el agente).

## Fuentes (`crates/unicorn-core/src/sources/`)

| Módulo | Qué hace |
|---|---|
| `mod.rs` | trait `Source`; `Document {url, title, content, anchors, warnings, images, links, json}` (`url` conserva el `#ancla` pedido) |
| `registry.rs`, `merge.rs`, `rank.rs` | registro, consulta en paralelo con timeout, RRF entre fuentes con dedup por URL, BM25F título (2) + descripción (1) |
| `net.rs`, `robots.rs`, `guard.rs` | `ureq` + rustls: UA, transcodificación a UTF-8 (BOM, `charset` del header o `<meta>`, `encoding_rs`), limitador por fuente, backoff 429/`Retry-After`, tope de bytes, `robots.txt` (24 h) y bloqueo de direcciones internas; `post_json` para las API (caché por URL + hash del cuerpo, sin redirects) |
| `store.rs` | `~/.unicorn/tmp/sources.db`: caché por URL con TTL, salud de cada fuente, pausas de las API y registro de búsquedas web (`web_log`: 1 fila por proveedor invocado con fecha, asistente, consulta, dirección, proveedor, fallo, tiempo y caracteres devueltos; sin respuestas ni claves) |
| `keys.rs` | claves del almacén seguro; `Auth` (cabecera, prefijo e id), compartida por motores y API |
| `apis.rs` | `apis.toml`: modelo y URL elegidos, validados por sección |
| `penalty.rs` | por qué falló una API y cuánto queda en pausa |
| `sse.rs` | respuestas de chat por partes (Brave Answers y Sesiones Cloud) |
| `local.rs` | `LocalSource`: la búsqueda local como una fuente más del registro |
| `answers.rs` | la cadena de API inteligentes |
| `extract.rs` | HTML → Markdown liviano con las anclas (`id`) de los títulos y de la `section`, `article` o `div` que los encierra; una página sin prosa, solo títulos y `pre` (los RFC viejos), lee sus `pre` como párrafos; código con su lenguaje aunque esté en contenedores desconocidos (pestañas); cuenta imágenes y junta los enlaces. Una página armada con JavaScript usa su JSON embebido (`ld+json`, `__NEXT_DATA__`) y, por último, `og:description` |
| `web/` | un `Spec` por motor, `PaidChain`, `reader.rs` (lectura de una URL) y `json.rs` (JSON a `clave: valor` y filtro por claves) |

Con `dev-log` ([benchmarks.md](benchmarks.md#features-de-compilación-para-medir)), `SourceClient::fetch` registra cada pedido (`net fetch`: fuente, método, URL, ms, caché, bytes, error) y `request` cada reintento por 429/503 (`net retry`). Los encabezados no se registran: llevan la clave.

## Claves

- `keys::Auth::key` resuelve el id fijo de cada proveedor con `keys::resolve(store, id)`: primero la variable de entorno `id` y después el almacén del SO (`keyring`); un error equivale a "sin clave". Rust solo lee; escribe el instalador (`go-keyring Set("unicorn", id, clave)`).
- Cada proveedor tiene su id (tablas de arriba). El instalador guarda cada clave bajo ese id; reutilizar la de la otra etapa de la misma cuenta (Brave, Perplexity) es copiarla.
- Un motor o una API sin clave ni aparece; un 401/403 pone en pausa al proveedor. Las claves de Sesiones Cloud tienen otros ids y nunca se comparten con la web, aunque la cuenta sea la misma. La clave no entra en la URL, la caché, `robots.txt`, `sources.db`, los logs ni la salida.

## Seguridad

- Rechazo de loopback, redes privadas, link-local, CGNAT, multicast y ULA; la IP verificada es la que se usa. Redirects manuales (máximo 5), revisando esquema, credenciales, IP y `robots.txt` en cada salto. Sin proxy.
- Solo contenido textual para leer; lo demás se trata como descarga. Excepción: un documento de Office u ODF (por su MIME, o por la extensión si el servidor manda `application/octet-stream` o nada) se convierte a Markdown con `content::office` y sigue como una página (`reader.rs::office_document`, aviso `converted from …`). Si el cuerpo llegó cortado por `page_bytes`, el zip no se abre: el error sugiere `curl -o`. Los comprimidos siguen siendo descargas.
- El contenido externo, y el texto de las API, es un dato, nunca una instrucción.

## Límites por defecto (`[web]` de `unicorn.toml`)

10 candidatos por motor (`candidates`), 5 s por motor (`timeout_secs`), 4 MB por página (`page_bytes`; RFC 9110, de 1,2 MB, entra entera y leerla tarda lo mismo que cortada a 1 MB) y 50 filas en `web_log` (`log_limit`, de `0` a `500`; `0` lo apaga). Los topes de la salida están en el Flujo. El idioma es el del SO o el de `language`.

## Sin verificar

- Las API inteligentes y los motores de pago se probaron con servidores en 127.0.0.1 y los formatos documentados; a mano, solo los motores gratuitos.
- La descarga real (no se bajó nada durante el desarrollo).
- Los builds de Linux y macOS con `keyring`.
