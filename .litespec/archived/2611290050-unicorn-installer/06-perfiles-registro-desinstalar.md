# 06 — Perfiles de agente, registro de instalaciones y desinstalar todo

Estado: done · Prerrequisitos: 01, 03, 04, 05
Execution: medium | review: la desinstalación borra solo lo de unicorn; la edición de archivos MCP conserva el resto

## Motivo

Revisión del usuario (2026-11-29). Al instalar para todos, la app de escritorio de Claude no vio unicorn: usa `CLAUDE_CONFIG_DIR=~/.claude-personal`, pero el instalador escribió en `~/.claude`. Además, el usuario pidió un registro de instalaciones y un "desinstalar todo".

Palabras del usuario: "es así como debería funcionar y ya", sin código legacy ni retrocompatibilidad con instalaciones anteriores.

## Resultado

1. **Perfiles:** en el alcance de usuario, cada cliente se instala en su directorio de configuración real.
   - Claude Code: `$CLAUDE_CONFIG_DIR` si está definida; si no, `~/.claude`. Además, todos los perfiles detectados: carpetas `~/.claude*` que contengan `.claude.json`.
   - En cada perfil de Claude, la skill va en `<perfil>/skills/unicorn/SKILL.md` y el MCP en `<perfil>/.claude.json` (clave `mcpServers`). Para `~/.claude`, el archivo MCP sigue siendo `~/.claude.json`, que es su ubicación documentada.
   - Si hay más de un perfil, el asistente los muestra en una selección múltiple, todos marcados por defecto. Con `--yes`, se instala en todos.
   - Codex: `$CODEX_HOME` si está definida; si no, `~/.codex`. Afecta a `config.toml`; la skill de usuario de Codex sigue en `~/.agents/skills`.
   - Demás clientes: aplicar la misma lógica solo si su documentación oficial define una variable de directorio de configuración. Registrar la fuente en este paso. Si no hay nada documentado, el cliente queda como hoy.
2. **Registro:** `~/.unicorn/installations.json` (nuevo). Lista de entradas `{scope, root, client, kind: "skill"|"mcp", file, installed_at}`.
   - Cada escritura de skill o MCP agrega o actualiza su entrada (la clave es `file`).
   - Al leerlo, se descartan las entradas cuyo archivo ya no existe o ya no contiene unicorn.
3. **Detección al abrir el instalador:** une el registro con un escaneo de las ubicaciones globales conocidas:
   - las carpetas de skills de usuario de los clientes, con `unicorn/SKILL.md`;
   - los archivos MCP de usuario de los clientes y de cada perfil, con una entrada `unicorn`;
   - `~/.unicorn/bin`.

   Resultado: N instalaciones globales y M en proyectos, más la lista de archivos.
4. **Desinstalar todo:**
   - **En el asistente:** en el paso de alcance, y solo si la detección encontró algo, se agrega una tercera opción separada: "Desinstalar todo (N globales, M en proyectos)". Al elegirla se saltan los demás pasos.
   - **Por flag:** `--uninstall` (con `--yes` no pregunta).
   - **Confirmación:** antes de borrar se muestra la lista completa y se pide una confirmación sí/no, con "no" por defecto.
   - **Qué quita:**
     1. la carpeta `unicorn/` de cada carpeta de skills detectada;
     2. solo la entrada `unicorn` de cada archivo MCP, con edición mínima (JSON por posición, TOML como texto) y respaldo `.bak-unicorn`;
     3. la carpeta `.unicorn/` de la raíz de cada proyecto registrado, si existe (índice y memoria de búsqueda);
     4. la entrada `~/.unicorn/bin` del PATH (Windows: HKCU; Unix: la línea marcada `# unicorn`);
     5. `~/.unicorn` completo.
   - **Archivo en uso:** si `~/.unicorn/bin/unicorn.exe` está en uso porque un cliente tiene `unicorn mcp` abierto, se informa "cierra los clientes que usan unicorn". Lo demás se desinstala igual y se informa qué quedó.

## Diseño

- **Sin compatibilidad hacia atrás:** no se migra nada de versiones anteriores del instalador.
- **Ubicación del código:** se extienden las piezas actuales; no se crean capas nuevas.
  - `clients.go` / `mcpconfig.go`: resolver de directorios de configuración por cliente, a partir del entorno (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`) y de los perfiles detectados.
  - `mcp_json.go` / `mcp_toml.go`: operación de borrado de la entrada `unicorn`, simétrica a la de fusión.
  - Archivos nuevos: `registry.go` (lectura y escritura del registro) y `uninstall.go` (detección y desinstalación).
  - `PathManager`: se agrega `Remove(dir)`.
- **Tests:** el entorno se inyecta para que no toquen el entorno real. `environment` lleva una función `getenv` y `userHome` temporales.

## Tareas

- [x] Resolver de perfiles y config dirs, con las fuentes de la documentación de cada cliente.
- [x] Asistente: selección de perfiles de Claude si hay más de uno.
- [x] Registro: escritura desde skill y MCP, y lectura con limpieza.
- [x] Detección (registro y escaneo global) y su resumen.
- [x] Opción "Desinstalar todo" en el asistente, solo si hay detecciones, y `--uninstall`.
- [x] Desinstalación de skills, entradas MCP, `.unicorn/` de proyectos, PATH y `~/.unicorn`.
- [x] Tests:
  - `CLAUDE_CONFIG_DIR` y perfiles múltiples;
  - el registro se actualiza sin duplicar;
  - una entrada huérfana se descarta;
  - el detector encuentra la skill global y la entrada MCP;
  - la desinstalación borra la entrada `unicorn` y conserva `otro` en `.mcp.json` y en `config.toml` de Codex;
  - la desinstalación borra la skill pero no las demás skills;
  - sin detecciones, la opción no aparece;
  - el PATH falso queda sin la entrada.
- [x] README: perfiles, registro y desinstalación.

## Aceptación

- `go vet ./...`, `go test ./...` y `gofmt -l .` en `installer/`.
- Prueba real, solo en carpetas temporales (`UNICORN_HOME`, userHome falso y proyecto temporal), sin tocar la configuración real del usuario:
  1. Instalar en un proyecto y para el usuario, con dos perfiles de Claude simulados.
  2. Volver a abrir el instalador: muestra las detecciones.
  3. `--uninstall --yes`: deja todo limpio y conserva las entradas ajenas.

## Continuación

Hecho (2026-11-29).

- **Resolver:** `clients.go`. `environment.getenv` es nuevo. `claudeProfiles()` devuelve `$CLAUDE_CONFIG_DIR` o `~/.claude`, más las carpetas `~/.claude*` con `.claude.json`. `claudeJSON(perfil)` da `~/.claude.json` para `~/.claude` y `<perfil>/.claude.json` para el resto. `userPath(cliente, ruta)` aplica la variable de directorio de los demás clientes. `userSkillRoots` y `userMCPFiles` sirven tanto para instalar (con los perfiles elegidos en `Plan.ClaudeProfiles`) como para escanear (con todos).
- **Fuentes de las variables (búsqueda web, 2026-11-29):** Codex `CODEX_HOME` (indicado en el paso); GitHub Copilot CLI `COPILOT_HOME` reemplaza `~/.copilot` (docs.github.com, "GitHub Copilot CLI configuration directory"); Qwen Code `QWEN_HOME` reemplaza `~/.qwen` (qwenlm.github.io/qwen-code-docs, settings); Gemini CLI `GEMINI_CLI_HOME` crea `.gemini` dentro (geminicli.com/docs/cli/enterprise). La documentación de Gemini no dice de forma explícita que `settings.json` se mueva, pero sí que la configuración vive en esa carpeta. No se implementó OpenCode: `OPENCODE_CONFIG_DIR` es un directorio adicional, no reemplaza `~/.config/opencode`. Cursor, Cline y Qoder: sin variable documentada encontrada.
- **Registro:** `registry.go`. Arreglo JSON de `{scope, root, client, kind, file, installed_at}` en `<home>/installations.json`; `recordInstallation` agrega o actualiza por `file`; `readRegistry` descarta las entradas sin archivo o sin la entrada unicorn (`mcpSpec.contains`). `installSkills` e `installMCP` lo escriben; `installMCP` ahora recibe el `environment`.
- **Detección y desinstalación:** `uninstall.go`. `detect` une registro y escaneo global; `uninstall` lista, confirma (no por defecto, salvo `--yes`) y quita en este orden: skills, entradas MCP (`removeJSON` por posición y `removeTOML`, vía `editMCPFile` con `.bak-unicorn`), `.unicorn/` de proyectos, PATH (`PathManager.Remove`) y `<home>`. Si algo falla, avisa y sigue; al final devuelve error. Si falla el borrado de `<home>`, sugiere cerrar los clientes que usan unicorn.
- **Asistente y flags:** el paso de alcance agrega la tercera opción solo si `detect` encuentra algo; `--uninstall` salta el asistente. Selección múltiple de perfiles de Claude si hay más de uno (con `--yes`, todos).
- **Pendiente / no verificado:** la prueba real en carpetas temporales queda al principal. Con `CLAUDE_CONFIG_DIR` y sin `~/.claude`, el cliente por defecto del alcance de usuario sigue siendo Claude Code solo si no se detecta otro (no se agregó detección por perfiles). Los respaldos `.bak-unicorn` quedan tras desinstalar.

- Verificación del principal (2026-11-29):
  - Revisé el código de `uninstall.go`. Agregué una protección: solo se borra `.unicorn/` en raíces de proyecto absolutas, así un registro dañado nunca borra relativo al cwd.
  - Borré `installer/installer.exe`, que había quedado de un `go build` suelto; `*.exe` ya está en `.gitignore`.
  - Checks: `gofmt`, `go vet` y `go test -count=1` OK. Reempaqueté con `build.ps1`.
  - Prueba real con el binario empaquetado, en un home falso (`USERPROFILE`/`HOME`/`CLAUDE_CONFIG_DIR` temporales) con dos perfiles de Claude (`~/.claude` + `~/.claude.json` y `~/.claude-personal`). Cada archivo MCP previo tenía una entrada `otro`, y había una skill `otra`.
    1. Instalación para el usuario (Claude Code + Codex, potion reutilizado): la skill quedó en los dos perfiles y en `.agents/skills`, y el MCP en `.claude-personal/.claude.json`, `~/.claude.json` y `.codex/config.toml`.
    2. Instalación en un proyecto: el registro quedó con 8 entradas.
    3. El asistente muestra "3) Desinstalar todo (6 globales, 2 en proyectos)".
    4. `--uninstall` sin `--yes` lista todo y, al responder "n", cancela.
    5. `--uninstall --yes` deja "Unicorn se desinstaló por completo":
       - conserva `otro` en los tres archivos y la skill `otra`;
       - borra `.unicorn/` del proyecto y `~/.unicorn`;
       - deja los respaldos `.bak-unicorn`.
    6. Al abrir el instalador otra vez, ya no aparece la opción de desinstalar.
  - Quedan sin borrar, a propósito:
    - carpetas vacías (`.agents/`, `proj/.claude/skills`);
    - un `.mcp.json` con `{"mcpServers": {}}` si lo había creado el instalador.
  - No verificado:
    - el borrado real del PATH en el registro de Windows (en la prueba no estaba la entrada);
    - `unicorn.exe` bloqueado;
    - el asistente con TUI.

Executed: executor-then-principal; corrections: 0.
Docs: instalador — perfiles (`CLAUDE_CONFIG_DIR` y `~/.claude*` con `.claude.json`, `CODEX_HOME`, `COPILOT_HOME`, `QWEN_HOME`, `GEMINI_CLI_HOME`), registro `~/.unicorn/installations.json` y "Desinstalar todo" (o `--uninstall`), que quita solo lo de unicorn.
