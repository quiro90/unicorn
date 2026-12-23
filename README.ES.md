# Unicorn

[English](README.md) | Español

🦄 **Menos tokens. Más contexto. Un poco de magia.**

**Unicorn** (Unified Navigation Indexing, Context Optimization & Retrieval Network)  es un **motor de búsqueda y contexto para agentes de IA**. Le da al agente lo que importa de **tu código** y **tus documentos**, para que gaste menos tokens y menos turnos en encontrarlo.

- **Las herramientas de siempre, ordenadas:** el agente usa `rg`, `find` o `cat` con los mismos flags. Unicorn ejecuta la herramienta real (o su motor interno si la herramienta no está, y para documentos y cmdlets simples de PowerShell) y pone primero lo más relevante, con el código y las definiciones que ayudan a entenderlo.
- **Documentos y comprimidos:** lee Word, Excel, PowerPoint y LibreOffice como Markdown, y `.zip`, `.7z` y `.tar.gz` como carpetas, sin extraer nada.
- **Relación de archivos:** aprende qué archivos cambian o se usan juntos y sugiere cuáles mirar.

> **Experimental (v0.5.21).** La integración puede comportarse de forma distinta según el cliente y su versión. Verificado en Windows. El CI compila y prueba en Linux y macOS, pero no se probó en máquinas de uso real.

Un ejemplo real, recortado:

```
$ unicorn rg relations_mb crates/unicorn-core/src --words "relations space limit forget"
-- high relevance (3 of 15 matches in 5 files):
[1] crates/unicorn-core/src/config/mod.rs:120-128 Memory
…
123-pub struct Memory {
124-    /// Tope de `memory/relations.db` en MB.
125:    pub relations_mb: u64,
…
[2] crates/unicorn-core/src/config/mod.rs:135-140 Memory::default
135-    fn default() -> Self {
136-        Self {
137:            relations_mb: 300,
…
```

## Instalación

**Por `npx` (requiere Node.js 18+):**

```
npx @unicornhub/unicorn@latest
```

Cerrá los agentes que quieras configurar, corré el comando para abrir **Unicorn Manager** para tu sistema (publicado en [npm](https://www.npmjs.com/package/@unicornhub/unicorn) con provenance) y seguí el asistente. En Linux, Unicorn Manager requiere `glibc`, GTK 4 y WebKitGTK 6.0.

**O descargándolo desde GitHub:**

1. Descargá el paquete de tu sistema desde [GitHub Releases](https://github.com/quiro90/unicorn/releases) y verificalo con `SHA256SUMS.txt`. `darwin` es macOS, `amd64` es x64 y `arm64` incluye Apple Silicon.
2. Cerrá los agentes que quieras configurar y abrí `unicorn-manager`. El asistente te pide idioma, agentes y accesos directos.

Después de instalar, abrí una terminal nueva y comprobá la instalación con `unicorn admin status`.

Todo se instala solo para tu usuario, en `~/.unicorn`, sin permisos de administrador. El Manager descarga dos modelos de embeddings (~318 MB), agrega `unicorn` al PATH y configura la skill y el hook de cada agente elegido. Desde ahí también cambiás opciones, ves estadísticas, administrás la relación de archivos, actualizás y desinstalás. [Guía del Manager](.litespec/docs/instalador.md)

### Agentes

| Integración | Agentes |
|---|---|
| **Skill y hook:** Unicorn adapta solo las búsquedas y lecturas | Claude Code, Codex, Gemini CLI, Qwen Code, Qoder CLI, Antigravity, MiniMax Code, Devin Local, Pi, Hermes Agent, OpenClaw |
| **Skill y hook parcial:** solo ordena la salida de los comandos ya ejecutados | GitHub Copilot CLI |
| **Solo skill:** si no usa Unicorn por su cuenta, pedile que la lea al empezar | Cursor, OpenCode, Cline, DAEX, Zed |

Algunos piden aprobar el hook o reiniciar; el Manager te avisa al terminar. [Qué hace el hook y cómo instalarlo a mano](.litespec/docs/hook.md)

## Uso

Normalmente los comandos los corre el agente. También podés usarlos vos:

```
unicorn <comando de siempre> ... [--words "..."] [--weight "..."]
```

| Para | Comandos |
|---|---|
| Buscar | `rg`, `grep`, `git grep`, `Select-String`, `findstr` |
| Listar archivos | `find`, `fd`, `ls`, `tree`, `Get-ChildItem` |
| Leer | `cat`, `head`, `tail`, `sed`, `Get-Content`; `ARCHIVO:A-B` (un rango) y `ARCHIVO#nombre` (una definición) |
| Ver el uso | `stats` |

```
unicorn rg decode src/ --words "video frame decoder"    # el patrón encuentra; las palabras ordenan
unicorn rg --words "page bytes default"                 # solo palabras: Unicorn arma la búsqueda
unicorn cat src/layer.rs#set_opacity                    # una definición por su nombre
unicorn cat informe.docx --words "presupuesto 2026"     # las partes del documento que responden
```

- **`--words`** dice qué se busca. Suma sinónimos y ordena por relevancia; lo que no tiene relación puede omitirse, con un aviso de cuántos archivos son.
- **`--weight`** da más peso a una carpeta o una palabra, sin excluir nada.
- **El tamaño se adapta:** la salida crece con el original, hasta un techo de 5000 tokens. Las búsquedas chicas solo se reordenan.
- **Lo que no es lectura** (`sed -i`, `find -delete`) corre en la herramienta real con los mismos argumentos y su salida no se ordena. Los topes valen igual: 20 segundos y 15.000 líneas por defecto (`[run]`).

Detalle completo: [comandos y salida](.litespec/docs/cli.md) · [relación de archivos](.litespec/docs/memoria.md)

## Modelos de IA

La búsqueda, la lectura y la relación de archivos usan ranking léxico y dos modelos de embeddings Blink (código y texto multilingüe), en tu equipo. Unicorn no ejecuta ningún LLM generativo.

## Privacidad y seguridad

- **Tu código y tu relación de archivos quedan en tu equipo.**
- **Unicorn no oculta archivos sensibles.** Si el agente busca o lee un `.env`, una clave o un certificado, lo ve tal cual. Para que no aparezcan al explorar, agregalos a `[search] exclude`; si el agente los pide por su nombre, se muestran igual. Para impedirlo, usá los permisos del agente.
- **Cuándo usa la red:** solo cuando el Manager busca versiones nuevas, descarga una que aceptaste o descarga los modelos. El comando `unicorn` nunca la usa.
- **Los permisos son los de tu agente:** Unicorn no agrega los suyos. En Codex, el hook aprueba las lecturas simples que adapta, porque Codex lo exige para poder cambiarlas. Una línea que expande variables, corre otro comando o no se puede leer con certeza queda como estaba.
- **Las estadísticas son locales:** conteos por carpeta de proyecto y hashes de las palabras buscadas, nunca su texto ni tu código. `UNICORN_STATS=0` las desactiva.
- **Las salidas que el hook achica** se guardan enteras en `~/.unicorn/after/`, para que el agente pueda leer el resto. Las de más de 24 horas se borran la próxima vez que se guarda una.

## Configuración

Casi todo se cambia en **Avanzado**, dentro del Manager. También podés editar `~/.unicorn/unicorn.toml`, o `.unicorn/unicorn.toml` para un solo proyecto. Todo es opcional:

```toml
[output]
max_tokens = 5000        # techo de seguridad de cualquier salida
[search]
exclude = ["*.min.js", ".git/", ".unicorn/", "dist/"]   # no aparecen al explorar ("dist/" es un ejemplo agregado)
[memory]
relations_mb = 300       # tope en disco de la relación de archivos
[semantic]
idle_minutes = 2         # cuánto quedan los modelos en memoria (solo en el archivo del usuario)
```

Una lista propia en `exclude` reemplaza a la de por defecto. [Todas las opciones](.litespec/docs/cli.md#unicorntoml-config-tipos-en-modrs-capas-en-layerrs-rangos-y-catálogo-en-catalogrs)

## Compilar desde el código

Necesitás Rust 1.93+, Go 1.26+ y Node.js 24+. En Linux, también `libgtk-4-dev` y `libwebkitgtk-6.0-dev`.

```
./unicorn_build.ps1          # Windows: unicorn y el Manager, en out/
./unicorn_build.sh           # Linux y macOS
./unicorn_build.sh --test    # verifica antes de compilar
./unicorn_build.sh --help    # todas las opciones
```

Si Windows no deja ejecutar scripts: `powershell -ExecutionPolicy Bypass -File .\unicorn_build.ps1`.

| Ruta | Contenido |
|---|---|
| `crates/unicorn-core` | Motor: búsqueda, lectura y relación de archivos |
| `crates/unicorn-cli` | El comando `unicorn` y el hook |
| `installer/backend/` | Unicorn Manager (Go y Wails 3) |
| `installer/frontend/` | Interfaz de Unicorn Manager (Svelte y TypeScript) |
| `npm/` | Distribución por `npx` (`@unicornhub/unicorn`) |
| `skills/unicorn/SKILL.md` | La guía que leen los agentes |
| `.litespec/` | [Documentación](.litespec/docs/index.md) y specs |

[Historial de cambios](CHANGELOG.ES.md) · [Cómo publicar una versión](.litespec/docs/instalador.md#publicar-una-versión)

## Licencia

[MIT](LICENSE).

## Apoyar el proyecto

Si te resulta útil, considera hacer una donación:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
