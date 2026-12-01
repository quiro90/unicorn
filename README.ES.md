# Unicorn

[English](README.md) | Español

🦄 **Menos tokens. Más contexto. Un poco de magia.**

**Unicorn** (Unified Navigation, Indexing, Context Optimization & Retrieval Network) es una herramienta de línea de comandos escrita en Rust y un servidor MCP local. Ayuda a los agentes de programación con IA a aprovechar su presupuesto de tokens. Cada búsqueda devuelve **fragmentos originales ordenados por relevancia**, y vos podés ajustar cuánto texto recibe el agente.

Unicorn combina búsqueda léxica y análisis estructural para encontrar código y documentación en tu proyecto. Si activás los embeddings locales, la búsqueda pasa a ser híbrida y también tiene en cuenta el significado de la consulta. Además, podés buscar en las fuentes web y los servidores MCP que elijas.

Unicorn funciona con cualquier modelo de agente y puede usarse sin un LLM generativo. La búsqueda local funciona sin conexión y no requiere servicios en la nube.

- **Búsqueda léxica por defecto:**
  - BM25F;
  - símbolos (tree-sitter para Rust, C# y Dart);
  - ruteo de consultas;
  - informe de cobertura;
  - familias de archivos para flujos que abarcan varios archivos.
- **Motor semántico local opcional** (CPU):
  - **potion**: rápido y liviano (~32 MB).
  - **Qwen3-Embedding 0.6B**: mejores resultados, pero requiere un PC más potente (639 MB).

  No vectoriza el repositorio: solo los mejores candidatos léxicos, con caché y un tope de 15 s.
- **Integración con agentes:** MCP (`unicorn mcp`) y/o skill para 14 clientes: Claude Code, Codex, GitHub Copilot, Cursor, OpenCode, Gemini CLI, Qwen Code, Antigravity y otros.
- **Seguro por defecto:** `.env*`, claves y certificados nunca aparecen en los resultados.

> **Experimental (v0.1.2).** Verificado en Windows. Linux y macOS los compila el CI, pero no se probaron en máquinas reales.

## Instalación

1. Descarga el paquete de tu sistema desde [GitHub Releases](https://github.com/quiro90/unicorn/releases): `unicorn-<versión>-<os>-<arch>.zip` (Windows) o `.tar.gz` (Linux y macOS).
   - En los nombres, `darwin` es macOS, `amd64` es x64 y `arm64` es ARM64 (incluido Apple Silicon).
   - Verifica la descarga con `SHA256SUMS.txt`.
2. Cierra los agentes que vas a configurar y ejecuta `unicorn-installer`. El asistente pregunta:
   1. idioma;
   2. alcance: este proyecto o todos;
   3. clientes;
   4. skill, MCP o ambos;
   5. motor: Qwen, potion o ninguno.
3. Abre una terminal nueva y comprueba con `unicorn status`.

El instalador deja:

- `~/.unicorn/bin/unicorn`, agregado al PATH de usuario;
- `~/.unicorn/config.toml`;
- el modelo elegido en `~/.unicorn/models/`, descargado de una revisión fija de Hugging Face y verificado con sha256;
- la skill y la entrada MCP de cada cliente. En cada archivo MCP escribe solo la entrada `unicorn`, con un respaldo `.bak-unicorn`.

También detecta:

- los perfiles de Claude (`CLAUDE_CONFIG_DIR`, `~/.claude*`);
- las carpetas de configuración de otros clientes: `CODEX_HOME`, `COPILOT_HOME`, `QWEN_HOME` y `GEMINI_CLI_HOME`.

Volver a ejecutarlo actualiza la instalación. Si detecta instalaciones previas, ofrece **Desinstalar todo**.

Sin preguntas:

```
unicorn-installer --yes --lang es --scope user --clients "Claude Code,Codex" --components skill,mcp --engine potion
```

| Flag | Uso |
|---|---|
| `--scope project\|user`, `--project <ruta>` | Dónde van la skill y el MCP |
| `--clients <a,b>`, `--components skill,mcp` | Qué agentes y qué instalar |
| `--engine qwen\|potion\|none`, `--rerank` | Motor semántico (`--rerank` también descarga el reranker de Qwen) |
| `--other-mcp yes\|no`, `--brave` | Experimental: usar los servidores MCP de tus clientes como fuentes de búsqueda (por defecto `no`); activar Brave Search (pide la API key y la guarda solo en el almacén seguro del sistema; con `--yes` se toma de `UNICORN_KEY_BRAVE`). Las fuentes web gratuitas siempre están activas |
| `--no-path` | No modifica el PATH |
| `--uninstall` | Quita todo |
| `--yes` | No hace preguntas |
| `--plain` | Sin interfaz de terminal (TUI) |
| `--version` | Versión del instalador |

## Uso

```
unicorn search "token budget build_context"          # por concepto + identificadores probables
unicorn def setOpacity                                # dónde se declara un nombre (cualquier lenguaje)
unicorn refs setOpacity                               # dónde se usa (palabra completa), una línea por uso
unicorn search --regex "MAX_RETRIES|retry_delay ="   # fija un valor por su nombre probable (-w -i -F como en rg)
unicorn search "renovar sesión vencida" --mode hybrid # con motor semántico
unicorn files "*explore*"                             # archivos por nombre, de cualquier tipo (como fd)
unicorn read src/layer.rs:14                          # la definición entera que contiene la línea 14
unicorn read docs/guia.md#Instalación                 # solo esa sección
unicorn map                                           # árbol compacto del proyecto
unicorn index && unicorn status                       # índice opcional; status muestra SEMANTIC: qwen|potion|none
unicorn mcp                                           # servidor MCP por stdio
```

Unicorn compara palabras; no entiende la pregunta. Conviene buscar con las palabras que tendría el código (identificadores, constantes) y fijar el valor por nombre o con `--regex`. Un motor semántico ayuda con las paráfrasis, pero solo reordena los mejores candidatos léxicos.

Salida de muestra:

```
STATUS: ok  FRAGMENTS: 6/11
[1] tests/fixtures/basic/src/layer.rs:13-16 Layer::set_opacity (method) high [layer,opacity]
13     /// Cambia la opacidad de la capa (0.0 a 1.0).
14     pub fn set_opacity(&mut self, opacity: f32) {
15         self.opacity = opacity.clamp(0.0, 1.0);
16     }
[2] tests/fixtures/basic/README.md:15-17 Demo > Capas (section) high [layer,opacity]
17: Cada layer tiene una opacity entre 0.0 y 1.0. Use `set_opacity` para cambiarla.
[3] tests/fixtures/basic/src/layer.rs:1-6 Layer (struct) high [layer,opacity]
3: pub struct Layer {
5: pub opacity: f32,
```

Por defecto una búsqueda *ubica*: una línea por resultado con sus líneas coincidentes (`n: texto`, como `rg -n`), ordenadas por relevancia, en hasta 2 000 caracteres; solo el primero, si es fuerte, muestra código (a lo sumo 20 líneas). Después `unicorn read ruta:a-b` muestra solo la parte que hace falta, y repetir la misma búsqueda trae los siguientes (`MORE: n`). `STATUS: weak` indica que solo hay coincidencias débiles (lo más parecido, no evidencia) y `STATUS: empty` que nada contiene esas palabras. `--detail auto|fragments|full` trae más código y, con `full`, la cabecera completa (`QUERY`, `ROUTE`, `CHARS`, `LOW`/`CUT`…). `COVERAGE` (aparece si algún término no quedó cubierto) cuenta, por término, los fragmentos donde se ve (`✓2`) y los que lo tienen solo en lo no mostrado, refs o líneas recortadas (`ref1`); `término ✗` indica que esa parte de la consulta no quedó cubierta. Un fragmento largo que no cabe (o, con `--regex`, con coincidencias dispersas) llega como extracto: las líneas que coinciden con dos de contexto, sus números reales y `…` donde se saltan líneas. Una búsqueda de texto floja agrega `TRY:` con nombres reales del código parecidos a los términos, y un nombre exacto también encuentra constantes (`const`/`static`) con sus vecinas.

`unicorn search --help` agrupa los flags igual que esta tabla.

| Flag de `search` | Por defecto | Uso |
|---|---|---|
| `"palabras"` o `--query`, `--regex P` | | Palabras (ordenadas por relevancia) o un patrón regex, no los dos. `--mode semantic\|hybrid` con motor semántico |
| `--kind fn\|type\|const\|doc\|text` | todo | Solo fragmentos de esos tipos (repetible o con coma). `const` arma además un fragmento por bloque de constantes que coincide, también las de clase, y cuenta las cabeceras de archivos de código; `doc` = secciones Markdown; `text` = ventanas sin tipo |
| `--must T`, `--not T` | — | Solo fragmentos que contienen `T` / quitar los que lo contienen (repetible o con coma; mismas reglas de tokens que `COVERAGE`). Con índice, `--must` también reduce los archivos leídos. Un filtro que vacía la búsqueda igual muestra `FILTER` |
| `--near RUTA[:LÍNEA]` | — | Lo que estás mirando: los identificadores de esa definición se suman a la consulta con bajo peso (en `EXPANDED`, también en `snake_case` para cruzar lenguajes), el código que los nombra sube y siembra el grafo. Ese fragmento no se entrega salvo que coincida |
| `--path P` | `.` | Desde dónde buscar: cualquier carpeta, también fuera del proyecto (repetible) |
| `--include G`, `--exclude G` | todo, nada | Solo esto / todo menos esto, con sintaxis de `.gitignore`: `dir/` = esa carpeta en cualquier nivel con todo su contenido, `./dir` o `a/b` = esa ruta desde la raíz, `*.md` = patrón de archivos. Repetibles o con coma (`\,` es una coma literal); también rutas absolutas y `\`. Se combinan (`--include src/ --exclude "*.g.dart"`). Los directorios excluidos no se recorren. `FILTER:` muestra lo aplicado, cuánto dejó fuera y los patrones sin coincidencias |
| `--prefer G` | — | Sube los resultados de esas rutas sin quitar nada (mejor una carpeta acotada) |
| `--no-hidden` | — | Omite los archivos ocultos |
| `--regex P` con `-w`, `-i`, `-F` | | Palabra completa, sin mayúsculas, texto literal, como en `rg`; `^`/`$` anclan a cada línea; `--regex` repetido = alternativas |
| `--max-chars N` | 2000 (`locate`), 6000 | Presupuesto de salida en caracteres, nunca se supera (`--max-tokens` sigue andando) |
| `--detail locate\|auto\|refs\|fragments\|full` | locate | Cuánto contenido entregar |
| `--offset N`, `--fresh` | 0 | Repetir la misma búsqueda entrega la página siguiente y, cuando no queda nada, vuelve a empezar con un aviso; `--fresh` reinicia |
| `--timeout S` | 60 | Segundos de la búsqueda de contenido (`0` = sin tope); al vencerse, lo leído con `STATUS: partial` |
| `--format compact\|json` | compact | JSON con `schema_version` |
| `--web a,b`, `--mcp x,y` | — | Buscar también en esas fuentes externas (ver abajo) |
| `--min-score F`, `--no-synonyms`, `--stem`, `--prf`, `--no-index`, `--max-files`… | | Avanzado: umbral de relevancia (`0` muestra todo), expansión de la consulta, búsqueda sin índice, cantidades |

**`unicorn files PATRÓN`** busca archivos por nombre o ruta, de cualquier tipo (también binarios y grandes), sin leer contenido: un glob (`*explore*`) o palabras partidas como identificadores (`file explorer` → `FileExplorer.exe`). Lista ruta, tamaño, fecha y `text`/`binary`/`large`/`dir`; acepta `--path`, `--include`, `--exclude`, `--limit N` (50) y `--timeout S` (30, después `STATUS: partial`). Los sensibles nunca aparecen.

**`unicorn read REF`** devuelve solo la parte que pedís de un archivo, una página o un recurso MCP:

| Ref | Devuelve |
|---|---|
| `archivo` | el archivo (con `--query`, sus secciones relevantes) |
| `archivo:150` | la definición o sección Markdown entera que contiene la línea 150 (±20 líneas si no hay) |
| `archivo:100-115` | esas líneas exactas |
| `archivo#nombre` | esa definición o la sección Markdown con ese título |

Dentro de un archivo, un `#nombre` o una página: `--query palabras` o `--regex P` (no los dos), `--must`/`--not`; un `:línea` exacto no lleva ninguno. `--max-chars` pone el tope y `NEXT: archivo:a-b` dice desde dónde seguir. La referencia de una búsqueda (`ruta:a-b`) se pasa tal cual.

### Fuentes externas

Unicorn solo sale a la red si nombrás una fuente. Con `--web` o `--mcp` busca **solo** en lo que nombrás; para sumar el proyecto, agregá `--path .`.

```
unicorn sources                                        # qué se puede buscar (--refresh, --clear)
unicorn search "oauth refresh" --web wikipedia,stackoverflow
unicorn search "error de login" --mcp jira --path .    # servidor MCP + proyecto, fusionados
unicorn read web:https://example.org/guia --query "vencimiento del token"
```

- **Web (sin claves):** wikipedia, stackoverflow, github (repos e issues), hackernews, arxiv, crates, npm, pypi (nombre exacto) y ddg (best effort). **Brave Search** (experimental) es opcional y necesita tu API key, que pide el instalador.
- **MCP (opcional):** los servidores locales (stdio) que ya tenés configurados en tus clientes (Claude Code, Codex, Cursor…). Unicorn arranca el mismo servidor con la misma definición (expande `${VAR}`) y solo usa sus herramientas de búsqueda y lectura, nunca las que escriben. Nunca pide logins; los conectores remotos con OAuth quedan como no disponibles.
- **Keys:** se guardan en el almacén seguro del sistema (Credential Manager, Keychain o Secret Service) con un id como `UNICORN_KEY_BRAVE`. `sources.toml` guarda solo ese id. Una variable de entorno con ese nombre tiene prioridad.
- **Seguridad:** solo contenido de texto por `http(s)`. Se bloquean las direcciones internas (localhost, redes privadas, metadatos de la nube), también tras un redirect, y se respeta `robots.txt`.
- **Salida:** el ranking, el presupuesto y las refs de siempre, más `SOURCES: local ✓2 · wikipedia ✓3 · jira ✗ timeout`. Si una fuente falla, la búsqueda sigue; tras fallos repetidos, la fuente se desactiva hasta `unicorn sources --refresh`.
- **`read`:** quita scripts y navegación y devuelve solo las secciones relevantes a `--query` (o que coinciden con `--regex`). También sirve para archivos locales y para refs `mcp:<server>:<id>`.
- **Privacidad:** solo se envía la consulta, con un User-Agent genérico `unicorn/<versión>`. Los resultados y las páginas se guardan en caché y se indexan en `~/.unicorn/tmp/sources.db`. El contenido externo es dato, nunca instrucciones.
- **Configuración:** `~/.unicorn/sources.toml`, y `.unicorn/sources.toml` por proyecto, que tiene prioridad:

```toml
web = ["wikipedia", "stackoverflow"]   # fuentes web activas (por defecto: todas las gratuitas)
language = "es"                        # por defecto: el idioma del SO
[keys]
brave = "UNICORN_KEY_BRAVE"            # id en el almacén seguro, nunca la key
[limits]
candidates = 10                        # por fuente
timeout_s = 5
[mcp]                                  # si está, solo se ofrecen los servidores listados
[mcp.jira]                             # usa la definición de tu cliente
[mcp.jira.env]
JIRA_TOKEN = "key:UNICORN_KEY_JIRA"    # opcional: tomar el token del almacén seguro
```

**MCP a mano** (sin el instalador):

- **Claude Code:** `claude mcp add unicorn -- unicorn mcp`.
- **Codex:** agrega a `~/.codex/config.toml` la tabla `[mcp_servers.unicorn]`, con `command = "unicorn"` y `args = ["mcp"]`.
- **VS Code / Copilot:** agrega a `.vscode/mcp.json` `"servers": {"unicorn": {"type": "stdio", "command": "unicorn", "args": ["mcp"]}}`.

**Skill a mano:** copia `skills/unicorn/SKILL.md` a `.claude/skills/unicorn/` o a la carpeta de skills de tu cliente.

## Compilar desde el código

| Herramienta | Versión | Para |
|---|---|---|
| Rust (stable, edición 2024) | 1.85+ | `unicorn` |
| Go | 1.25+ | `unicorn-installer` |
| PowerShell | 7.3+ | `installer/scripts/build.ps1` |
| Compilador C/C++, CMake, libclang | — | Solo para los motores semánticos (llama.cpp). En Windows: MSVC y `LIBCLANG_PATH` con la carpeta de `libclang.dll` |

```
cargo build --release                         # binario léxico, sin dependencias nativas
cargo build --release --features embeddings   # con potion y Qwen
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

cd installer && go test ./... && go vet ./...

# Instalador completo para este sistema (unicorn con motores + skill embebidos)
pwsh -File installer/scripts/build.ps1 [-Version v0.1.2] [-Package] [-TargetDir target] [-CMakeDir <dir>] [-LibClangPath <dir>]
```

`build.ps1` deja `installer/dist/unicorn-installer[.exe]`. Con `-Package` genera además `unicorn-<versión>-<os>-<arch>.zip|tar.gz` y su `.sha256`. `installer/payload/` e `installer/dist/` no se versionan.

## Versiones y publicación

- **Versionado:** semver con tags `vX.Y.Z` y un sufijo opcional para versiones preliminares, como `-rc.1`. El tag tiene que coincidir con `version` de `Cargo.toml` (`[workspace.package]`); si no coincide, `build.ps1` lo rechaza.
- **Publicar:** sube la versión en `Cargo.toml`, haz commit, crea el tag y súbelo:

  ```
  git tag v0.1.2
  git push origin v0.1.2
  ```
- **CI** (`.github/workflows/release.yml`):
  - **En cada push y PR:** `cargo fmt`, `clippy -D warnings`, `cargo test`, `go vet` y `go test`, en Windows, Linux y macOS.
  - **En un tag `v*`:** compila de forma nativa para windows, linux y darwin, cada uno en amd64 y arm64 (llama.cpp no se compila de forma cruzada). Después publica un GitHub Release con los paquetes y `SHA256SUMS.txt`. Los tags con `-` se publican como versiones preliminares.

## Estructura

| Ruta | Contenido |
|---|---|
| `crates/unicorn-core` | Biblioteca: recuperación, ranking, índice, motores semánticos, armado del contexto |
| `crates/unicorn-cli` | Binario `unicorn` (CLI + MCP) |
| `installer/` | Instalador en Go |
| `skills/unicorn/SKILL.md` | Skill para agentes (plantilla con marcadores de motor) |
| `bench/` | Kit portable de medición con agentes ([README](bench/README.md)) |
| `.litespec/` | Specs y documentación viva ([índice](.litespec/docs/index.md)) |

## Licencia

[MIT](LICENSE).

## Apoyar el proyecto

Si te resulta útil, considera hacer una donación:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
