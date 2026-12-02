# 05 web

**Estado:** done.

**Resultado:** la web cuesta como WebFetch o menos. La IA recibe la información ya masticada (los párrafos que responden), sin LLM, y en una sola llamada.

## Contrato

| Forma | Qué hace |
|---|---|
| `unicorn web "consulta"` | Busca con la fuente que elige Unicorn. El nivel 1 trae los extractos de las mejores páginas (1 o 2) respondiendo la consulta; el nivel 2, los demás resultados (título, URL, una línea) |
| `unicorn web FUENTE "consulta"` | Lo mismo, en esa fuente: `github`, `stackoverflow`, `wikipedia`, `crates`, `npm`, `pypi`, `arxiv`, `hackernews`, `ddg` |
| `unicorn web URL ["pregunta"]` | Lee la página. Con pregunta (o `--words`), el nivel 1 trae los párrafos que responden y el nivel 2 los títulos de las otras secciones. Sin pregunta, el principio de la página dentro del tope |

- **`web` se ofrece como competencia** de las herramientas web propias de cada agente (WebFetch, WebSearch): esas no se pueden captar, así que la skill presenta `unicorn web` como la forma barata de leer la web.
- **Captura de `curl`, `Invoke-WebRequest` e `iwr`** (usuario, 2026-12-01): son la forma de leer la web desde la consola, y sí se captan (`unicorn curl -s https://…`). **Es una captura aparte**, no la de archivos y texto (pasos 02–04): la URL pasa por el **mismo proceso que `web URL`** (bajada con la política web, HTML limpio, extractos con `--words`), como si la IA hubiera escrito `unicorn web URL`.
  - Solo GET. Se rechazan con un error claro los flags que envían datos o leen configuración: `-d`/`--data*`, `-F`/`--form`, `-T`/`--upload-file`, `-X` distinto de GET, `-K`/`--config`; en PowerShell, `-OutFile`, `-Method` distinto de Get, `-Body`, `-InFile`.
  - Se aceptan e ignoran los flags de forma (`-s`, `-S`, `-L`, `-f`, `--compressed`, `-UseBasicParsing`); los encabezados (`-H`) no se reenvían.
  - **Unicorn distingue información de descarga** y lo gestiona solo, sin marear a la IA (usuario, 2026-12-01):
    - **Información** (páginas, docs, respuestas de API: HTML, texto, Markdown, JSON, XML): pasa por el proceso de `web URL`. La bajada la hace el cliente de Unicorn, con sus defensas (`guard.rs`, `robots.txt`, caché); no se ejecuta el `curl` real.
    - **Descarga:** se detecta, en este orden, por los flags que guardan un archivo (`-o`, `-O`, `--output`, `--remote-name`, `-OutFile`), por la extensión de la URL (imágenes, comprimidos, binarios, instaladores, PDF…) o por la respuesta (`Content-Type` que no es texto, `Content-Disposition: attachment`). Entonces Unicorn **ejecuta el `curl`/`Invoke-WebRequest` real tal cual** (sin shell), comprueba que el archivo quedó y responde una línea: `downloaded: assets/logo.png (24 KB, image/png)`. Si falla, el error de la herramienta (`STATUS: error`, no es strike). Si la respuesta resultó no ser texto y no había destino, se guarda con el nombre de la URL en la carpeta actual, como `curl -O`.
    - En una descarga no aplican `guard.rs` ni `robots.txt`: es lo mismo que si la IA corriera la herramienta sola.
- **El primer argumento decide:** si es una URL, se lee; si es el nombre de una fuente, se busca en ella; si no, es la consulta.
- **Fuente automática:** reglas simples. Un mensaje de error va a `stackoverflow`; un nombre de paquete a `crates`, `npm` o `pypi` según el formato; una URL de repo o "release/issue" a `github`; lo demás a `ddg` + `github`. La IA no necesita llamar a nada antes.
- **Extracción sin LLM:**
  - la página se corta en párrafos o bloques (no en secciones enteras);
  - cada bloque se puntúa contra la pregunta con BM25, proximidad de los términos y, si está, potion;
  - MMR evita bloques repetidos;
  - las tablas, listas y bloques de código se devuelven enteros;
  - los bloques elegidos van en su orden original, hasta el tope del nivel 1.
- **JSON** (por ejemplo `api.github.com`): si la pregunta o `--words` nombran claves (`tag_name`, `published_at`), se devuelven solo esas, por elemento.
- **Tope propio de web** (usuario, 2026-12-01), en `unicorn.toml` (`[web] content_tokens = 600`, `footer_tokens = 50`): ~600 tokens de contenido y ~50 para el pie, no los 6.000 caracteres de hoy.
- **Pie del scraping:** lo que se dejó afuera de la página y adónde seguir, dentro de los ~50 tokens:
  - `-- omitted: 12 images, 3 tables, 2 code blocks` (lo que el extractor quitó o no entró);
  - `-- related: https://…/install · https://…/config` (hasta 3 enlaces **del mismo sitio** cuyo texto o ruta coincide con la pregunta o `--words`, como los resultados que quedan afuera al explorar).
- La caché, `robots.txt`, los límites por sitio y la key de Brave (opcional, `keys.rs`) siguen como hoy.
- **Se borra el índice de documentos ya traídos** (`sources/store/documents.rs`): mezclaba resultados de búsquedas anteriores con los nuevos. Queda la caché por URL.

## Tareas

- [x] Frente `web` con la detección por primer argumento.
- [x] Captura de `curl`/`Invoke-WebRequest`/`iwr`: información hacia el proceso de `web URL`; descarga con la herramienta real y confirmación.
- [x] Pie del scraping (`omitted`, `related`) y topes de web en `unicorn.toml`.
- [x] Reglas de fuente automática.
- [x] Extracción por párrafo (BM25 + proximidad + cobertura + MMR) y campos de JSON. Potion no se usa en la extracción web: se decide con la medición de potion del paso 08.
- [x] Búsqueda que baja y extrae las mejores páginas (con plazo; si no llega, solo la lista).
- [x] Tests con páginas guardadas (sin red).

## Aceptación

- w01: la línea de la respuesta ("split DFlash speculative decoding into…") está en el nivel 1, con menos de 1.500 caracteres en total.
- w02/w03 por API: solo los campos pedidos.
- `unicorn curl -s URL --words "…"` devuelve lo mismo que `unicorn web URL --words "…"`; `unicorn curl -d x URL` se rechaza.
- `unicorn curl -sLO https://…/logo.png` y una URL que responde `image/png` se descargan con la herramienta real y responden `downloaded: …` con tamaño y tipo.
- Una página con imágenes y enlaces internos termina con el pie `omitted` y `related`, dentro de ~650 tokens en total.
- En una corrida con Sonnet (paso 08), web no más cara que native, con el mismo acierto.
