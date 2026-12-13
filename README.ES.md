# Unicorn

[English](README.md) | Español

🦄 **Menos tokens. Más contexto. Un poco de magia.**

**Unicorn** (Unified Navigation, Indexing, Context Optimization & Retrieval Network) es un **motor de búsqueda, contexto y memoria para agentes de IA**. Le da al agente lo que importa de tres lugares, **tu código**, **la web** y **lo que ya se habló**, dentro de un presupuesto de tokens, así gasta menos tokens y menos turnos en encontrarlo.

El agente explora el proyecto con sus herramientas habituales, como `rg`, `find` y `cat`. Unicorn ordena los resultados por relevancia y entrega el código y las definiciones que ayudan a entenderlos, dentro de un presupuesto de tokens. En la web, busca fuentes y selecciona los pasajes que responden a la consulta.

Unicorn mantiene dos memorias locales por proyecto. La **memoria de archivos** aprende qué archivos cambian o se usan juntos y sugiere cuáles conviene consultar. La **memoria de sesiones**, opcional, convierte las conversaciones de tus agentes (Claude Code, Codex, Gemini CLI, Qwen Code, Qoder, GitHub Copilot CLI, Cursor, Antigravity, OpenCode, MiniMax Code, Pi, Cline, Hermes Agent, OpenClaw, Copilot Chat de VS Code, DAEX y Zed) en notas por tema. Con `unicorn recall "tema"`, el agente recupera decisiones, propuestas y pendientes para retomar el trabajo.

- **Las herramientas de siempre, ordenadas:** Unicorn ejecuta la herramienta real con tus argumentos (sin shell) y ordena su salida con BM25F, símbolos (tree-sitter para 68 lenguajes, de C, Python y TypeScript a Pascal, F#, Visual Basic y Fortran, más una heurística universal para cualquier otro código), un bono a las definiciones y la proximidad de los términos. Si la herramienta no está instalada, responde un motor interno de la misma forma.
- **Etapas con tope:** `-- high relevance` con los mejores resultados y su código, `-- low relevance` con el resto en el formato de la herramienta, en proporción a la salida original, `-- omitted N files` con lo que no comparte nada con `--words` y, en código, `-- related:` con las definiciones que llama el código mostrado. Si la memoria de archivos encuentra una relación pertinente, `-- often used with:` sugiere otros archivos para consultar.
- **`--words` y `--weight`:** lo único que se agrega. Dicen qué se busca, para que Unicorn pueda ordenar; con `--words` solo, Unicorn arma la búsqueda.
- **Documentos y comprimidos:** `.docx`, `.xlsx` y `.pptx` (y los `.odt`, `.ods`, `.odp` de LibreOffice) se leen y se buscan como Markdown; `.zip`, `.7z` y `.tar.gz` funcionan como carpetas (`unicorn cat backup.zip/src/a.rs`), leídos en memoria y sin extraer nada.
- **Web:** `unicorn web "pregunta"` usa su propio buscador (DuckDuckGo, Wikipedia, Stack Overflow, Hacker News, y Brave Search, Tavily, Exa o Perplexity Search con clave) y, si configuraste una, consulta a la vez una API inteligente (Brave Answers, Gemini, Perplexity, OpenAI o Grok): recibís una respuesta corta con fuentes y las mejores páginas. `unicorn web URL`, `unicorn curl` e `Invoke-WebRequest` devuelven solo las partes de una página que responden; las descargas y los envíos ejecutan la herramienta real tal cual.
- **Integración con agentes:** el Manager instala una skill breve en cada cliente seleccionado. En clientes sin hook, podés pedirle al agente que lea la skill al empezar la sesión para que invoque comandos como `unicorn rg` por su cuenta. Cada conector aprovecha los eventos que ofrece su cliente. Por ejemplo, en Claude Code, `SessionStart` añade la guía al contexto inicial y `PreToolUse` permite adaptar búsquedas de terminal y web antes de ejecutarlas. Con la memoria de sesiones activa, la guía también puede incluir temas pendientes del proyecto.
- **Seguro por defecto:** los argumentos nunca pasan por un shell, lo que no es lectura (`find -delete`, `sed -i`, `rg --pre`…) ejecuta la herramienta real tal cual para que valgan los permisos del propio agente, las claves de API viven solo en el almacén seguro del sistema, los archivos `.env*`, las claves y los certificados nunca aparecen en los resultados, y la memoria de sesiones tapa los secretos (claves de API, tokens, `Bearer …`, contraseñas, claves privadas) antes de que el modelo local lea una conversación. Unicorn solo sale a la red cuando el agente corre `unicorn web`, `curl`, `wget` o `Invoke-WebRequest`; la búsqueda local y las dos memorias nunca salen del equipo.

> **Experimental (v0.5.16).** La integración puede comportarse de forma distinta a la esperada según el cliente y su versión. Verificado en Windows. El CI compila Linux y macOS, pero no se probaron en máquinas reales.

## Cómo usa los modelos

- **Sin LLM:** la búsqueda, el ranking, la reducción de páginas y la memoria de archivos usan ranking léxico (BM25F, tree-sitter, TextRank) y dos modelos de embeddings estáticos.
- **LLM local:** solo la memoria de sesiones, en segundo plano y si la activás.
- **LLM de terceros:** solo las API inteligentes de la web y Sesiones Cloud, apagadas por defecto y con tus claves.

La búsqueda local funciona sin conexión. El ranking léxico selecciona candidatos y dos modelos de embeddings Blink afinan su orden por significado. `blink-code-16M` procesa código y `blink-multilingual-64M` procesa texto en más de 100 idiomas. Unicorn guarda los vectores en caché. Por defecto, la etapa semántica tiene un límite de 15 segundos y `unicorn engine` mantiene los modelos en memoria durante 2 minutos desde la última consulta. El ajuste `[semantic] idle_minutes` de `~/.unicorn/unicorn.toml` controla ese intervalo (0–10, 0 desactiva el daemon); se puede cambiar desde la sección Avanzado del Manager.

La memoria de archivos usa Git y registros de uso para relacionar rutas. La memoria de sesiones ejecuta **Gemma 4** con **`llama-server`** en el equipo cuando hay conversaciones listas para procesar: E4B por defecto (~5,1 GB) o 12B, más pesado (~6,5 GB). El Manager recomienda uno según tu equipo, y lo descarga y calibra al activarla. Gemma redacta las notas en segundo plano. Unicorn las agrupa con Blink y etiquetas. `recall` busca en las notas guardadas sin ejecutar el LLM.

**Sesiones Cloud** (opcional, apagada por defecto) procesa la memoria de sesiones primero con API gratuitas (Cloudflare, Groq, Z.AI, Google AI Studio, OpenRouter, NVIDIA), en el orden que elijas, y usa el modelo local solo si ninguna está disponible. Los fragmentos de las conversaciones salen de tu equipo y quedan sujetos a las condiciones de cada proveedor. Unicorn oculta las claves que reconoce, pero puede no detectar todo. Usá cuentas sin facturación: con una paga podrían cobrarte.

El lector web selecciona pasajes del texto original y conserva su redacción y su orden. Si configurás una API de respuestas, `unicorn web` también le envía la consulta web y muestra su respuesta con fuentes.

## Instalación

1. Descargá el paquete de tu sistema desde [GitHub Releases](https://github.com/quiro90/unicorn/releases): `unicorn-<versión>-<os>-<arch>.zip` (Windows) o `.tar.gz` (Linux, macOS). `darwin` es macOS, `amd64` es x64 y `arm64` es ARM64, incluido Apple Silicon. Verificá la descarga con `SHA256SUMS.txt`.
2. Cerrá los agentes que quieras configurar y abrí `unicorn-manager`. Todo se instala solo para tu usuario, sin permisos de administrador. El asistente (con mouse o teclado: Enter avanza, Alt+←/→ cambia de paso, Espacio marca, Esc cierra los diálogos) pregunta:
   1. idioma;
   2. agentes y, si tenés más de uno, qué perfiles de Claude Code, Codex, MiniMax Code, Hermes Agent y OpenClaw (`~/.claude*`, `~/.codex*`, `~/.minimax-*`, `~/.hermes/profiles/*`, `~/.openclaw-*`);
   3. servicios web (opcional): API inteligentes (Brave Answers, Google Gemini, Perplexity, OpenAI, Grok, una por vez y en ese orden) y motores de búsqueda con clave (Brave Search, Tavily, Exa, Perplexity Search; Tavily y Exa tienen cupo gratis mensual). Cada uno indica dónde sacar la clave; en la misma cuenta, una clave vacía reutiliza la otra;
   4. un resumen para confirmar. El PATH del usuario y un acceso directo al Manager (Escritorio y menú del sistema) se agregan siempre.
3. Abrí una terminal nueva y comprobá la instalación con `unicorn admin status`.

El Manager escribe:

- `~/.unicorn/bin/unicorn`, agregado al PATH del usuario, y al lado una copia del Manager (`unicorn-manager`);
- `~/.unicorn/unicorn.toml` con el idioma;
- los dos modelos Blink (~318 MB) en `~/.unicorn/models/`, descargados de una revisión fija de Hugging Face y verificados con sha256;
- con la memoria de sesiones activada, `llama-server` en `~/.unicorn/llama/` (o uno que ya tengas), el modelo Gemma elegido en `~/.unicorn/models/`, `[sessions]` en `unicorn.toml` y una tarea programada (Programador de tareas, timer de systemd de usuario o LaunchAgent) que procesa las conversaciones cada 15 minutos por defecto, con tu sesión abierta y sin abrir el Manager (se saltea con batería baja o poca RAM libre). Si la PC está inactiva y enchufada, la corrida sigue con el modelo cargado en vez de esperar a la próxima; al volver, termina el bloque en curso y se detiene;
- cada clave de API en el almacén seguro del sistema (Administrador de credenciales, Llavero, Secret Service), nunca en un archivo;
- para cada cliente, la skill y, si lo soporta, el hook. En el archivo de configuración de cada cliente escribe solo las entradas de `unicorn hook` y deja una copia `.bak-unicorn`. Codex pide aprobar el hook una vez con `/hooks`;
- un acceso directo en el Escritorio y en el menú del sistema: Menú Inicio (Windows), `~/.local/share/applications` (Linux) o `~/Applications` (macOS).

Solo se usa el Manager de `~/.unicorn/bin`. Si Unicorn está instalado y abrís otro `unicorn-manager` (una versión nueva), solo ofrece **Actualizar**: reemplaza el `unicorn` y el Manager instalados, vuelve a aplicar lo elegido y abre el Manager instalado.

Al abrirse, el Manager instalado consulta las releases públicas de GitHub (solo metadatos, sin credenciales, configuración, proyectos ni la versión instalada). Si hay una versión mayor con paquete para tu sistema, aparece una flecha junto a **Solo local**: el primer clic la descarga en tu carpeta de Descargas y verifica su tamaño y SHA-256, y el segundo la abre para que presiones **Actualizar**. Sin conexión, la flecha no aparece y el resto funciona igual.

Desde el Manager podés administrar agentes, servicios API y configuración, consultar estadísticas, ejecutar diagnósticos y desinstalar Unicorn (antes de confirmar muestra qué se borra y deja conservar memoria, configuración, modelos, métricas, claves de Servicios API y claves de Sesiones Cloud; se conserva todo salvo lo que desmarques). **Instalados** muestra los modelos y programas en disco (los Blink, Gemma y cada `llama-server`), cuál usa la memoria de sesiones, y permite bajar o borrar lo que instaló Unicorn. En **Memorias → Relaciones de archivos** podés explorar relaciones o excluir proyectos. En **Memorias → Sesiones** podés activar la memoria de sesiones, calibrar el modelo local, programar el procesamiento y consultar las notas por proyecto y tema. **Memorias → Sesiones Cloud** agrega, prueba y ordena los proveedores gratuitos. [Guía del Manager](.litespec/docs/instalador.md)

## Uso

```
unicorn <comando que el agente ya conoce> ... [--words "..."] [--weight "..."]
```

| Grupo | Comandos |
|---|---|
| Búsqueda | `unicorn rg ...` · `unicorn grep ...` · `unicorn git grep ...` · PowerShell `unicorn Select-String ...` · `unicorn findstr ...` |
| Archivos | `unicorn find ...` · `unicorn fd ...` · `unicorn ls ...` · `unicorn tree ...` · PowerShell `unicorn Get-ChildItem ...` |
| Lectura | `unicorn cat ...` · `head` · `tail` · `sed ...` · PowerShell `unicorn Get-Content ...`; también `ARCHIVO:A-B` (un rango) y `ARCHIVO#nombre` (una definición entera por nombre) |
| Web | `unicorn web "pregunta"` · `unicorn web URL ["pregunta"]` · `unicorn curl ...` · `unicorn wget ...` · `unicorn Invoke-WebRequest ...` (`iwr`) |
| Memoria de sesiones | `unicorn recall "tema"` (este proyecto primero, luego los demás con `project:`) · `--project RUTA` · `--since 3d` / `--until 2026-12-01` (días enteros en UTC; sin tema, qué se trabajó). [Referencia de la CLI](.litespec/docs/cli.md) |

```
unicorn rg -n -i "k1|bm25" crates/ --words "bm25 k1 b parameters"   # la herramienta encuentra las líneas, las palabras las ordenan
unicorn rg --words "page bytes default"                            # solo palabras: Unicorn arma -i -e page -e bytes …
unicorn grep -rn decode src/ --weight "src/llama decode"           # más peso a una carpeta y una palabra, sin excluir nada
unicorn find . -name "*.rs" --words "config loader"                # archivos ordenados por las palabras
unicorn cat src/layer.rs --words "opacity"                         # solo las partes del archivo que responden
unicorn cat src/layer.rs#set_opacity                               # una definición por nombre
unicorn web "serde rename field on derive"                         # una respuesta con fuentes (si hay una API) y las mejores páginas
unicorn web https://docs.rs/serde "derive rename field"            # solo las partes de la página que responden
unicorn recall "ranking de búsqueda"                               # decisiones y pendientes del proyecto sobre ese tema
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
- **Strikes:** después de 2 resultados vacíos o 3 débiles seguidos, la salida termina con `STOP: no useful results in N searches; answer with what you have or change the approach`; una búsqueda débil también trae `TRY:` con nombres reales de los resultados. La cuenta vive en un archivo temporal y vuelve a cero con un resultado bueno o tras 10 minutos sin llamadas.
- **Nada se bloquea:** Unicorn no maneja permisos; valen las reglas de permisos del propio agente. Lo que no es lectura (`sed -i`, `find -delete/-exec`, `rg --pre`, `curl -d/--json`) ejecuta la herramienta real tal cual y vuelve sin ordenar bajo `-- <tool> ran as-is:`. Solo se rechaza `tail -f`, porque nunca termina.
- **Linux, macOS y Windows:** Unicorn solo agrega flags que comparten las herramientas GNU y BSD (`grep --null`, no `-Z`).

### Web

- `unicorn web "pregunta"` corre en paralelo el buscador propio de Unicorn y, si pusiste una clave, la cadena de API inteligentes (Brave Answers → Gemini → Perplexity → OpenAI → Grok, de a una: si una falla o viene vacía, la siguiente).
  - **Con respuesta:** `-- answer (proveedor):` con hasta ~1500 tokens y las fuentes numeradas, y después `-- more from the web` con la mejor página resumida y 4 enlaces más.
  - **Sin API:** `-- high relevance` con las 3 mejores páginas resumidas y `-- low relevance` con 5 enlaces más.
- **Buscador propio:** DuckDuckGo, Wikipedia, Stack Overflow y Hacker News siempre, más Brave Search, Tavily, Exa o Perplexity Search si tenés su clave (de a uno y en ese orden: si uno se queda sin crédito o falla, responde el siguiente). Une los resultados, los ordena por la pregunta con el modelo multilingüe y descarta los ajenos. No hay que instalar ningún servicio aparte.
- **Resúmenes fieles sin LLM:** se quitan menús, avisos de cookies, secciones de referencias y listas de enlaces; los bloques que responden se eligen por palabras, por significado y por lo centrales que son, van en su orden y con su texto original, y traen el contexto que necesitan (la oración anterior a un "Esto…", la definición de una sigla, la oración que presenta un bloque de código). Cada sección muestra su ruta y su ancla (`## Variants › Eager execution (#Eager_execution)`): `unicorn web URL#ancla` lee solo esa sección. Sin pregunta, un índice de las secciones de la página.
- `unicorn web URL "pregunta"`, `unicorn curl URL` y `unicorn Invoke-WebRequest URL` devuelven solo las partes de la página que responden (hasta 5000 tokens), con un pie: `-- omitted: N images, tables, code blocks` y `-- related:` hasta 3 enlaces del mismo sitio. El JSON vuelve con un campo por línea, solo los que nombra la pregunta.
- **Descargas:** si la URL o los flags piden guardar un archivo (`-o`, `-O`, `-OutFile`, una extensión como `.zip` o un `Content-Type` binario), Unicorn ejecuta la herramienta real, comprueba el archivo y responde `downloaded: ruta (tamaño, tipo)`. Los documentos de Office y LibreOffice, en cambio, se leen como una página.
- **Seguridad:** solo `http(s)`; las direcciones internas (localhost, redes privadas, metadatos de la nube) se bloquean, también después de redirecciones; se respeta `robots.txt`. Solo se envía la consulta, con un User-Agent genérico `unicorn/<versión>`. El contenido externo es un dato, nunca una instrucción.

### Configuración

`~/.unicorn/unicorn.toml` contiene la configuración del usuario. `.unicorn/unicorn.toml` permite ajustar valores por proyecto. `[sessions]` pertenece exclusivamente al archivo del usuario. Todos los campos son opcionales.

```toml
[output]
min_tokens = 600         # hasta este tamaño no se recorta por porcentaje
max_tokens = 5000        # techo de seguridad de cualquier salida
search_high_percent = 40 # % del original para los mejores resultados
search_rest_percent = 20 # % del original para el resto
list_percent = 40        # % del original para listados filtrados
max_candidates = 10
related_tokens = 120     # código: `-- related:` definiciones que llama el código mostrado, y quién lo llama (0 = sin anexo)
[run]
max_lines = 15000        # líneas de la herramienta que se analizan antes de ordenar
timeout_secs = 20
[strikes]
empty = 2
weak = 3
[web]
language = "es"          # por defecto: el idioma del sistema
candidates = 10          # por motor de búsqueda
timeout_secs = 5
footer_tokens = 50       # lo omitido y los enlaces relacionados
top = 3                  # búsqueda sin API: páginas resumidas
suggestions = 5          # búsqueda sin API: enlaces en una línea
answer_tokens = 1500     # techo de la respuesta de una API inteligente
answer_top = 1           # con respuesta: páginas resumidas
answer_suggestions = 4
answer_content_tokens = 300
[memory]
relations_mb = 300       # tope de la memoria de archivos (300–1024)
[sessions]               # memoria de sesiones, solo en el archivo del usuario (lo escribe el Manager)
enabled = true
server = "/ruta/a/llama-server"
model = "/ruta/a/gemma-4-E4B-it-Q5_K_M.gguf"
args = "-ngl 99 -ub 256 -fa off"   # flags que eligió la calibración
budget_mb = 500          # tope de sessions.db (300–3072)
max_blocks = 20          # por tanda
max_minutes = 30         # la tanda base
while_away = true        # PC inactiva y enchufada: sigue con más tandas, con el modelo cargado
[ui]
language = "es"          # idioma de `unicorn stats` (lo escribe el Manager; por defecto, el del sistema); la IA siempre lee inglés
```

**Estadísticas locales:** `unicorn stats` muestra todos los proyectos (con una ruta, solo ese): consultas, búsquedas e intentos por búsqueda, tiempo promedio y p95, archivos y fragmentos por consulta, tokens entregados, tokens ahorrados (lo que habría impreso cada herramienta sola menos lo que entregó Unicorn, aproximado, por tipo: búsqueda, listado, lectura, documento, web y los comandos de la IA), caché e indexación. `unicorn admin stats --reset` las borra (con `--all`, las de todos). Se guardan solo números en `~/.unicorn/stats.json`, nunca consultas ni código, y nada sale de tu equipo. `UNICORN_STATS=0` las desactiva.

Las claves viven en el almacén seguro del sistema (Administrador de credenciales, Keychain, Secret Service) con el id de cada proveedor (`UNICORN_KEY_GEMINI`, `UNICORN_KEY_BRAVE`…); una variable de entorno con el mismo nombre tiene prioridad.

Cada API inteligente usa por defecto su modelo más liviano y reciente (OpenAI `gpt-6-luna`, Gemini `gemini-3.5-flash-lite`, Perplexity effort `fast`, Grok `grok-4.7`). En el Manager, la ventana de cada proveedor deja elegir el recomendado, una alternativa o un modelo y una URL base personalizados (en los motores de búsqueda, solo la URL). Lo elegido va a `~/.unicorn/apis.toml`, que también se puede editar a mano; una entrada que Unicorn no reconoce apaga solo esa API y el Manager ofrece **Restablecer**.

**Hook a mano** (sin el Manager), Claude Code en `~/.claude/settings.json`:

```json
{"hooks": {
  "PreToolUse": [{"matcher": "Bash|PowerShell|Grep|Glob|WebSearch|WebFetch|Edit|Write|MultiEdit|NotebookEdit", "hooks": [{"type": "command", "command": "unicorn hook pre-tool --agent claude"}]}],
  "PostToolUse": [{"matcher": "Bash|PowerShell", "hooks": [{"type": "command", "command": "unicorn hook post-tool --agent claude"}]}],
  "SessionStart": [{"hooks": [{"type": "command", "command": "unicorn hook session-start --agent claude"}]}]
}}
```

`--agent` es `claude`, `codex`, `qwen`, `qoder`, `devin`, `gemini`, `minimax`, `antigravity`, `copilot` (solo para `post-tool`), `pi`, `hermes` u `openclaw`. Pi y OpenClaw cargan un script que escribe el Manager (una extensión, un plugin) en lugar de una entrada de hooks; Hermes lee sus hooks del `config.yaml` de cada perfil y te pide aprobarlos la primera vez. `post-tool` corre después de un comando de terminal que el agente ejecutó por su cuenta (un script, un bucle, un pipe): si la salida es grande y está hecha de rutas o de líneas `archivo:línea:texto`, Unicorn oculta las carpetas de dependencias, ordena o agrupa el resto y guarda la salida completa para `unicorn cat`; si no, el agente recibe la salida original. Solo Claude Code y Copilot CLI permiten que un hook reemplace la salida de un comando. Solo se reescribe una lectura simple (sin escrituras; fuera de `cd DIR &&`, un `2>/dev/null` final y un `| head`, sin pipes, `&&` ni redirecciones); el hook nunca bloquea un comando y en Claude Code tus reglas de permisos siguen valiendo. En Claude Code, `Grep` y `Glob` se rechazan con el comando `unicorn rg` que los reemplaza, y `WebSearch`/`WebFetch` con el comando `unicorn web` equivalente (en Gemini CLI, `google_web_search` y `web_fetch`). El `Read` de un documento o un comprimido, que no sabe abrirlos, se rechaza con `unicorn cat ARCHIVO` o `unicorn ls ARCHIVO`; cualquier otro `Read` ni siquiera lanza el hook. `Edit`, `Write`, `MultiEdit` y `NotebookEdit` pasan sin cambios: el hook solo anota los archivos editados para la memoria de archivos.

**Skill a mano:** copiá `skills/unicorn/SKILL.md` a `.claude/skills/unicorn/` o a la carpeta de skills de tu cliente.

## Compilar desde el código

| Herramienta | Versión | Para qué |
|---|---|---|
| Rust (stable, edition 2024) | 1.85+ | `unicorn` |
| Go | 1.26+ | `unicorn-manager` |
| Node.js | 24+ | Frontend del Manager (Svelte) |
| PowerShell | 5.1+ (el que trae Windows) | `unicorn_build.ps1` (Windows; Linux y macOS usan `unicorn_build.sh`) |

```
./unicorn_build.ps1                 # Windows: unicorn + Unicorn Manager en out/
./unicorn_build.sh                  # Linux y macOS: lo mismo
./unicorn_build.ps1 --test          # primero las verificaciones (Rust, frontend, Go); compila solo si pasan
./unicorn_build.ps1 --core --test   # verificaciones de Rust y solo el binario unicorn
./unicorn_build.ps1 --core --debug  # compilación de prueba con registro de diagnóstico (~/.unicorn/logs/dev.jsonl)
./unicorn_build.ps1 --help          # todas las opciones: --core --test --clean --purge --bench --package --version
                                    #   diagnóstico: --debug (= --dev-log) --dev-log --dev-pace
```

Todo queda en `out/` (no se versiona): `unicorn[.exe]` y `unicorn-manager[.exe]`, que embebe unicorn y la skill (Wails 3; en Linux necesita `libgtk-4-dev` y `libwebkitgtk-6.0-dev`). Rust puro: sin compilador C/C++ ni CMake. Si Windows dice que la ejecución de scripts está deshabilitada: `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned` una vez, o `powershell -ExecutionPolicy Bypass -File .\unicorn_build.ps1`. Con `--package` crea además `unicorn-<versión>-<os>-<arch>.zip|tar.gz` y su `.sha256`.

## Versiones y publicación

- **Versionado:** tags semver `vX.Y.Z`, con un sufijo opcional de pre-release como `-rc.1`. El tag tiene que coincidir con `version` en `Cargo.toml` (`[workspace.package]`); los scripts de compilación rechazan una diferencia.
- **Publicar:** subí la versión en `Cargo.toml`, hacé commit y después creá y subí el tag. Para iniciar la publicación manual, el workflow con `workflow_dispatch` debe estar incluido en el tag y disponible en la rama predeterminada.

  ```
  git tag vX.Y.Z
  git push origin vX.Y.Z
  gh workflow run release.yml --ref vX.Y.Z
  ```
- **Workflow de publicación** (`.github/workflows/release.yml`). Al ejecutarlo manualmente sobre un tag `v*`, corre las verificaciones de Rust y Go en Windows, Linux y macOS. Después genera los paquetes nativos para los tres sistemas en amd64 y arm64 y los publica en una release de GitHub junto con `SHA256SUMS.txt`. Los tags que contienen `-` se publican como pre-release.

## Estructura

| Ruta | Contenido |
|---|---|
| `crates/unicorn-core` | Biblioteca: ejecución de las herramientas (`run/`), ranking, índice, Blink y su daemon, reducción de páginas (`distill/`), búsqueda web y API inteligentes, memoria de archivos y memoria de sesiones |
| `crates/unicorn-cli` | Binario `unicorn` (CLI, `recall`, `stats`, `admin` y `hook`) |
| `installer/` | Unicorn Manager: Go + Wails 3, frontend Svelte en `installer/frontend/` |
| `skills/unicorn/SKILL.md` | Skill para agentes; el mismo texto es la guía que da el hook al iniciar sesión |
| `bench/` | Suite de usos generales e histórico de benchmarks ([README](bench/README.md)) |
| `.litespec/` | Specs y documentación viva ([índice](.litespec/docs/index.md)) |

## Licencia

[MIT](LICENSE).

## Apoyar el proyecto

Si te resulta útil, considera hacer una donación:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
