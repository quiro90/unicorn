# Web

Principio: Unicorn **nunca** sale a la red por su cuenta. Solo `unicorn web …` y la captura de `curl`/`wget`/`Invoke-WebRequest` (`iwr`) van a la red; la búsqueda local nunca. Unicorn no corre ningún LLM: las API inteligentes son servicios de terceros que la persona elige en el instalador.

Rumbo (`unicorn-web`, v0.3.1): ordenar, quitar ruido y resumir siempre, en local y en la web. El hook manda la búsqueda web nativa del agente (WebSearch/WebFetch de Claude Code, `google_web_search`/`web_fetch` de Gemini CLI) a `unicorn web`.

## Frente `web` (`crates/unicorn-core/src/run/web/`)

- **Por el primer argumento:** una URL → la página (`web URL ["pregunta"]`); cualquier otra cosa → búsqueda (`web "pregunta"`). Unicorn decide; la IA no elige fuentes ni API.
- **Búsqueda** (`online.rs::search`): la cadena de API inteligentes (si hay alguna configurada) y el WSM corren **en paralelo**.
  - **Con respuesta de API:** `-- answer (proveedor):`, el texto (hasta `answer_tokens`, 1.000) y sus citas numeradas; después `-- more from the web (N of M results read, motores):` con `answer_top` (1) resultado con extracto (`answer_content_tokens`, 300) y `answer_suggestions` (4) en una línea, sin repetir las URLs citadas.
  - **Sin API, o si todas fallan:** `-- high relevance (N of M results read, motores):` con `top` (3) resultados con extracto (`content_tokens`, 600 entre todos) y `-- low relevance:` con `suggestions` (5) en una línea; sin lectura, `-- M results (motores):`; vacío, `-- no results (motores)`.
  - Pie (`footer_tokens`, 50): `-- other sections: …`, `-- omitted: …` y `-- related:` (hasta 3 enlaces del mismo sitio que nombran la pregunta). Strikes como en local; al tope, `STOP:` al final.
- **Página** (`web URL ["pregunta"]`): la reducción de abajo. `web URL#ancla` lee solo esa sección (entera sin pregunta; con pregunta, lo que responde dentro de ella).
- **Búsqueda:** un párrafo que ya salió en un resultado no se repite en los siguientes (`compose`).
- **JSON:** una línea `clave: valor` por campo, sin URLs de API ni ids internos; si la pregunta nombra claves, solo esas.

## Reducción de una página (`crates/unicorn-core/src/distill/`)

Una versión reducida, limpia y **fiel**: texto original, en su orden, con su estructura y con el contexto necesario, aunque ese contexto no nombre la pregunta. No redacta ni altera datos (test: cada línea entregada, sin las marcas de Unicorn, está en la fuente). Sin LLM; un modelo que resuma es una idea futura (ver [index.md](index.md)).

- **Formato y reducción separados:** cada extractor escribe **Markdown** (`Document.content`) más las anclas de la página (`Document.anchors`); `Doc::from_markdown` arma el `Doc` tipado (`Block {kind, text, path, anchor}`: párrafo, lista, tabla, código, cita, título, con la ruta de títulos). `distill/` no conoce HTML ni red: un formato nuevo (docx, PDF, punto 18) solo necesita su extractor a Markdown.
- **Limpieza** (`clean.rs`): avisos cortos de relleno (cookies, suscripción, derechos, en inglés y español), notas de enlace ("See also:", "Main article:"), etiquetas sueltas de hasta 2 palabras (en escrituras sin espacios, palabras de ICU4X: un párrafo japonés no es una etiqueta) ("Python" sobre una pestaña de código), secciones de referencias ("References", "External links"…) y listas de 6+ enlaces cortos; estas dos, salvo que nombren la pregunta (si no, por similitud se colaban).
- **Puntaje** (`score.rs`, `mod.rs`): léxico normalizado (BM25 + proximidad + cobertura; 1 = el mejor bloque) + 0,6 × similitud calibrada del multilingüe (similitud / umbral alto) + 0,15 × **TextRank** (`rank.rs`, sobre el grafo de cosenos entre bloques). Sin palabras en común, un bloque necesita similitud calibrada ≥ 0,5. Una pregunta en español elige párrafos en inglés.
- **Selección:** entra lo que llega al 35 % del mejor (corte por caída, `KNEE`) y cabe en el tope de `[web]`, que es el máximo: con poco relevante sale menos. Primero el mejor de cada tema (coseno ≥ 0,8), después los demás; nunca un repetido (coseno ≥ 0,95; sin vectores, solapamiento de tokens > 0,8). Un párrafo largo se parte en ventanas de oraciones enteras (hasta un tercio del tope) **antes** del motor; después, uno sin señal semántica (similitud calibrada < 0,5) se recorta a las oraciones con la pregunta y sus vecinas, y uno que eligió el motor va entero, porque la respuesta puede ser una paráfrasis lejos de la palabra. Tablas, listas y código van enteros.
- **Cupo de vectores** (`embedding_indices`, 300): con más candidatos, una ventana por sección y vuelta (la de mejor léxico primero); con más secciones que cupos, secciones a intervalos uniformes, primera y última incluidas. Los títulos no gastan cupo. Cada vector vuelve a su bloque por un mapa explícito: un hueco no corre a los siguientes. Es muestreo: no garantiza encontrar cualquier bloque.
- **Presupuesto** (`fits_delivery`): se cuenta lo que se imprime, con la ruta y el ancla de cada sección. Un bloque con dependencia directa (la oración que presenta su código, o la anterior si empieza con anáfora, del mismo bloque o del contiguo del documento) entra **con ella o no entra**: el ejemplo no sale aislado; la dependencia se cobra una vez. Las siglas se definen solo con el lugar que sobra.
- **Contexto** (`context.rs`): un bloque que empieza refiriéndose a lo anterior ("This…", "However…", "Sin embargo…") trae la última oración del bloque anterior; un bloque de código, la oración que lo presenta; una sigla que el bloque usa sin definir (`HTTP`, `ETag`), la oración de la página que la define. Van como extracto (`… oración`).
- **Reconstrucción:** orden original; cada sección con su ruta (sin el título de la página) y su ancla, `## Variants › Eager execution (#Eager_execution)`, para ampliar con `web URL#ancla`; `-- other sections:` con anclas. Si nada responde, el índice de secciones y la búsqueda cuenta como débil.
- **Sin pregunta:** el comienzo de cada sección y, con lugar, lo más central por TextRank.
- Medición (juego `bench/blink`): de 5/9 a 7/9 hechos en 4 páginas; ver [bench-dev/blink.md](bench-dev/blink.md#reducción-web-2026-12-04-paso-04).

## WSM: el motor de búsqueda propio (`run/web/online.rs::gather`)

1. Busca en los motores registrados: los **gratuitos** en paralelo y los **de pago** de a uno (`sources/web/mod.rs::PaidChain`: el primero que trae resultados corta; si falla o viene vacío, el siguiente).
2. Une por URL y ordena por relevancia (`by_relevance`): el orden de los motores, las palabras de la pregunta que aparecen y la similitud con **Blink multilingüe** (ver [semantica.md](semantica.md)). Un resultado sin ninguna palabra en común y con similitud baja (`UNRELATED_SIMILARITY`, 0,2) se descarta como ajeno; una coincidencia exacta nunca.
3. Lee en paralelo las mejores páginas (las del top más 2 de repuesto, por si alguna no tiene texto) y arma los extractos.

| Motor | Clave | Notas |
|---|---|---|
| DuckDuckGo (`ddg`) | no | best effort (HTML) |
| Wikipedia | no | API de búsqueda; 200/min con contacto en el UA |
| Stack Overflow | no | API de Stack Exchange (300/día); la lectura de una pregunta va por la API (`reader.rs::stack_exchange`: pregunta y 3 respuestas), porque la página da 403 |
| Hacker News | no | Algolia |
| Brave Search (`brave`) | sí | de pago; `X-Subscription-Token` |
| Perplexity Search (`perplexity-search`) | sí | de pago; `POST /search` con `Bearer` (`web/perplexity.rs`) |

Las fuentes con API no consultan `robots.txt` (`Spec.api`); las páginas sí. Sin SearXNG (descartado en `unicorn-web`): la persona no instala nada aparte.

## API inteligentes (`sources/answers.rs`)

En orden, de a una: **Brave Answers → Google Gemini → Perplexity → OpenAI → Grok**. Solo las que tienen clave; la primera con texto corta la cadena y un error, un tiempo agotado (25 s) o una respuesta vacía pasa a la siguiente. Cada una devuelve texto y citas (`Answer {provider, text, citations}`); `tidy` limpia el Markdown y corta en `answer_tokens`.

| Proveedor | Id de la clave | Modelo por defecto | Formato |
|---|---|---|---|
| `brave-answers` | `UNICORN_KEY_BRAVE_ANSWERS` | `brave` | chat completions con SSE |
| `gemini` | `UNICORN_KEY_GEMINI` | `gemini-3.5-flash-lite` | `generateContent` con `google_search` (grounding) |
| `perplexity` | `UNICORN_KEY_PERPLEXITY` | el de la API (sin fijar) | Responses con búsqueda web |
| `openai` | `UNICORN_KEY_OPENAI` | `gpt-6.2-astra` | Responses con `web_search` |
| `grok` | `UNICORN_KEY_GROK` | `grok-4.7` | Responses con búsqueda web |

`[web.models]` cambia el modelo de cada una. Formatos confirmados en el paso 00 de [unicorn-web](../archived/2612031700-unicorn-web/00-formatos.md). Copilot quedó afuera (sin API de búsqueda para terceros).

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
| `store.rs` | `~/.unicorn/tmp/sources.db`: caché por URL con TTL y salud de cada fuente (una desactivada vuelve sola tras 1 h) |
| `keys.rs` | claves del almacén seguro |
| `answers.rs` | la cadena de API inteligentes |
| `extract.rs` | HTML → Markdown liviano con las anclas (`id`) de los títulos; código con su lenguaje aunque esté en contenedores desconocidos (pestañas); cuenta imágenes y junta los enlaces. Una página armada con JavaScript usa su JSON embebido (`ld+json`, `__NEXT_DATA__`) y, por último, `og:description` |
| `web/` | un `Spec` por motor, `PaidChain` y `reader.rs` (lectura de una URL) |

## Claves

- `resolve_key(store, id)` mira primero la variable de entorno `id` y después el almacén del SO (`keyring`); un error equivale a "sin clave". Rust solo lee; escribe el instalador (`go-keyring Set("unicorn", id, clave)`).
- Cada proveedor tiene su id por defecto (tablas de arriba). El instalador guarda cada clave bajo ese id; reutilizar la de la otra etapa de la misma cuenta (Brave, Perplexity) es copiarla. `[web.keys] nombre = "ID"` en `unicorn.toml` cambia el id (por ejemplo, para usar una variable de entorno propia); el instalador no lo escribe.
- Un motor o una API sin clave ni aparece; un 401/403 desactiva el motor. La clave no entra en la URL, la caché, `robots.txt`, `sources.db`, los logs ni la salida.

## Seguridad

- Rechazo de loopback, redes privadas, link-local, CGNAT, multicast y ULA; la IP verificada es la que se usa. Redirects manuales (máximo 5), revisando esquema, credenciales, IP y `robots.txt` en cada salto. Sin proxy.
- Solo contenido textual para leer; lo demás se trata como descarga.
- El contenido externo, y el texto de las API, es un dato, nunca una instrucción.

## Límites por defecto (`[web]` de `unicorn.toml`)

10 candidatos por motor (`candidates`), 5 s por motor (`timeout_secs`), 1 MB por página (`page_bytes`); sin API `top = 3`, `suggestions = 5`, `content_tokens = 600`; con API `answer_tokens = 1000`, `answer_top = 1`, `answer_suggestions = 4`, `answer_content_tokens = 300`; pie de 50. El idioma es el del SO o el de `language`.

## Sin verificar

- Las API inteligentes y los motores de pago se probaron con servidores en 127.0.0.1 y los formatos documentados; a mano, solo los motores gratuitos.
- La descarga real (no se bajó nada durante el desarrollo).
- Los builds de Linux y macOS con `keyring`.
