# 05 — Script de compilación, README y prueba real en Windows

Estado: done · Prerrequisitos: 01, 02, 03, 04
Execution: easy

## Resultado

Un comando genera el instalador para el sistema actual, con el binario completo de unicorn adentro. Una instalación real en Windows deja Unicorn funcionando con potion para Claude Code en un proyecto temporal.

## Diseño

- **Script `installer/scripts/build.ps1`** (nuevo, PowerShell 7, como `../liteSpec/scripts/package.ps1`). Hace tres cosas:
  1. Compila `cargo build --release -p unicorn-cli --features embeddings`. En Windows usa el entorno nativo de README "Modelos locales opcionales": CMake en el PATH y `LIBCLANG_PATH`.
  2. Copia el binario y la plantilla de la skill a `installer/payload/`.
  3. Corre `go build`, que genera `installer/dist/unicorn-installer[.exe]`.

  El soporte multiplataforma y el CI quedan para el cambio de publicación.
- **`.gitignore`:** `installer/payload/` y `installer/dist/`.
- **README:** sección "Instalador" con:
  - qué hace, en 3–4 líneas;
  - cómo compilarlo;
  - los flags;
  - qué toca: `~/.unicorn`, el PATH, la skill y los archivos MCP de cada cliente, con su respaldo `.bak-unicorn`;
  - que Qwen da mejores resultados pero requiere un PC más potente.
- **Prueba real** (la ejecuta el agente; la descarga necesita permiso explícito del usuario):
  - `UNICORN_HOME` apuntando a una carpeta temporal, para no tocar el `~/.unicorn` real del usuario;
  - proyecto temporal;
  - comando: `--yes --scope project --clients "Claude Code" --components skill,mcp --engine potion`.

## Tareas

- [x] `build.ps1`, `.gitignore` y la sección del README.
- [x] Compilar el instalador: `go build`/`go vet` (Windows, y vet con GOOS linux/darwin). `build.ps1` no se ejecutó, porque implica cargo release y no es parte del alcance "solo compilar"; su sintaxis se validó con el parser de PowerShell.
- [x] Prueba real (autorizada después por el usuario: "hacé todo a ver si el instalador queda listo"). Comprobar:
  - `<tmp>/bin/unicorn.exe status` muestra `SEMANTIC: potion`;
  - `.claude/skills/unicorn/SKILL.md` nombra potion y no qwen;
  - `.mcp.json` tiene `unicorn` con la ruta absoluta;
  - `unicorn mcp` responde a `initialize`.

  El PATH real del usuario no se modifica en la prueba: se usa la implementación simulada o un flag oculto de test.
- [x] Repetir la instalación con `--engine none`: reinstala sin descargar, y la skill no nombra motores.

## Aceptación

- Pasan las comprobaciones de la prueba real y la reinstalación.
- La prueba manual del asistente interactivo queda a cargo del usuario.

## Continuación

- Principal (2026-11-28):
  - `installer/scripts/build.ps1`, con `-CMakeDir` y `-LibClangPath` opcionales. Pasos: cargo con `--features embeddings` → copia del binario y de `SKILL.md` a `payload/` → `go build -trimpath` a `dist/`.
  - `.gitignore`: `installer/payload/*` (salvo `README.md`) e `installer/dist/`.
  - README: sección "Instalador".
- Verificación completa (principal, 2026-11-28, autorizada por el usuario):
  - `go test ./...`: el primer intento dio 3 fallos, todos en los tests:
    - al payload falso le faltaba `SKILL.md`;
    - un test de borrado de modelo también rechazaba la descarga;
    - `TestRunYesEnginePotion` descargaba potion de verdad desde Hugging Face.

    Correcciones: `environment.models` es inyectable y los tests no usan la red; payload falso con plantilla; `removalUI`. Ahora pasa todo en ~1 s.
  - `--no-path` (nuevo): instala sin tocar el PATH, con test. Sirve para pruebas y para quien no quiera el cambio.
  - `build.ps1 -TargetDir target/emb`: 109 s. Payload: `unicorn.exe` (25,2 MB) + `SKILL.md`. Resultado: `installer/dist/unicorn-installer.exe` (38,7 MB).
  - Instalación real con `UNICORN_HOME` y proyecto temporales: `--yes --plain --scope project --clients "Claude Code,Codex,Cursor" --components skill,mcp --engine potion --no-path`, en 5,9 s, con descarga real de potion.
    - `config.toml`: `semantic = 'potion'`, `embed_model = 'models/potion-code-16m-v2'`.
    - Modelo con `manifest.json`.
    - `unicorn status`: `SEMANTIC: potion`.
    - `.mcp.json` previo con `otro`: lo conservó, agregó `unicorn` y dejó `.mcp.json.bak-unicorn`.
    - `.codex/config.toml` y `.cursor/mcp.json` creados.
    - Skill de 24 líneas en `.claude/skills`, `.agents/skills` y `.cursor/skills`: nombra potion, no qwen, y no le quedan marcadores.
    - `unicorn mcp` del binario instalado: `serverInfo` unicorn y `mode` con semantic y hybrid.
  - Reinstalación con `--engine none`:
    - "Motor actual: potion, nuevo: none";
    - `semantic = 'none'`;
    - skill sin semantic, hybrid, potion ni qwen;
    - MCP "ya estaba registrado", sin duplicar;
    - `status`: `SEMANTIC: none`;
    - potion conservado, porque `--yes` mantiene el modelo.
- No verificado:
  - el asistente interactivo (TUI), que queda a cargo del usuario;
  - el alcance `user`, porque tocaría la configuración real;
  - Linux y macOS en máquina real.

Executed: principal; corrections: 1 (tests).
Docs: instalador — compilar con `pwsh -File installer/scripts/build.ps1`; el payload no se versiona.
