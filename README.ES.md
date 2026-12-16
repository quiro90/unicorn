# Unicorn

[English](README.md) | Español

🦄 **Menos tokens. Más contexto. Un poco de magia.**

**Unicorn** (Unified Navigation Indexing, Context Optimization & Retrieval Network)  es un **motor de búsqueda, contexto y memoria para agentes de IA**. Le da al agente lo que importa de **tu código**, **la web** y **lo que ya se habló**, para que gaste menos tokens y menos turnos en encontrarlo.

- **Las herramientas de siempre, ordenadas:** el agente usa `rg`, `find` o `cat` con los mismos flags. Unicorn ejecuta la herramienta real y pone primero lo más relevante, con el código y las definiciones que ayudan a entenderlo.
- **Documentos y comprimidos:** lee Word, Excel, PowerPoint y LibreOffice como Markdown, y `.zip`, `.7z` y `.tar.gz` como carpetas, sin extraer nada.
- **Web:** busca con su propio motor y entrega solo los pasajes que responden, con su texto original. Puede sumar la respuesta de una API inteligente, si ponés tu clave.
- **Memoria de archivos:** aprende qué archivos cambian o se usan juntos y sugiere cuáles mirar.
- **Memoria de sesiones (opcional):** convierte las conversaciones con tus agentes en notas. Con `unicorn recall "tema"`, el agente recupera decisiones, propuestas y pendientes.

> **Experimental (v0.5.18).** La integración puede comportarse de forma distinta según el cliente y su versión. Verificado en Windows. El CI compila y prueba en Linux y macOS, pero no se probó en máquinas de uso real.

Un ejemplo real, recortado:

```
$ unicorn rg robots crates/unicorn-core/src/sources --words "robots txt cache hours"
-- high relevance (13 of 47 matches in 7 files):
[1] crates/unicorn-core/src/sources/net.rs:35-38 ROBOTS
35:/// Fuente de las entradas de `robots.txt` en la caché.
36:const ROBOTS: &str = "robots.txt";
37-const ROBOTS_TTL: Duration = Duration::from_secs(24 * 3600);
38-const ROBOTS_MAX_BYTES: usize = 512 * 1024;
[2] crates/unicorn-core/src/sources/net.rs:516-533 SourceClient::robots
…
```

## Instalación

1. Descargá el paquete de tu sistema desde [GitHub Releases](https://github.com/quiro90/unicorn/releases) y verificalo con `SHA256SUMS.txt`. `darwin` es macOS, `amd64` es x64 y `arm64` incluye Apple Silicon.
2. Cerrá los agentes que quieras configurar y abrí `unicorn-manager`. El asistente te pide idioma, agentes, servicios web opcionales y accesos directos.
3. Abrí una terminal nueva y comprobá la instalación con `unicorn admin status`.

Todo se instala solo para tu usuario, en `~/.unicorn`, sin permisos de administrador. El Manager descarga dos modelos de embeddings (~318 MB), agrega `unicorn` al PATH y configura la skill y el hook de cada agente elegido. Desde ahí también cambiás opciones, ves estadísticas, administrás las memorias, actualizás y desinstalás. [Guía del Manager](.litespec/docs/instalador.md)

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
| Web | `web "pregunta"`, `web URL "pregunta"`, `curl`, `wget`, `Invoke-WebRequest` |
| Retomar un tema | `recall "tema"`, con `--since 3d`, `--until` y `--project RUTA` |
| Ver el uso | `stats` |

```
unicorn rg decode src/ --words "video frame decoder"    # el patrón encuentra; las palabras ordenan
unicorn rg --words "page bytes default"                 # solo palabras: Unicorn arma la búsqueda
unicorn cat src/layer.rs#set_opacity                    # una definición por su nombre
unicorn cat informe.docx --words "presupuesto 2026"     # las partes del documento que responden
unicorn web "serde rename field on derive"              # las mejores páginas, resumidas
unicorn recall "ranking de búsqueda"                    # lo que ya se decidió sobre el tema
```

- **`--words`** dice qué se busca. Suma sinónimos y ordena por relevancia; lo que no tiene relación puede omitirse, con un aviso de cuántos archivos son.
- **`--weight`** da más peso a una carpeta o una palabra, sin excluir nada.
- **El tamaño se adapta:** la salida crece con el original, hasta un techo de 5000 tokens. Las búsquedas chicas solo se reordenan.
- **Lo que no es lectura** (`sed -i`, `find -delete`, `curl -d`) corre en la herramienta real, sin cambios.

Detalle completo: [comandos y salida](.litespec/docs/cli.md) · [web](.litespec/docs/fuentes.md) · [memorias](.litespec/docs/memoria.md)

## Modelos de IA

| Función | Qué usa | Dónde corre | Al instalar |
|---|---|---|---|
| Búsqueda, lectura y memoria de archivos | Ranking léxico y embeddings Blink, sin LLM | En tu equipo | Activada |
| Memoria de sesiones | Gemma 4 con `llama-server` (~5,1 o ~6,5 GB, según el modelo) | En tu equipo, en segundo plano | Apagada |
| Sesiones Cloud | API gratuitas de Cloudflare, Groq, Z.AI, Google AI Studio, OpenRouter y NVIDIA | En cada proveedor | Apagada |
| Respuestas web | Brave Answers, Gemini, Perplexity, OpenAI o Grok, con tu clave | En cada proveedor | Apagada |

`recall` busca en notas ya guardadas: no ejecuta ningún LLM.

## Privacidad y seguridad

- **Tu código y tus memorias quedan en tu equipo.** La excepción es Sesiones Cloud: si la activás, envía fragmentos de tus conversaciones a los proveedores que elijas. Usá cuentas sin facturación, porque una paga podría cobrarte.
- **Unicorn no oculta archivos sensibles.** Si el agente busca o lee un `.env`, una clave o un certificado, lo ve tal cual. Para que no aparezcan al explorar, agregalos a `[search] exclude`; si el agente los pide por su nombre, se muestran igual. Para impedirlo, usá los permisos del agente.
- **La memoria de sesiones tapa los secretos que reconoce** (contraseñas, claves, tarjetas) antes de pasar el texto a un modelo, local o en la nube. Puede no detectar todos.
- **Cuándo usa la red:** en los comandos web, con las API que actives, y cuando el Manager busca versiones nuevas o descarga modelos y programas.
- **Comandos web:** envían solo la consulta, bloquean direcciones internas y respetan `robots.txt` al leer páginas.
- **Las claves de API** se guardan en el almacén seguro del sistema, nunca en un archivo.
- **Los permisos son los de tu agente:** Unicorn no agrega los suyos. En Codex, el hook aprueba las lecturas simples que adapta, porque Codex lo exige para poder cambiarlas.
- **Las estadísticas son locales** y guardan solo números. `UNICORN_STATS=0` las desactiva.

## Configuración

Casi todo se cambia en **Avanzado**, dentro del Manager. También podés editar `~/.unicorn/unicorn.toml`, o `.unicorn/unicorn.toml` para un solo proyecto. Todo es opcional:

```toml
[output]
max_tokens = 5000        # techo de seguridad de cualquier salida
[search]
exclude = ["*.min.js", ".git/", ".unicorn/", "dist/"]   # no aparecen al explorar
[recall]
points = 16              # puntos principales
extracts = 8             # temas secundarios
[semantic]
idle_minutes = 2         # cuánto quedan los modelos en memoria (solo en el archivo del usuario)
```

Una lista propia en `exclude` reemplaza a la de por defecto. [Todas las opciones](.litespec/docs/cli.md#unicorntoml-config-tipos-en-modrs-capas-en-layerrs-rangos-y-catálogo-en-catalogrs)

## Compilar desde el código

Necesitás Rust 1.85+, Go 1.26+ y Node.js 24+. En Linux, también `libgtk-4-dev` y `libwebkitgtk-6.0-dev`.

```
./unicorn_build.ps1          # Windows: unicorn y el Manager, en out/
./unicorn_build.sh           # Linux y macOS
./unicorn_build.sh --test    # verifica antes de compilar
./unicorn_build.sh --help    # todas las opciones
```

Si Windows no deja ejecutar scripts: `powershell -ExecutionPolicy Bypass -File .\unicorn_build.ps1`.

| Ruta | Contenido |
|---|---|
| `crates/unicorn-core` | Motor: búsqueda, web y memorias |
| `crates/unicorn-cli` | El comando `unicorn` y el hook |
| `installer/backend/` | Unicorn Manager (Go y Wails 3) |
| `installer/frontend/` | Interfaz de Unicorn Manager (Svelte y TypeScript) |
| `skills/unicorn/SKILL.md` | La guía que leen los agentes |
| `.litespec/` | [Documentación](.litespec/docs/index.md) y specs |

[Historial de cambios](CHANGELOG.ES.md) · [Cómo publicar una versión](.litespec/docs/instalador.md#publicar-una-versión)

## Licencia

[MIT](LICENSE).

## Apoyar el proyecto

Si te resulta útil, considera hacer una donación:

<a href="https://cafecito.app/juanquiroga"><img src="https://cdn.cafecito.app/imgs/buttons/button_2.png" alt="Invitame un café en cafecito.app"></a> <a href="https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE"><img src="https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a>
