# Instalador

`installer/` es un módulo Go (`github.com/quiro90/unicorn/installer`, Go 1.25). Usa `charmbracelet/huh` para el asistente y sigue el patrón del instalador de liteSpec.

## Compilación

`pwsh -File installer/scripts/build.ps1 [-CMakeDir …] [-LibClangPath …] [-TargetDir target/emb]`. El script:

1. compila unicorn release con `--features embeddings`;
2. copia `unicorn[.exe]` y `skills/unicorn/SKILL.md` a `installer/payload/`;
3. genera `installer/dist/unicorn-installer[.exe]`.

`payload/` (salvo su `README.md`) y `dist/` no se versionan.

## Flujo

Los pasos del asistente, o los flags equivalentes, arman un `Plan` que ejecuta `install()`:

1. layout `~/.unicorn/{bin,models,tmp}`;
2. binario;
3. `config.toml`: la clave `semantic` y las rutas relativas de los modelos; se conservan las claves que el instalador no maneja;
4. PATH de usuario: `HKCU\Environment` en Windows, una línea `# unicorn` en el rc del shell en Unix. `--no-path` lo omite;
5. modelos;
6. skill;
7. MCP;
8. registro.

**Flags:** `--lang`, `--scope project|user`, `--project`, `--clients`, `--components`, `--engine`, `--rerank`, `--other-mcp yes|no` (no), `--brave`, `--no-path`, `--uninstall`, `--yes` y `--plain`.

**Fuentes** (`sources.go`, `keys.go`): las web gratuitas siempre están activas (no se escribe `web`). El asistente hace solo dos preguntas:
- **Otros MCP:** con sí, `sources.toml` sin la clave `mcp` (Rust ofrece todos los stdio descubiertos); con no, `[mcp]` vacío. Las entradas `[mcp.x]` con contenido se conservan; si existen, mandan.
- **Brave** (marcado «experimental» en el asistente, igual que los otros MCP como fuentes): pide la key con entrada oculta (con `--yes`, se toma de `UNICORN_KEY_BRAVE`). La guarda con `go-keyring` (`Set("unicorn", "UNICORN_KEY_BRAVE", key)`) y escribe `[keys] brave = "UNICORN_KEY_BRAVE"`. Si el almacén falla, avisa que se use la variable de entorno y no escribe la key en ningún lado. El registro anota `kind: key` con el id, y la desinstalación borra la entrada.
- Al final hay un resumen: `web (…) · Brave ✓ · otros MCP: se intentará con …`.
- La skill filtra `<!-- sources: mcp -->` y reemplaza `{{web_sources}}` (suma `brave` si está activo); no nombra servidores MCP. Queda en ≤25 líneas.
- Los tests usan `keyring.MockInit()`, nunca el almacén real.

`UNICORN_HOME` sirve solo para tests. En los tests, `environment` inyecta `home`, `userHome`, `getenv`, `payload`, `path` y `models`, así que no tocan el entorno real ni la red.

## Modelos

El catálogo está embebido en `installer/models.json`, con revisión fija de Hugging Face, size y sha256 por archivo.

- La descarga va a `<archivo>.part` y se renombra solo si el sha256 coincide.
- Los archivos ya presentes y correctos se reutilizan.
- Si un modelo del catálogo ya no se usa, se ofrece borrarlo. Por defecto se conserva.

## Skill

La plantilla es `skills/unicorn/SKILL.md`. Sus líneas dependientes del motor terminan en `<!-- engine: none|potion|qwen|any -->`, y el instalador quita las de los demás motores. Así:

- con `none`, la skill no nombra semantic, hybrid, potion ni qwen;
- con un motor, solo nombra ese.

## Clientes

Son los 14 de liteSpec (`clients.go`). Cada uno tiene una carpeta de skills de proyecto y, si está documentada, una de usuario.

**MCP:** 8 clientes lo soportan (`mcpSpecs` en `mcpconfig.go`): Claude Code, Codex, GitHub Copilot (`.vscode/mcp.json`), Cursor, OpenCode, Gemini CLI, Qwen Code y Antigravity.

- **Fusión mínima:** JSON por posición, sin reformatear; TOML como texto (Codex). Antes se crea `.bak-unicorn`.
- **JSONC:** no se toca; se muestra la entrada para agregar a mano.

**Perfiles de usuario:**

- Claude Code: `$CLAUDE_CONFIG_DIR` (o `~/.claude`) más todo `~/.claude*` que tenga `.claude.json`. Cada perfil tiene su skill en `<perfil>/skills` y su MCP en `<perfil>/.claude.json`, salvo `~/.claude`, cuyo MCP está en `~/.claude.json`.
- Otros con variable documentada: `CODEX_HOME`, `COPILOT_HOME`, `QWEN_HOME` y `GEMINI_CLI_HOME`.

## Registro y desinstalación

Cada skill y MCP instalado queda en `~/.unicorn/installations.json`, con las claves `scope`, `root`, `client`, `kind`, `file` e `installed_at`.

**Detección:** combina el registro con un escaneo de las ubicaciones de usuario. Si encuentra algo, el asistente ofrece "Desinstalar todo (N globales, M en proyectos)". Lo mismo hace `--uninstall`.

**Desinstalar** muestra la lista y pide confirmación, con "no" por defecto. Después quita, en este orden:

1. las skills `unicorn/`;
2. la entrada `unicorn` de cada archivo MCP;
3. el `.unicorn/` de cada proyecto registrado (solo con rutas absolutas);
4. la entrada del PATH;
5. `~/.unicorn`.

## Sin verificar

- El asistente TUI.
- El borrado real del PATH en el registro de Windows.
- `unicorn.exe` bloqueado por un cliente abierto.
- Linux y macOS en una máquina real.
- La forma de la entrada en el formato nuevo de MCP de Copilot (`~/.copilot/mcp-config.json`).

Historia: [unicorn-installer](../archived/2611290050-unicorn-installer/spec.md).
