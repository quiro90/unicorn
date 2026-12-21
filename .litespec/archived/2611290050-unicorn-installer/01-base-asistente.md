# 01 — Base: módulo Go, asistente y flags, binario y config

Estado: done (verificado solo por compilación; tests escritos sin ejecutar, por decisión del usuario) · Prerrequisitos: ninguno
Execution: medium | review: que el modo sin TUI y los flags den el mismo resultado que el asistente

## Resultado

`unicorn-installer` (nuevo, en `installer/`) recorre los pasos del asistente o los toma de los flags. Al terminar deja:

- `~/.unicorn/bin/unicorn[.exe]`, el binario embebido;
- `~/.unicorn/config.toml`, con la clave `semantic` según el motor elegido;
- `~/.unicorn/bin` agregado al PATH del usuario, con aviso.

Este paso no descarga modelos, no instala la skill y no registra el MCP. Deja interfaces que usan los pasos 02–04.

## Diseño

- **Módulo:** `installer/go.mod` (Go 1.25 o superior, como liteSpec). Dependencias: `charmbracelet/huh` y `lipgloss`, las mismas versiones que `../liteSpec/go.mod`.
- **Patrón de liteSpec:** `../liteSpec/main.go` y `terminal.go`.
  - Tipo `language` con `text(es, en)`.
  - Primer paso: "Idioma / Language".
  - `--plain` usa prompts numerados, para entornos sin TUI.
  - Ctrl+C devuelve "instalación cancelada".
  - Se adapta el código; no se importa.
- **Pasos del asistente**, en este orden:
  1. idioma;
  2. alcance (`project` o `user`). Con `project`, la ruta sale de `--project`, por defecto el cwd;
  3. clientes: selección múltiple, con la misma lista de 14 de `../liteSpec/profiles.go`;
  4. componentes: skill, MCP o ambos;
  5. motor: Qwen ("mejores resultados, requiere un PC más potente"), potion ("rápido") o ninguno;
  6. si el motor es Qwen, una pregunta opcional por el reranker;
  7. resumen y confirmación.
- **Flags:** `--lang es|en`, `--scope project|user`, `--project <path>`, `--clients <lista separada por comas, por nombre>`, `--components skill,mcp`, `--engine qwen|potion|none`, `--rerank`, `--yes` y `--plain`.
  - Con `--yes`, todo lo que no se pasó toma su default: scope `project`, todos los clientes detectados o Claude Code, ambos componentes y motor `none`.
  - Un flag inválido termina con un error claro y código 2.
- **Struct `Plan`:** resultado común del asistente y de los flags, con `Lang`, `Scope`, `Project`, `Clients`, `Skill`, `MCP`, `Engine` y `Rerank`. Los pasos 02–04 lo reciben.
- **Home:** `~/.unicorn`, que se puede cambiar con la variable `UNICORN_HOME` solo para tests.
- **Binario:** `installer/payload/unicorn[.exe]` embebido con `go:embed`. Si falta, la compilación falla con un mensaje que explica cómo generarlo (script del paso 05). Para los tests basta un payload falso.
- **Escritura del binario:** primero a un archivo temporal en la misma carpeta y después se renombra. En Windows, si el archivo está en uso porque hay un `unicorn mcp` corriendo, el error tiene que explicarlo ("cierra los clientes que usan unicorn").
- **`config.toml`:**
  - siempre lleva `semantic = "<motor>"`;
  - con potion, `embed_model = "models/potion-code-16m-v2"`;
  - con Qwen, `embed_model` y `rerank_model` (este último solo si se eligió) con rutas relativas a `<home>`, y `rerank = false`.

  Las claves son las de `crates/unicorn-core/src/neural.rs` (`Config`). Si ya hay un `config.toml`, el instalador conserva las claves que no maneja.
- **PATH:**
  - Windows: `HKCU\Environment\Path` con `golang.org/x/sys/windows/registry`, más el broadcast `WM_SETTINGCHANGE`. No duplica la entrada.
  - Linux y macOS: una línea marcada `# unicorn` en `~/.bashrc`, `~/.zshrc` o el rc del shell actual. No duplica la línea.
  - Se hace a través de una interfaz que los tests pueden simular.
- **Reinstalación:** si existe `~/.unicorn/bin/unicorn`, se informa "actualizando" y se muestran el motor actual (leído de `config.toml`) y el nuevo.

## Tareas

- [x] Crear el módulo, `main.go` con los flags, `terminal.go` (asistente adaptado de liteSpec) y el struct `Plan`.
- [x] Escritura del binario y de `config.toml`, con conservación de las claves que no se manejan.
- [x] PATH detrás de una interfaz, con implementación para Windows y para Unix.
- [x] Tests con `UNICORN_HOME` temporal:
  - `config.toml` para cada motor;
  - conservación de claves ajenas;
  - flags inválidos;
  - `--yes` con defaults;
  - PATH sin duplicados (con un fake).

## Aceptación

- `go vet ./...` y `go test ./...` en `installer/`.
- Ejemplo: `--yes --engine potion` con `UNICORN_HOME=<tmp>` deja `<tmp>/bin/unicorn(.exe)` y `<tmp>/config.toml`, con `semantic = "potion"` y `embed_model = "models/potion-code-16m-v2"`.

## Continuación

Implementado en `installer/` (2026-11-28). Verificación acordada con el usuario: solo compilación y análisis estático; los tests se escribieron pero **no se ejecutaron**.

- `go build ./...` y `go vet ./...` (compila también los tests): sin errores. `GOOS=linux` y `GOOS=darwin go vet ./...`: sin errores. `gofmt -l .`: sin diferencias.
- No se corrió `go test`, ni el instalador, ni se tocó el PATH real ni `~/.unicorn`.
- Pendiente: ejecutar `go test ./...` y el ejemplo de aceptación (`--yes --engine potion` con `UNICORN_HOME` temporal).

Archivos: `main.go`, `options.go` (flags, `usageError` con código 2), `wizard.go` (`buildPlan`, `confirmPlan`), `plan.go` (`Plan`, `Scope`, `Engine`), `clients.go` (14 clientes, `Client`, `MCPTarget`), `terminal.go`, `ui.go` (interfaz `UI`), `environment.go`, `binary.go`, `config.go`, `path.go` / `path_unix.go` / `path_windows.go`, `install.go`, `payload.go`, y los stubs `models.go`, `skill.go`, `mcpconfig.go`. Tests: `helpers_test.go`, `options_test.go`, `config_test.go`, `path_test.go`, `install_test.go`.

Puntos de enganche para los pasos 02–04 (`install.go` los llama en este orden, siempre, y cada función decide con el plan si hace algo):

- `installModels(plan Plan, home string, ui UI) error` (`models.go`, paso 02).
- `installSkills(plan Plan, ui UI) error` (`skill.go`, paso 03).
- `installMCP(plan Plan, binPath string, ui UI) error` (`mcpconfig.go`, paso 04).
- `UI`: `Lang() language`, `Info`, `Warn`, `Confirm(q, def) (bool, error)`, `Progress(label, done, total)`. `Confirm` devuelve `def` con `--yes`.
- `Client` tiene `UserSkills` y `MCP MCPTarget` vacíos para que los pasos 03 y 04 los completen.
- `config.go` expone las rutas relativas de los modelos (`potionModelPath`, `qwenEmbedModelPath`, `qwenRerankPath`).

Desvíos:

- Binario ausente: `payload/` se embebe siempre con un `README.md`, así que el instalador compila sin el binario; la falta se detecta al instalar, con un mensaje que apunta a `installer/scripts/build.ps1` (el paso decía que la compilación falla).
- `config.toml` se reescribe con `go-toml/v2` (dependencia agregada): conserva las claves ajenas, pero no los comentarios ni el orden.
- Con `--yes` y `--scope user`, los clientes por defecto se detectan en el home del usuario.
- `--rerank` sin motor Qwen es error de uso (código 2).
- `.gitignore` raíz: se agregaron `installer/payload/unicorn*` y `installer/dist/`.

Executed: executor; corrections: 0.
Docs: instalador — módulo `installer/` (Go, `huh`). Asistente o flags → `Plan` → `install()`: layout, binario, `config.toml` (conserva las claves ajenas), PATH, modelos, skill y MCP. `UNICORN_HOME` solo para tests.
