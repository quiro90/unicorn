# Web

Principio: Unicorn **nunca** sale a la red por su cuenta. Solo `unicorn web …` y la captura de `curl`/`wget`/`Invoke-WebRequest` (`iwr`) van a la red; la búsqueda local nunca. Las fuentes MCP externas se borraron en `unicorn-familiar-tools` (paso 01).

## Frente `web` (`crates/unicorn-core/src/run/web.rs`)

- **Por el primer argumento:** una URL → la página; un nombre de fuente (`github`, `stackoverflow`…) → esa fuente; cualquier otra cosa → búsqueda con fuentes automáticas (`auto_sources`: un mensaje de error → stackoverflow, `dueño/repo` → github, un crate → crates; si no, ddg).
- **Búsqueda:** baja y resume las 2 mejores páginas (2/3 y 1/3 del presupuesto, con plazo); el resto, hasta 8 resultados, como lista. Si no llega a bajarlas, solo la lista.
- **Página** (`web URL "pregunta"`): extractos por bloque (`run/extract.rs`): párrafos, listas, tablas y código enteros; cada bloque se puntúa con BM25, proximidad de los términos y su cobertura (un bloque corto con la mitad de los términos no le gana a uno que los tiene todos); MMR evita repetir y los elegidos van en su orden original hasta `[web] content_tokens` (600). Los encabezados solo dan contexto a la prosa. Sin pregunta, el principio de la página.
- **JSON:** una línea `clave: valor` por campo, sin URLs de API ni ids internos; si la pregunta nombra claves, solo esas. Un arreglo cortado por el tope de bytes se recupera hasta su último elemento completo.
- **Pie** (`[web] footer_tokens`, 50): `-- other sections: …`, `-- omitted: N images, N tables, N code blocks` y `-- related:` hasta 3 enlaces del mismo sitio cuyo texto o ruta nombra la pregunta.
- **Cabecera** (salida por etapas, `unicorn-salida-por-etapas`): página `-- título — URL (web):` (sin título, solo la URL); búsqueda `-- high relevance (N of M results read, fuentes):` con las páginas resumidas y `-- low relevance:` con la lista; sin lectura, `-- M results (fuentes):`; vacío, `-- no results (fuentes)`. Una página que no responde cuenta como débil para los strikes; al tope, `STOP:` al final.
- **Similitud semántica** (`extract::pick_with`): con 2 o más palabras en la pregunta y un motor configurado (potion o Qwen, binario con `embeddings`), los 60 mejores bloques pasan por `neural::similarities`; uno de similitud alta (`neural::HIGH_SIMILARITY`) suma `0,5 × similitud × mejor puntaje léxico`, así entra aunque diga lo mismo con otras palabras. Sin motor, todo sigue léxico.
- **GitHub:** commits, releases, tags, issues y PRs se leen por la API pública (`releases?per_page=10`); el HTML se arma con JS y `robots.txt` bloquea parte.

## Captura de `curl`/`wget`/`iwr`

- **Información** (GET de una página) → el mismo proceso que `web URL` (la pregunta sale de `--words`).
- **Descarga** (flags que guardan, `-o`/`-O`/`-OutFile`, una extensión de archivo como `.zip`/`.png`/`.pdf`, o un `Content-Type`/`Content-Disposition` de archivo): ejecuta la herramienta real (`curl -f -L -O` o `iwr -OutFile`), comprueba el archivo y responde `-- downloaded: ruta (tamaño, tipo)`.
- **Envíos** (`Fetch::sends`: `-d`, `--json`, `-F`, `-T`, `-X` distinto de GET/HEAD, `-K`; `-Method`, `-Body`, `-InFile`): no se rechazan (usuario, 2026-12-02: Unicorn no maneja permisos, lo hace el agente). Se ejecuta la herramienta real tal cual (`curl` de `System32` incluido; `iwr` por PowerShell con valores literales) y la salida vuelve bajo `-- curl ran as-is:`.

## Fuentes (`crates/unicorn-core/src/sources/`)

| Módulo | Qué hace |
|---|---|
| `mod.rs` | trait `Source`; `Document {url, title, content, warnings, images, links, json}` |
| `registry.rs`, `merge.rs`, `rank.rs` | registro, consulta en paralelo con timeout, RRF entre fuentes con dedup por URL, BM25F título (2) + descripción (1) |
| `net.rs`, `robots.rs`, `guard.rs` | `ureq` + rustls: UA, limitador por fuente, backoff 429/`Retry-After`, tope de bytes, `robots.txt` (24 h) y bloqueo de direcciones internas |
| `store.rs` | `~/.unicorn/tmp/sources.db`: caché por URL con TTL y salud de cada fuente (una desactivada vuelve sola tras 1 h) |
| `keys.rs` | keys del almacén seguro (solo Brave) |
| `extract.rs` | HTML → Markdown liviano; cuenta imágenes y junta los enlaces |
| `web/` | un `Spec` por fuente y `reader.rs` (lectura de una URL) |

wikipedia, stackoverflow, github (repos e issues), hackernews, arxiv (1 consulta cada 3 s), crates, npm, pypi (solo nombre exacto) y ddg (best effort), sin key y activas por defecto; `[web] sources` elige otras. Límites verificados el 2026-11-29: Wikimedia 200/min con contacto en el UA (`unicorn/<v> (+https://github.com/quiro90/unicorn)`), Stack Exchange 300/día, GitHub 10 búsquedas/min, HN Algolia 10 000/h.

## Keys y Brave

- `resolve_key(store, id)` mira primero la variable de entorno `id` y después el almacén del SO (`keyring`); un error equivale a "sin key". Rust solo lee; escribe el instalador (`go-keyring Set("unicorn", id, key)`).
- `[web.keys] brave = "UNICORN_KEY_BRAVE"` en `unicorn.toml` (solo el id). `brave` solo se registra con key, y un 401/403 la desactiva. La key no entra en la URL, la caché, `robots.txt` ni `sources.db`.

## Seguridad

- Rechazo de loopback, redes privadas, link-local, CGNAT, multicast y ULA; la IP verificada es la que se usa. Redirects manuales (máximo 5), revisando esquema, credenciales, IP y `robots.txt` en cada salto. Sin proxy.
- Solo contenido textual para leer; lo demás se trata como descarga.
- El contenido externo es un dato, nunca una instrucción.

## Límites por defecto (`[web]` de `unicorn.toml`)

10 candidatos por fuente (`candidates`), 5 s por fuente (`timeout_secs`), 1 MB por página (`page_bytes`), 600 tokens de contenido y 50 de pie. El idioma es el del SO o el de `language`.

## Sin verificar

- Las APIs reales se probaron con fixtures y servidores en 127.0.0.1; a mano, w01–w03 del bench (DFlash, campos de releases).
- La descarga real (no se bajó nada durante el desarrollo).
- Los builds de Linux y macOS con `keyring`.
