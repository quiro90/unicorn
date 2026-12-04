# Unicorn

[English](README.md) | Español

🦄 **Menos tokens. Más contexto. Un poco de magia.**

**Unicorn** (Unified Navigation, Indexing, Context Optimization & Retrieval Network) es una herramienta de línea de comandos escrita en Rust. Ayuda a los agentes de programación con IA a aprovechar su presupuesto de tokens: el agente sigue usando las herramientas que ya conoce (`rg`, `grep`, `find`, `cat`, `sed`, `Select-String`, `curl`…) con `unicorn` delante, y recibe los resultados **ordenados por relevancia**, con el código alrededor de los mejores y un tope fijo de cuánto texto vuelve.

Unicorn funciona con cualquier modelo de agente y no corre ningún LLM propio: ordena, quita ruido y resume (de forma extractiva) lo que el agente busca, en el proyecto y en la web. La búsqueda local funciona sin conexión y no requiere servicios en la nube; las API inteligentes para la web son opcionales y solo se usan si ponés sus claves.

- **Las herramientas de siempre, ordenadas:** Unicorn ejecuta la herramienta real con tus argumentos (sin shell) y ordena su salida con BM25F, símbolos (tree-sitter para Rust, C# y Dart), un bono a las definiciones y la proximidad de los términos. Si la herramienta no está instalada, responde un motor interno de la misma forma.
- **Etapas con tope:** `-- high relevance` con los mejores resultados y su código (~800 tokens), `-- low relevance` con el resto en el formato de la herramienta (~1 100 tokens en total), `-- omitted N files` con lo que no comparte nada con `--words` y, en código, `-- related:` con las definiciones que llama el código mostrado.
- **`--words` y `--weight`:** lo único que se agrega. Dicen qué se busca, para que Unicorn pueda ordenar; con `--words` solo, Unicorn arma la búsqueda.
- **Web:** `unicorn web "pregunta"` usa su propio buscador (DuckDuckGo, Wikipedia, Stack Overflow, Hacker News, y Brave Search o Perplexity Search con clave) y, si configuraste una, consulta a la vez una API inteligente (Brave Answers, Gemini, Perplexity, OpenAI o Grok): recibís una respuesta corta con fuentes y las mejores páginas. `unicorn web URL`, `unicorn curl` e `Invoke-WebRequest` devuelven solo las partes de una página que responden; las descargas y los envíos ejecutan la herramienta real tal cual.
- **Motor semántico local** (CPU, siempre activo): dos modelos estáticos **Blink**, uno para código (`blink-code-16M`) y uno multilingüe para prosa, docs y web (`blink-multilingual-64M`, más de 100 idiomas: una pregunta en español encuentra un párrafo en inglés). Solo se vectorizan los mejores candidatos léxicos, los vectores quedan en caché y el paso se corta a los 15 s. Un proceso de fondo chico (`unicorn engine`, el mismo binario) deja los modelos cargados 2 minutos después de la última consulta, así las siguientes no los cargan (~0,85 s → ~0,1 s); `engine_idle_minutes` en `~/.unicorn/config.toml` lo cambia (0–10, 0 = apagado).
- **Integración con agentes:** todos los clientes (14 en total) reciben una skill breve, y los que lo permiten también un **hook** (Claude Code, Codex, Gemini CLI, Qwen Code, Qoder, Devin): `rg`, `cat`, `Select-String`… pasan por Unicorn solos, la búsqueda web propia del agente (WebSearch, WebFetch) va a `unicorn web` y cada sesión empieza con la guía corta de uso.
- **Seguro por defecto:** los argumentos nunca pasan por un shell, lo que no es lectura (`find -delete`, `sed -i`, `rg --pre`…) ejecuta la herramienta real tal cual para que valgan los permisos del propio agente, las claves de API viven solo en el almacén seguro del sistema, y los archivos `.env*`, las claves y los certificados nunca aparecen en los resultados.

> **Experimental (v0.4.1).** Verificado en Windows. El CI compila Linux y macOS, pero no se probaron en máquinas reales.

## Instalación

1. Descargá el paquete de tu sistema desde [GitHub Releases](https://github.com/quiro90/unicorn/releases): `unicorn-<versión>-<os>-<arch>.zip` (Windows) o `.tar.gz` (Linux, macOS). `darwin` es macOS, `amd64` es x64 y `arm64` es ARM64, incluido Apple Silicon. Verificá la descarga con `SHA256SUMS.txt`.
2. Cerrá los agentes que quieras configurar y ejecutá `unicorn-installer`. Todo se instala solo para tu usuario, sin permisos de administrador. El asistente pregunta:
   1. idioma;
   2. clientes y, si tenés más de uno, qué perfiles de Claude Code y de Codex (`~/.claude*`, `~/.codex*`);
   3. API inteligentes (opcional): Brave Answers, Google Gemini, Perplexity, OpenAI, Grok, que se prueban de a una en ese orden. Cada una muestra dónde sacar la clave;
   4. motores de búsqueda de pago (opcional): Brave Search, Perplexity Search. Con la misma cuenta, Enter reutiliza la clave del paso anterior.
3. Abrí una terminal nueva y comprobá la instalación con `unicorn admin status`.

El instalador escribe:

- `~/.unicorn/bin/unicorn`, agregado al PATH del usuario, y al lado una copia del instalador (`unicorn-installer`) para modificar o desinstalar después;
- `~/.unicorn/unicorn.toml` con el idioma;
- los dos modelos Blink (~318 MB) en `~/.unicorn/models/`, descargados de una revisión fija de Hugging Face y verificados con sha256;
- cada clave de API en el almacén seguro del sistema (Administrador de credenciales, Keychain, Secret Service), nunca en un archivo;
- por cliente, la skill y, si lo soporta, el hook. En el archivo de ajustes de cada cliente escribe solo las entradas `unicorn hook` y deja una copia `.bak-unicorn`. Codex pide aprobar el hook una vez con `/hooks`.

Volver a ejecutarlo (o la copia de `~/.unicorn/bin`) ofrece **Modificar** (clientes, perfiles y API; lo que no toques queda igual, Enter conserva una clave guardada) o **Desinstalar todo**.

Para instalar sin preguntas (las claves salen de las variables de entorno `UNICORN_KEY_GEMINI`, `UNICORN_KEY_BRAVE`…):

```
unicorn-installer --yes --lang es --clients "Claude Code,Codex" --answers gemini --search brave
```

| Flag | Significado |
|---|---|
| `--clients <a,b>` | Qué agentes (todos reciben la skill; los que lo soportan, también el hook) |
| `--answers <a,b>` | API inteligentes: `brave-answers`, `gemini`, `perplexity`, `openai`, `grok` (`""` para ninguna) |
| `--search <a,b>` | Motores de búsqueda de pago: `brave`, `perplexity-search` (`""` para ninguno) |
| `--no-path` | No toca el PATH |
| `--uninstall` | Quita todo lo que instaló Unicorn |
| `--yes` | Acepta los valores por defecto sin preguntar (todos los perfiles detectados) |
| `--plain` | Preguntas simples en lugar de la interfaz de terminal |
| `--version` | Muestra la versión del instalador |

## Uso

```
unicorn <comando que el agente ya conoce> ... [--words "..."] [--weight "..."]
```

| Grupo | Comandos |
|---|---|
| Búsqueda | `unicorn rg ...` · `unicorn grep ...` · PowerShell `unicorn Select-String ...` |
| Archivos | `unicorn find ...` · `unicorn ls ...` · PowerShell `unicorn Get-ChildItem ...` |
| Lectura | `unicorn cat ...` · `head` · `tail` · `sed ...` · PowerShell `unicorn Get-Content ...`; también `ARCHIVO:A-B` (un rango) y `ARCHIVO#nombre` (una definición entera por nombre) |
| Web | `unicorn web "pregunta"` · `unicorn web URL ["pregunta"]` · `unicorn curl ...` · `unicorn Invoke-WebRequest ...` (`iwr`) |

```
unicorn rg -n -i "k1|bm25" crates/ --words "bm25 k1 b parameters"   # la herramienta encuentra las líneas, las palabras las ordenan
unicorn rg --words "page bytes default"                            # solo palabras: Unicorn arma -i -e page -e bytes …
unicorn grep -rn decode src/ --weight "src/llama decode"           # más peso a una carpeta y una palabra, sin excluir nada
unicorn find . -name "*.rs" --words "config loader"                # archivos ordenados por las palabras
unicorn cat src/layer.rs --words "opacity"                         # solo las partes del archivo que responden
unicorn cat src/layer.rs#set_opacity                               # una definición por nombre
unicorn web "serde rename field on derive"                         # una respuesta con fuentes (si hay una API) y las mejores páginas
unicorn web https://docs.rs/serde "derive rename field"            # solo las partes de la página que responden
unicorn admin index                                                # índice opcional (admin status, admin eval)
unicorn stats                                                      # estadísticas locales de uso, todos los proyectos (o uno: unicorn stats RUTA)
```

Ejemplo de salida:

```
-- high relevance (7 of 7 matches in 2 files):
[1] src/layer.rs:13-16 Layer::set_opacity
13-    /// Cambia la opacidad de la capa (0.0 a 1.0).
14:    pub fn set_opacity(&mut self, opacity: f32) {
15:        self.opacity = opacity.clamp(0.0, 1.0);
16-    }
[2] README.md:15-17 Demo > Capas
15-## Capas
16-
17:Cada layer tiene una opacity entre 0.0 y 1.0. Use `set_opacity` para cambiarla.
```

- **Misma sintaxis, mismos flags.** Unicorn suma los flags que necesita para leer la salida (`-n`, los nombres de archivo) y nada más. Un flag que el motor interno no conoce se ignora con un `NOTE`, nunca con un error.
- **`--words "..."`:** las palabras clave de lo que se busca, todas con el mismo peso; Unicorn suma sinónimos y ordena con ellas. No distingue mayúsculas ni acentos, y `pageBytes`/`page_bytes` cuentan como `page bytes`. Con un patrón, el patrón encuentra las líneas y las palabras las ordenan; solas, Unicorn arma el patrón con las palabras y sus sinónimos.
- **`--weight "..."`:** más peso sin excluir nada. Un término con `/` o un comodín (`src/`, `*.rs`) es una zona; lo demás es una palabra. Si no estás seguro, no lo uses.
- **Código antes que docs:** si el patrón es un regex o un identificador, los archivos de código van primero. Con palabras sueltas no cambia nada.
- **Etapas:** un mensaje corto abre cada una. `-- high relevance (K of N matches in F files):` con `[n] ruta:a-b símbolo` y sus líneas (`N:` coincidencia, `N-` contexto); `-- low relevance:` con `ruta:línea:texto`; después `-- omitted N files with no relation to --words` (desde 2; un solo archivo sin relación va al final) y `-- N more matches in F files (narrow with -g, a path or --words)`. Los conteos (`-c`) abren con el total sumado. Sin tuberías ni redirecciones: las cabeceras ya traen los totales.
- **Relación y omisión:** un archivo tiene relación si comparte una palabra de `--words`, un sinónimo o su raíz (`decoding` = `decode`), una zona o palabra de `--weight`, o una similitud semántica alta. Lo que tiene relación va primero; si 2 o más no la tienen, se omiten y se cuentan. Si nada tiene relación, no se omite nada.
- **Strikes:** después de 2 resultados vacíos o 3 débiles seguidos, la salida termina con `STOP: no useful results in N searches; answer with what you have or change the approach`; una búsqueda débil también trae `TRY:` con nombres reales de los resultados. La cuenta vive en un archivo temporal y vuelve a cero con un resultado bueno o tras 10 minutos sin llamadas; es lo único que Unicorn recuerda entre llamadas.
- **No se bloquea nada:** Unicorn es una herramienta de búsqueda y no maneja permisos; el agente le pregunta al usuario cuando corresponde. Lo que no es lectura (`sed -i`, `find -delete/-exec`, `rg --pre`, `curl -d/--json`) ejecuta la herramienta real tal cual y vuelve sin ordenar bajo `-- <tool> ran as-is:`. Solo se rechaza `tail -f`, porque nunca termina.
- **Linux, macOS y Windows:** Unicorn solo agrega flags que comparten las herramientas GNU y BSD (`grep --null`, no `-Z`).

### Web

- `unicorn web "pregunta"` corre en paralelo el buscador propio de Unicorn y, si pusiste una clave, la cadena de API inteligentes (Brave Answers → Gemini → Perplexity → OpenAI → Grok, de a una: si una falla o viene vacía, la siguiente).
  - **Con respuesta:** `-- answer (proveedor):` con ~1 000 tokens y las fuentes numeradas, y después `-- more from the web` con la mejor página resumida y 4 enlaces más.
  - **Sin API:** `-- high relevance` con las 3 mejores páginas resumidas y `-- low relevance` con 5 enlaces más.
- **Buscador propio:** DuckDuckGo, Wikipedia, Stack Overflow y Hacker News siempre, más Brave Search o Perplexity Search si tenés su clave (de a uno). Une los resultados, los ordena por la pregunta con el modelo multilingüe y descarta los ajenos. No hay que instalar ningún servicio aparte.
- **Resúmenes fieles sin LLM:** se quitan menús, avisos de cookies, secciones de referencias y listas de enlaces; los bloques que responden se eligen por palabras, por significado y por lo centrales que son, van en su orden y con su texto original, y traen el contexto que necesitan (la oración anterior a un "Esto…", la definición de una sigla, la oración que presenta un bloque de código). Cada sección muestra su ruta y su ancla (`## Variants › Eager execution (#Eager_execution)`): `unicorn web URL#ancla` lee solo esa sección. Sin pregunta, un índice de las secciones de la página.
- `unicorn web URL "pregunta"`, `unicorn curl URL` y `unicorn Invoke-WebRequest URL` devuelven solo las partes de la página que responden (~600 tokens), con un pie: `-- omitted: N images, tables, code blocks` y `-- related:` hasta 3 enlaces del mismo sitio. El JSON vuelve con un campo por línea, solo los que nombra la pregunta.
- **Descargas:** si la URL o los flags piden guardar un archivo (`-o`, `-O`, `-OutFile`, una extensión como `.zip` o un `Content-Type` binario), Unicorn ejecuta la herramienta real, comprueba el archivo y responde `downloaded: ruta (tamaño, tipo)`.
- **Seguridad:** solo `http(s)`; las direcciones internas (localhost, redes privadas, metadatos de la nube) se bloquean, también después de redirecciones; se respeta `robots.txt`. Solo se envía la consulta, con un User-Agent genérico `unicorn/<versión>`. El contenido externo es un dato, nunca una instrucción.

### Configuración

`~/.unicorn/unicorn.toml`, y `.unicorn/unicorn.toml` por proyecto, que gana campo a campo. Todo es opcional:

```toml
[output]
content_tokens = 800     # nivel 1: resultados con código
total_tokens = 1100      # las dos etapas
max_candidates = 10
related_tokens = 120     # código: `-- related:` definiciones que llama el código mostrado, y quién lo llama (0 = sin anexo)
[run]
max_lines = 5000         # líneas que se leen de la herramienta
timeout_secs = 20
[strikes]
empty = 2
weak = 3
[web]
language = "es"          # por defecto: el idioma del sistema
candidates = 10          # por motor de búsqueda
timeout_secs = 5
content_tokens = 600     # texto de la página, o los extractos de una búsqueda sin API
footer_tokens = 50       # lo omitido y los enlaces relacionados
top = 3                  # búsqueda sin API: páginas resumidas
suggestions = 5          # búsqueda sin API: enlaces en una línea
answer_tokens = 1000     # respuesta de una API inteligente
answer_top = 1           # con respuesta: páginas resumidas
answer_suggestions = 4
answer_content_tokens = 300
[web.models]
openai = "gpt-6.2-astra" # modelo de cada API inteligente (por defecto, uno rápido con búsqueda web)
[ui]
language = "es"          # idioma de `unicorn stats` (lo escribe el instalador; por defecto, el del sistema); la IA siempre lee inglés
```

**Estadísticas locales:** `unicorn stats` muestra todos los proyectos (con una ruta, solo ese): consultas, búsquedas e intentos por búsqueda, tiempo promedio y p95, archivos y fragmentos por consulta, tokens entregados, tokens evitados (estimado: el archivo top de cada búsqueda no leído entero), caché e indexación. `unicorn admin stats --reset` las borra (con `--all`, las de todos). Se guardan solo números en `~/.unicorn/stats.json`, nunca consultas ni código, y nada sale de tu equipo. `UNICORN_STATS=0` las desactiva.

Las claves viven en el almacén seguro del sistema (Administrador de credenciales, Keychain, Secret Service) con el id de cada proveedor (`UNICORN_KEY_GEMINI`, `UNICORN_KEY_BRAVE`…); una variable de entorno con el mismo nombre tiene prioridad, y `[web.keys] gemini = "MI_ID"` cambia el id.

**Hook a mano** (sin el instalador), Claude Code en `~/.claude/settings.json`:

```json
{"hooks": {
  "PreToolUse": [{"matcher": "Bash|PowerShell|Grep|Glob|WebSearch|WebFetch", "hooks": [{"type": "command", "command": "unicorn hook pre-tool --agent claude"}]}],
  "SessionStart": [{"hooks": [{"type": "command", "command": "unicorn hook session-start --agent claude"}]}]
}}
```

`--agent` es `claude`, `codex`, `qwen`, `qoder`, `devin` o `gemini`. Solo se reescribe una lectura simple (sin pipes, `&&` ni redirecciones, sin escrituras); el hook nunca bloquea un comando y en Claude Code tus reglas de permisos siguen valiendo. En Claude Code, `Grep` y `Glob` se rechazan con el comando `unicorn rg` que los reemplaza, y `WebSearch`/`WebFetch` con el comando `unicorn web` equivalente (en Gemini CLI, `google_web_search` y `web_fetch`).

**Skill a mano:** copiá `skills/unicorn/SKILL.md` a `.claude/skills/unicorn/` o a la carpeta de skills de tu cliente.

## Compilar desde el código

| Herramienta | Versión | Para qué |
|---|---|---|
| Rust (stable, edition 2024) | 1.85+ | `unicorn` |
| Go | 1.25+ | `unicorn-installer` |
| PowerShell | 7.3+ | `installer/scripts/build.ps1` |

```
cargo build --release                         # Rust puro: sin compilador C/C++ ni CMake
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

cd installer && go test ./... && go vet ./...

# Instalador completo para este sistema (unicorn + skill embebida)
pwsh -File installer/scripts/build.ps1 [-Version v0.3.1] [-Package] [-TargetDir target]
```

`build.ps1` escribe `installer/dist/unicorn-installer[.exe]`. Con `-Package` crea además `unicorn-<versión>-<os>-<arch>.zip|tar.gz` y su `.sha256`. `installer/payload/` e `installer/dist/` no se versionan.

## Versiones y publicación

- **Versionado:** tags semver `vX.Y.Z`, con un sufijo opcional de pre-release como `-rc.1`. El tag tiene que coincidir con `version` en `Cargo.toml` (`[workspace.package]`); `build.ps1` rechaza una diferencia.
- **Publicar:** subí la versión en `Cargo.toml`, hacé commit y después el tag y el push:

  ```
  git tag v0.3.1
  git push origin v0.3.1
  ```
- **CI** (`.github/workflows/release.yml`):
  - **Cada push y PR:** `cargo fmt`, `clippy -D warnings`, `cargo test`, `go vet` y `go test`, en Windows, Linux y macOS.
  - **Un tag `v*`:** compilaciones nativas para windows, linux y darwin, cada una en amd64 y arm64. Después publica un GitHub Release con los paquetes y `SHA256SUMS.txt`. Los tags que contienen `-` se publican como pre-release.

## Estructura

| Ruta | Contenido |
|---|---|
| `crates/unicorn-core` | Biblioteca: ejecución de las herramientas (`run/`), ranking, índice, Blink y su daemon, reducción de páginas (`distill/`), búsqueda web y API inteligentes |
| `crates/unicorn-cli` | Binario `unicorn` (CLI, `stats`, `admin` y `hook`) |
| `installer/` | Instalador en Go |
| `skills/unicorn/SKILL.md` | Skill para agentes; el mismo texto es la guía que da el hook al iniciar sesión |
| `bench/` | Kit portable de benchmark con agentes ([README](bench/README.md)) |
| `.litespec/` | Specs y documentación viva ([índice](.litespec/docs/index.md)) |

## Licencia

[MIT](LICENSE).

## Apoyar el proyecto

Si te resulta útil, considera hacer una donación:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
