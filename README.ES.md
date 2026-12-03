# Unicorn

[English](README.md) | Español

🦄 **Menos tokens. Más contexto. Un poco de magia.**

**Unicorn** (Unified Navigation, Indexing, Context Optimization & Retrieval Network) es una herramienta de línea de comandos escrita en Rust y un servidor MCP local. Ayuda a los agentes de programación con IA a aprovechar su presupuesto de tokens: el agente sigue usando las herramientas que ya conoce (`rg`, `grep`, `find`, `cat`, `sed`, `Select-String`, `curl`…) con `unicorn` delante, y recibe los resultados **ordenados por relevancia**, con el código alrededor de los mejores y un tope fijo de cuánto texto vuelve.

Unicorn funciona con cualquier modelo de agente y puede usarse sin un LLM generativo. La búsqueda local funciona sin conexión y no requiere servicios en la nube.

- **Las herramientas de siempre, ordenadas:** Unicorn ejecuta la herramienta real con tus argumentos (sin shell) y ordena su salida con BM25F, símbolos (tree-sitter para Rust, C# y Dart), un bono a las definiciones y la proximidad de los términos. Si la herramienta no está instalada, responde un motor interno de la misma forma.
- **Etapas con tope:** `-- high relevance` con los mejores resultados y su código (~800 tokens), `-- low relevance` con el resto en el formato de la herramienta (~1 100 tokens en total), y `-- omitted N files` con lo que no comparte nada con `--words`.
- **`--words` y `--weight`:** lo único que se agrega. Dicen qué se busca, para que Unicorn pueda ordenar; con `--words` solo, Unicorn arma la búsqueda.
- **Web:** `unicorn web` busca y resume páginas; `unicorn curl`/`Invoke-WebRequest` devuelven solo las partes de una página que responden; las descargas y los envíos ejecutan la herramienta real tal cual.
- **Motor semántico local opcional** (CPU): **potion** es rápido y liviano (~32 MB); **Qwen3-Embedding 0.6B** da mejores resultados pero necesita una PC más potente (639 MB). Solo se vectorizan los mejores candidatos léxicos, los vectores quedan en caché y el paso se corta a los 15 s.
- **Integración con agentes:** MCP (`unicorn mcp`, una sola herramienta `unicorn`) y/o una skill para 14 clientes, entre ellos Claude Code, Codex, GitHub Copilot, Cursor, OpenCode, Gemini CLI, Qwen Code y Antigravity.
- **Seguro por defecto:** los comandos que escriben o ejecutan (`find -delete`, `sed -i`, `rg --pre`…) se rechazan, los argumentos nunca pasan por un shell, y los archivos `.env*`, las claves y los certificados nunca aparecen en los resultados.

> **Experimental (v0.2.2).** Verificado en Windows. El CI compila Linux y macOS, pero no se probaron en máquinas reales.

## Instalación

1. Descargá el paquete de tu sistema desde [GitHub Releases](https://github.com/quiro90/unicorn/releases): `unicorn-<versión>-<os>-<arch>.zip` (Windows) o `.tar.gz` (Linux, macOS). `darwin` es macOS, `amd64` es x64 y `arm64` es ARM64, incluido Apple Silicon. Verificá la descarga con `SHA256SUMS.txt`.
2. Cerrá los agentes que quieras configurar y ejecutá `unicorn-installer`. El asistente pregunta:
   1. idioma;
   2. alcance: este proyecto o todos;
   3. clientes;
   4. skill, MCP o ambos;
   5. motor: Qwen, potion (propuesto, también con `--yes`) o ninguno.
3. Abrí una terminal nueva y comprobá la instalación con `unicorn admin status`.

El instalador escribe:

- `~/.unicorn/bin/unicorn`, agregado al PATH del usuario;
- `~/.unicorn/config.toml` (el motor semántico);
- el modelo elegido en `~/.unicorn/models/`, descargado de una revisión fija de Hugging Face y verificado con sha256;
- la skill y la entrada MCP de cada cliente. En el archivo MCP de cada cliente escribe solo la entrada `unicorn` y deja una copia `.bak-unicorn`.

Encuentra los perfiles de Claude (`CLAUDE_CONFIG_DIR`, `~/.claude*`) y las carpetas de configuración de `CODEX_HOME`, `COPILOT_HOME`, `QWEN_HOME` y `GEMINI_CLI_HOME`. Volver a ejecutarlo actualiza la instalación. Si encuentra instalaciones, también ofrece **Desinstalar todo**.

Para instalar sin preguntas:

```
unicorn-installer --yes --lang es --scope user --clients "Claude Code,Codex" --components skill,mcp --engine potion
```

| Flag | Significado |
|---|---|
| `--scope project\|user`, `--project <ruta>` | Dónde van la skill y el MCP |
| `--clients <a,b>`, `--components skill,mcp` | Qué agentes y qué instalar |
| `--engine qwen\|potion\|none`, `--rerank` | Motor semántico; `--rerank` baja además el reranker de Qwen |
| `--brave` | Experimental: activa Brave Search (pide la API key, que queda solo en el almacén seguro del sistema; con `--yes` se lee de `UNICORN_KEY_BRAVE`). Las fuentes web gratuitas están siempre activas |
| `--agents-md` | Agrega también el texto de la skill al `AGENTS.md` del proyecto |
| `--no-path` | No toca el PATH |
| `--uninstall` | Quita todo lo que instaló Unicorn |
| `--yes` | Acepta los valores por defecto sin preguntar |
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
| Web | `unicorn web "consulta"` · `unicorn web FUENTE "consulta"` · `unicorn web URL ["pregunta"]` · `unicorn curl ...` · `unicorn Invoke-WebRequest ...` (`iwr`) |

```
unicorn rg -n -i "k1|bm25" crates/ --words "bm25 k1 b parameters"   # la herramienta encuentra las líneas, las palabras las ordenan
unicorn rg --words "page bytes default"                            # solo palabras: Unicorn arma -i -e page -e bytes …
unicorn grep -rn decode src/ --weight "src/llama decode"           # más peso a una carpeta y una palabra, sin excluir nada
unicorn find . -name "*.rs" --words "config loader"                # archivos ordenados por las palabras
unicorn cat src/layer.rs --words "opacity"                         # solo las partes del archivo que responden
unicorn cat src/layer.rs#set_opacity                               # una definición por nombre
unicorn web https://docs.rs/serde "derive rename field"            # solo las partes de la página que responden
unicorn admin index                                                # índice opcional (admin status, admin eval)
unicorn admin stats                                                # estadísticas locales de uso (--all, --reset)
unicorn mcp                                                        # servidor MCP por stdio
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
- **Relación y omisión:** un archivo tiene relación si comparte una palabra de `--words`, un sinónimo o su raíz (`decoding` = `decode`), una zona o palabra de `--weight`, o (con motor semántico) una similitud alta. Lo que tiene relación va primero; si 2 o más no la tienen, se omiten y se cuentan. Si nada tiene relación, no se omite nada.
- **Strikes:** después de 2 resultados vacíos o 3 débiles seguidos, la salida termina con `STOP: no useful results in N searches; answer with what you have or change the approach`; una búsqueda débil también trae `TRY:` con nombres reales de los resultados. La cuenta vive en un archivo temporal y vuelve a cero con un resultado bueno o tras 10 minutos sin llamadas; es lo único que Unicorn recuerda entre llamadas.
- **No se bloquea nada:** Unicorn es una herramienta de búsqueda y no maneja permisos; el agente le pregunta al usuario cuando corresponde. Lo que no es lectura (`sed -i`, `find -delete/-exec`, `rg --pre`, `curl -d/--json`) ejecuta la herramienta real tal cual y vuelve sin ordenar bajo `-- <tool> ran as-is:`. Solo se rechaza `tail -f`, porque nunca termina.
- **Linux, macOS y Windows:** Unicorn solo agrega flags que comparten las herramientas GNU y BSD (`grep --null`, no `-Z`).

### Web

- `unicorn web "consulta"` elige las fuentes por la forma de la consulta (un mensaje de error → stackoverflow, `dueño/repo` → github, un crate → crates…), lee las dos mejores páginas y las resume; el resto viene como lista.
- Fuentes sin keys: wikipedia, stackoverflow, github (repos, issues y releases por su API), hackernews, arxiv, crates, npm, pypi (nombre exacto) y ddg (mejor esfuerzo). **Brave Search** (experimental) necesita tu API key.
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
[run]
max_lines = 5000         # líneas que se leen de la herramienta
timeout_secs = 20
[strikes]
empty = 2
weak = 3
[web]
language = "es"          # por defecto: el idioma del sistema
sources = ["wikipedia", "stackoverflow"]   # por defecto: todas las gratuitas
candidates = 10          # por fuente
timeout_secs = 5
content_tokens = 600     # texto de la página o de los extractos
footer_tokens = 50       # lo omitido y los enlaces relacionados
[web.keys]
brave = "UNICORN_KEY_BRAVE"   # id en el almacén seguro, nunca la key
[ui]
language = "es"          # idioma de `unicorn admin stats` (lo escribe el instalador); la IA siempre lee inglés
```

**Estadísticas locales:** `unicorn admin stats` muestra, por proyecto (o todos con `--all`), consultas, búsquedas e intentos por búsqueda, tiempo promedio y p95, archivos y fragmentos por consulta, tokens entregados, tokens evitados (estimado: el archivo top de cada búsqueda no leído entero), caché e indexación; `--reset` las borra. Se guardan solo números en `~/.unicorn/stats.json`, nunca consultas ni código, y nada sale de tu equipo. `UNICORN_STATS=0` las desactiva.

Las keys viven en el almacén seguro del sistema (Administrador de credenciales, Keychain, Secret Service) con ese id; una variable de entorno con el mismo nombre tiene prioridad.

**MCP a mano** (sin el instalador):

- Claude Code: `claude mcp add unicorn -- unicorn mcp`.
- Codex: agregá `[mcp_servers.unicorn]` con `command = "unicorn"` y `args = ["mcp"]` a `~/.codex/config.toml`.
- VS Code / Copilot: agregá `"servers": {"unicorn": {"type": "stdio", "command": "unicorn", "args": ["mcp"]}}` a `.vscode/mcp.json`.

El servidor MCP tiene una sola herramienta, `unicorn`, con un parámetro `command` (`rg -i decode src/ --words "batch"`); su descripción es el texto de la skill.

**Skill a mano:** copiá `skills/unicorn/SKILL.md` a `.claude/skills/unicorn/` o a la carpeta de skills de tu cliente.

## Compilar desde el código

| Herramienta | Versión | Para qué |
|---|---|---|
| Rust (stable, edition 2024) | 1.85+ | `unicorn` |
| Go | 1.25+ | `unicorn-installer` |
| PowerShell | 7.3+ | `installer/scripts/build.ps1` |
| Compilador C/C++, CMake, libclang | — | Solo los motores semánticos (llama.cpp). En Windows: MSVC, y `LIBCLANG_PATH` apuntando a la carpeta que contiene `libclang.dll` |

```
cargo build --release                         # binario léxico, sin dependencias nativas
cargo build --release --features embeddings   # con potion y Qwen
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

cd installer && go test ./... && go vet ./...

# Instalador completo para este sistema (unicorn con motores + skill embebida)
pwsh -File installer/scripts/build.ps1 [-Version v0.2.2] [-Package] [-TargetDir target] [-CMakeDir <dir>] [-LibClangPath <dir>]
```

`build.ps1` escribe `installer/dist/unicorn-installer[.exe]`. Con `-Package` crea además `unicorn-<versión>-<os>-<arch>.zip|tar.gz` y su `.sha256`. `installer/payload/` e `installer/dist/` no se versionan.

## Versiones y publicación

- **Versionado:** tags semver `vX.Y.Z`, con un sufijo opcional de pre-release como `-rc.1`. El tag tiene que coincidir con `version` en `Cargo.toml` (`[workspace.package]`); `build.ps1` rechaza una diferencia.
- **Publicar:** subí la versión en `Cargo.toml`, hacé commit y después el tag y el push:

  ```
  git tag v0.2.2
  git push origin v0.2.2
  ```
- **CI** (`.github/workflows/release.yml`):
  - **Cada push y PR:** `cargo fmt`, `clippy -D warnings`, `cargo test`, `go vet` y `go test`, en Windows, Linux y macOS.
  - **Un tag `v*`:** compilaciones nativas para windows, linux y darwin, cada una en amd64 y arm64 (llama.cpp no se compila de forma cruzada). Después publica un GitHub Release con los paquetes y `SHA256SUMS.txt`. Los tags que contienen `-` se publican como pre-release.

## Estructura

| Ruta | Contenido |
|---|---|
| `crates/unicorn-core` | Biblioteca: ejecución de las herramientas (`run/`), ranking, índice, motores semánticos, fuentes web |
| `crates/unicorn-cli` | Binario `unicorn` (CLI, `admin` y MCP) |
| `installer/` | Instalador en Go |
| `skills/unicorn/SKILL.md` | Skill para agentes; el mismo texto es la descripción de la herramienta MCP y el bloque opcional de `AGENTS.md` |
| `bench/` | Kit portable de benchmark con agentes ([README](bench/README.md)) |
| `.litespec/` | Specs y documentación viva ([índice](.litespec/docs/index.md)) |

## Licencia

[MIT](LICENSE).

## Apoyar el proyecto

Si te resulta útil, considera hacer una donación:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
