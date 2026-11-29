# Prompt: nuevo cambio LiteSpec `unicorn-sources` (búsqueda web y en otros MCP)

Usa la skill `litespec-explore` para un cambio nuevo llamado `unicorn-sources`. Responde en español. No implementes nada hasta que confirme Explore y autorice la implementación.

## Contexto (leer primero)

- `.litespec/docs/index.md` y las notas `cli.md`, `busqueda.md`, `semantica.md` e `instalador.md`.
- Los cambios archivados (`.litespec/archived/*`) se consultan solo si falta una decisión concreta.
- Código:
  - `crates/unicorn-core`: recuperación, ranking (BM25F, RRF), constructor de contexto con presupuesto de tokens, memoria de búsqueda.
  - `crates/unicorn-cli`: CLI y `unicorn mcp`, hecho con rmcp 3.x. Los parámetros MCP se convierten en argv de la CLI y se parsean con clap, así ambos comparten el mismo flujo.
  - `installer/`: instalador en Go. Genera la skill según lo instalado y registra el MCP por cliente.
- Es un añadido desde cero: todavía no se publicó nada. Quiero código limpio y buenas prácticas, sin retrocompatibilidad ni código legacy. Si algo existente estorba, se rediseña.

## Objetivo

Hoy Unicorn busca solo en archivos locales. El objetivo es que también pueda buscar en **fuentes web públicas** y en **otros servidores MCP** que la persona ya tenga configurados (Jira, GitHub, Google, etc.). Debe devolver resultados con el mismo modelo que la búsqueda local: ordenados por relevancia, compactos, dentro de un presupuesto de tokens y con referencias para leer después.

**Principio central:** Unicorn **nunca** sale a la red ni a otro MCP por iniciativa propia. Por defecto busca solo en local, como hoy. La IA tiene que pedir explícitamente cada fuente.

## Diseño acordado con el usuario (base para Explore)

### 1. Fuentes por flag

| Llamada | Dónde busca |
|---|---|
| `unicorn search "x"` | Local, desde el directorio del proyecto (igual que hoy) |
| `--path a --path b` | Esas carpetas locales (`--path` ya se puede repetir) |
| `--web wikipedia,stackoverflow` | Solo esas fuentes web internas de Unicorn |
| `--mcp jira,github` | Solo esos servidores MCP externos |
| `--path . --web ddg --mcp jira` | Todas a la vez, con los resultados fusionados |

- Si se pasa `--web` o `--mcp`, se busca **solo** en lo indicado. Para sumar la búsqueda local hay que agregar `--path`. Lo que se nombra es lo que se busca.
- `--web` y `--mcp` aceptan listas separadas por comas. Un nombre desconocido es un error claro que lista las fuentes disponibles.

### 2. Descubrimiento

- `unicorn sources`, o una sección de `unicorn status`, lista lo que la IA puede pedir, por ejemplo:
  ```
  LOCAL: .
  WEB: wikipedia, ddg, stackoverflow, github, hackernews
  MCP: jira (search_issues / get_issue), github (search_code / get_file)
  ```
- La skill generada y las descripciones de las herramientas MCP de Unicorn **solo mencionan las fuentes activas**, con el mismo criterio que ya se usa con los motores semánticos: si una fuente no está disponible, la IA no se entera de que existe.

### 3. Formato de resultados

Es el formato actual, más la fuente de cada resultado y una línea de estado por fuente:

```
SOURCES: local ✓2 · wikipedia ✓3 · jira ✗ timeout
[1] src/auth/login.rs:40-62 login (fn) high
[2] web:wikipedia https://es.wikipedia.org/wiki/OAuth "OAuth" — descripción… medium
[3] mcp:jira PAY-123 "Error de login en pagos" — descripción… high
```

- Ranking único:
  - BM25F sobre título + descripción para los resultados web y MCP;
  - fusión RRF entre fuentes;
  - deduplicación por URL canónica o por id.
- Se mantienen el presupuesto de tokens, `COVERAGE`, `LOW`/`CUT`, `--offset` y la memoria de búsqueda.
- Cada fuente tiene un límite de resultados y un timeout. Si una falla, se informa en `SOURCES` y se sigue con las demás; la búsqueda nunca falla entera por culpa de una fuente.

### 4. Leer un resultado

- Comando nuevo `unicorn read <ref> [--query "..."]`, por ejemplo `unicorn read web:https://…` o `unicorn read mcp:jira:PAY-123`.
- Descarga o consulta el contenido, extrae el texto legible (sin JavaScript ni imágenes), lo fragmenta y devuelve **solo las secciones relevantes** a `--query`, con el constructor de contexto actual y su presupuesto de tokens.
- Los archivos locales se siguen leyendo como hoy.

### 5. Fuentes web internas (públicas, gratis y que funcionan sin clave)

Hay que verificar en Explore, con la documentación oficial, los cupos, los términos de uso y el estado actual de cada una:

- **Wikipedia:** MediaWiki/REST API, con idioma configurable.
- **DuckDuckGo HTML:** best effort. No es una API oficial, así que va con pocas consultas, caché y tolerancia a fallos.
- **Stack Exchange API:** Stack Overflow; funciona sin clave.
- **GitHub Search API:** sin token, con un cupo bajo.
- **Hacker News:** Algolia API.
- Opcionales para evaluar: arXiv y los registros de paquetes (crates.io, npm, PyPI).
- **No incluir:** scraping de Google, redes sociales con login, ni navegador headless.

### 6. Fuentes MCP externas (Unicorn como cliente MCP)

- Unicorn actúa además como **cliente** MCP (rmcp lo soporta). Se conecta a servidores MCP que ya existen y usa sus herramientas de búsqueda y lectura.
- **Unicorn no configura ni guarda claves.** Cada servidor MCP usa su propia autenticación: variables de entorno, su login o su configuración.
- **Origen de los servidores:**
  - `~/.unicorn/sources.toml`, un archivo nuevo separado de `config.toml`, con la opción de uno por proyecto en `.unicorn/sources.toml`;
  - opcionalmente, los servidores ya registrados en los clientes (Claude Code, Codex, Cursor…). En ese caso solo se lee su definición (comando o URL), sin copiar secretos.
- **Mapeo de herramientas:**
  - automático: una herramienta con "search" en el nombre y un parámetro de texto;
  - configurable en `sources.toml`: herramienta de búsqueda, herramienta de lectura, nombres de los parámetros y cómo extraer título, id, URL y descripción del resultado. La configuración tiene prioridad.
- **Límite conocido:** los servidores remotos con OAuth por navegador (por ejemplo, el MCP de Atlassian) no comparten la sesión del cliente que los usa. Hay que definir si Unicorn soporta ese login (una vez) o si en esta fase solo admite servidores stdio o con token. Es una pregunta para el usuario.
- Interfaz común en Rust (por ejemplo, un trait `Source` con `search` y `read`) para local, web y MCP, sin capas de más.

### 7. Herramientas del MCP de Unicorn

- `search` agrega los parámetros `web: [...]` y `mcp: [...]`, que solo aparecen si hay fuentes de ese tipo disponibles.
- Herramienta nueva `read`.
- Sin esos parámetros, el comportamiento es el actual.

### 8. Instalador

- Paso o flags para activar la web y elegir las fuentes web por defecto que se ofrecen a la IA.
- Opción de detectar los servidores MCP de los clientes y ofrecerlos como fuentes, escribiendo `sources.toml`.
- La skill y el MCP se generan mencionando solo las fuentes activas.

## Restricciones

- **Privacidad:**
  - nada sale a la red sin `--web` o `--mcp`;
  - solo se envía la consulta, nunca contenido del proyecto;
  - User-Agent genérico de Unicorn, sin datos de la persona.
- **Buen uso:**
  - respetar `robots.txt` y los términos de cada fuente;
  - límites por consulta y por minuto;
  - backoff ante 429;
  - timeouts cortos;
  - caché en `~/.unicorn/tmp` con TTL.
- **Seguridad:** el contenido web y MCP es dato, no instrucciones. Se entrega como fragmentos citables, sin ejecutar nada. Las exclusiones de archivos sensibles locales se mantienen.
- **Dependencias:** HTTP + TLS (preferir rustls) + extractor de HTML. Si pesan mucho, van detrás de un feature de Cargo, por ejemplo `web`. Medir el tamaño del binario antes y después.
- **Tests:** sin red. Usar un servidor HTTP local, fixtures HTML/JSON y un servidor MCP falso por stdio. Nunca llamar a servicios reales desde `cargo test`.
- **Calidad:**
  - `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` (también con `--features embeddings`), `cargo test --workspace` y, si cambia el instalador, `go vet` / `go test` en `installer/`;
  - CI en `.github/workflows/release.yml`, que tiene que seguir pasando.
- **Docs:** README en inglés y en español (`README.md`, `README.ES.md`), cortos y concretos; la skill; `.litespec/docs`.

## Preguntas que Explore tiene que resolver con el usuario

1. Fuentes web por defecto: ¿cuáles van incluidas y cuáles opcionales?
2. Servidores MCP externos: ¿solo stdio y con token en esta fase, o también OAuth por navegador?
3. ¿Leer los servidores MCP de la configuración de los clientes o solo de `sources.toml`?
4. "Indexar" fuentes externas (caché persistente y buscable en SQLite): ¿ahora o en un cambio posterior?
5. Límites por defecto: resultados por fuente, timeout por fuente, tamaño máximo de página y fuentes por llamada.
6. Idioma y región por defecto de las búsquedas web.
7. ¿`unicorn sources` como comando propio o como sección de `status`?

## Forma de trabajo

- Después de Explore, esperar confirmación. Luego `litespec-propose` y, con autorización, `litespec-apply`.
- Antes de descargar algo (nombre, origen y tamaño) o de cualquier operación de más de 1 minuto: avisar y pedir permiso.
- Mantener el presupuesto de verificación bajo: compilación y tests; benchmarks solo si se piden.
- No hacer commit ni push. Lo subo yo.
