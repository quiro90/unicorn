# unicorn-installer — Instalador y configurador

Estado: **done** (archivado 2026-11-29). Explore: **confirmado**. Implementación autorizada.

## Objetivo

Un solo ejecutable que instala Unicorn y lo deja listo para el agente que la persona usa:
- el binario de unicorn;
- la skill y/o el MCP;
- el motor semántico elegido, descargando solo su modelo.

Lo que ve la IA (la skill y las herramientas MCP) coincide con lo instalado. Si no se descargó un motor, la IA no se entera de que existe.

Es el segundo de tres cambios (MCP → instalador → publicación). Ver `.litespec/docs/index.md`.

**Fuera de alcance:**
- CI, releases y compilación multiplataforma del binario de unicorn: van en el cambio de publicación.
- Una interfaz gráfica.

## Continuidad

- `new`: carpeta `installer/` (módulo Go) dentro de este repo.
- `extend`: `skills/unicorn/SKILL.md` pasa a ser la base de una skill que se genera según el motor; README, con una sección "Instalador".
- Compatibilidad **required** con:
  - las claves de `config.toml` (`neural.rs::Config`);
  - la estructura `<home>/bin`, `<home>/models/<modelo>/`, `<home>/tmp/` con `<home> = ~/.unicorn`;
  - el comando `unicorn mcp`;
  - los modelos ya descargados: si su sha256 coincide, no se vuelven a descargar.

## Hechos verificados

- **Modelo de referencia:** el instalador de liteSpec (`../liteSpec`). Escrito en Go 1.25 con `charmbracelet/huh` y `lipgloss`.
  - Archivos: `main.go`, `terminal.go`, `profiles.go`, `install.go`.
  - Flags: `--lang es|en` y `--plain` (modo sin TUI); con `--project <path>` elige el proyecto.
  - Primer paso: idioma ("Idioma / Language"). Después, selección múltiple de agentes.
  - Empaqueta archivos con `go:embed`, y `scripts/package.ps1` compila 6 binarios.
  - Detecta una instalación existente y la actualiza.
- **Clientes de liteSpec** (`profiles.go`, con la carpeta de skills de cada uno), que el usuario pidió replicar:

  | Cliente | Carpeta de skills |
  |---|---|
  | Codex | `.agents/skills` |
  | Claude Code | `.claude/skills` |
  | GitHub Copilot | `.github/skills` |
  | Cursor | `.cursor/skills` |
  | OpenCode | `.opencode/skills` |
  | Qoder CLI | `.qoder/skills` |
  | Gemini CLI | `.gemini/skills` |
  | Antigravity | `.agents/skills` |
  | Qwen Code | `.qwen/skills` |
  | Cline | `.cline/skills` |
  | Devin Local | `.devin/skills` |
  | ADE | `.ade/skills` |
  | Zed | `.agents/skills` |
  | MiniMax Code | `.minimax/skills` |

- **Cómo ubica unicorn su instalación:** `neural.rs::installation_home()` toma el padre de `bin/` del ejecutable y lee `<home>/config.toml`. Las rutas relativas de los modelos se resuelven contra `<home>`.
  - Con `cargo install`, el home resulta ser `~/.cargo`, donde ya existe el `config.toml` de cargo. El instalador evita el problema porque instala en `~/.unicorn/bin`.
- **Modelos y su origen** (`~/.unicorn/models/*/manifest.json`, revisiones fijas de Hugging Face):
  - potion-code-16m-v2: `minishlab/potion-code-16M-v2`, revisión `e9d2a44c…`. Tres archivos, ~32 MB en total, cada uno con su sha256.
  - qwen3-embedding-0.6b-q8_0: `Qwen/Qwen3-Embedding-0.6B-GGUF`, revisión `370f27d7…`. Un solo `.gguf` de 639 MB, con sha256.
  - qwen3-reranker-0.6b-q8_0: mismo formato, 639 MB.
- **Lo que ve la IA por MCP ya depende del motor:** `unicorn mcp` lo calcula al arrancar a partir de `config.toml` (cambio unicorn-mcp). La skill todavía no: dice `SEMANTIC: qwen|potion`.
- **Binario completo:** el build con `--features embeddings` pesa ~25 MB en Windows y sirve para los tres motores.

## Decisiones (usuario, 2026-11-28)

1. **Lenguaje:** Go, siguiendo el patrón de liteSpec.
2. **Interfaz:** asistente en terminal, más flags para instalar sin preguntas.
3. **Pasos del asistente:**
   1. idioma (es o en);
   2. alcance: solo este proyecto, o para todos (usuario);
   3. clientes: los mismos 14 de liteSpec;
   4. qué instalar: skill, MCP o ambos;
   5. motor por defecto, excluyente: Qwen ("mejores resultados, requiere un PC más potente"), potion ("rápido") o ninguno.
4. **Paquete:** el instalador incluye unicorn, la skill y el MCP. Lleva siempre el binario completo (`--features embeddings`). Solo descarga lo elegido, y verifica el sha256.
5. **PATH:** agrega `~/.unicorn/bin` al PATH del usuario y lo avisa.
   - Windows: el PATH de usuario, en `HKCU\Environment`.
   - Linux y macOS: una línea en el rc del shell.
   - El MCP se registra con la ruta absoluta, así que funciona aunque el PATH no se haya agregado.
6. **Revisión (usuario, 2026-11-29):** perfiles de agente (`CLAUDE_CONFIG_DIR`, perfiles `~/.claude*`, `CODEX_HOME`), registro de instalaciones en `~/.unicorn/installations.json` y "Desinstalar todo", que aparece solo si se detectan instalaciones. Sin compatibilidad hacia atrás. Defaults elegidos por el principal, sin objeción del usuario ("no te preocupes tanto"): perfiles todos marcados; se borra `.unicorn/` de los proyectos registrados; confirmación sí/no con la lista. Detalle en el paso 06.
7. **Reinstalar es actualizar:** si encuentra una instalación, la actualiza. Si cambia el motor, ofrece borrar el modelo que ya no se usa. No hay desinstalación.

## Decisiones técnicas (fijadas en Propose; el detalle está en cada paso)

- **Ubicación:** `installer/` con su propio `go.mod`. El binario de unicorn entra con `go:embed` desde `installer/payload/` (`unicorn` o `unicorn.exe`), que se llena antes de compilar con un script (`installer/scripts/build.ps1`). Las metadatos de los modelos (URL, tamaño, sha256) también van embebidos.
- **Skill generada:** una plantilla con marcadores para el motor.
  - Con `none`: se quita la línea de `SEMANTIC` y los modos `semantic`/`hybrid`.
  - Con potion o Qwen: se nombra solo ese motor.
- **MCP por cliente:** cada cliente tiene su archivo de configuración de proyecto y de usuario (por ejemplo `.mcp.json` en Claude Code, `.vscode/mcp.json` en Copilot, `.cursor/mcp.json` en Cursor, `~/.codex/config.toml` en Codex).
  - Al editar un archivo existente, el instalador fusiona: agrega o actualiza solo la entrada `unicorn` y conserva el resto.
  - Las rutas de cada cliente se verifican con su documentación al implementar.
  - Si un cliente no tiene MCP documentado, recibe solo la skill, y el asistente lo dice.
- **Reranker:** si se elige Qwen, una pregunta opcional "¿también el reranker? (+639 MB)", con `rerank = false` por defecto.
- **Descargas:** HTTPS con progreso. Primero se escribe a `*.part` y se renombra solo si el sha256 coincide. Antes de descargar se muestra el tamaño total y se pide confirmación.
- **Flags:** `--lang`, `--scope project|user`, `--project <path>`, `--clients a,b`, `--components skill,mcp`, `--engine qwen|potion|none`, `--rerank`, `--no-path`, `--yes` y `--plain`.

## Aceptación

- `go test ./...` y `go vet ./...` en `installer/`. Los tests usan un home y un proyecto temporales, y un servidor HTTP local para las descargas. Cubren:
  - El layout `~/.unicorn/{bin,models,tmp}` y el `config.toml` que corresponde a cada motor.
  - La skill generada: con `none` no contiene `semantic`, `hybrid`, `potion` ni `qwen`; con potion no contiene `qwen` ni `rerank`, y al revés con Qwen.
  - La fusión del MCP en un archivo existente, que conserva las demás entradas.
  - Una descarga con sha256 incorrecto, que falla y no deja el archivo.
  - La reinstalación con otro motor.
  - El PATH, a través de una interfaz que se puede simular en los tests.
- Instalación real en Windows, hecha por el agente, con `--yes --engine potion --scope project --clients "Claude Code"` sobre un proyecto temporal:
  - `unicorn status` muestra `SEMANTIC: potion`;
  - `unicorn mcp` responde.
- Prueba manual del asistente interactivo, a cargo del usuario.
- README: sección "Instalador".
- Linux y macOS: compilan; sin verificar en máquina real (el CI va en el cambio de publicación).

## Riesgos de frontera

- **Fusionar mal un archivo de configuración** (por ejemplo `~/.codex/config.toml` o un `mcp.json` con otros servidores) puede romper el cliente sin que se note. Un test lo cubre: un archivo con otro servidor previo tiene que conservarlo, byte a byte en lo que no es `unicorn`.
- **Skill desalineada con el motor:** la IA usaría `hybrid` sin motor instalado. La cubren los tests de skill generada.

## Acuerdo Explore

- **Solicitud del usuario (2026-11-28):** un instalador que empaquete la skill, el MCP y unicorn, y descargue lo que haga falta. Pasos: idioma, skill y/o MCP, y el motor (excluyente). "Si no se descarga Qwen no debería ni nombrarse para la IA".
- **Respuestas del usuario (2026-11-28):**
  - Go;
  - asistente en terminal con flags;
  - los mismos clientes que liteSpec;
  - siempre el binario completo;
  - alcance preguntado en el asistente;
  - PATH agregado con aviso;
  - reinstalar es actualizar, sin desinstalación.
- **Autorizaciones:** paso 06 autorizado por el usuario el 2026-11-29 ("si haz el cambio"). Antes: implementación de todos los pasos autorizada por el usuario el 2026-11-28 ("Implementarlo, hacelo todo, verifica la calidad del código que sea buenas prácticas, no pruebes nada (solo que compile)"). Archivo autorizado por el usuario el 2026-11-29 ("Archiva el spec").
- **Alcance de la verificación** (usuario, 2026-11-28): solo compilación y análisis estático (`go build`, `go vet`, que también compila los tests) y revisión de calidad. Los tests se escriben pero no se ejecutan. La prueba real del paso 05 (descarga e instalación) queda excluida, sin descargar nada. Se registra como pendiente.

## Índice de pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [01 — Base: módulo Go, asistente y flags, binario y config](01-base-asistente.md) | ninguno | done |
| [02 — Descarga y verificación de modelos](02-modelos.md) | 01 | done |
| [03 — Skill generada según el motor e instalada por cliente](03-skill.md) | 01 | done |
| [04 — Registro del MCP por cliente](04-mcp.md) | 01 | done |
| [05 — Script de compilación, README y prueba real en Windows](05-build-y-prueba.md) | 01, 02, 03, 04 | done |
| [06 — Perfiles de agente, registro de instalaciones y desinstalar todo](06-perfiles-registro-desinstalar.md) | 01, 03, 04, 05 | done |

### Verificación global (principal, 2026-11-28)

- `go build ./...`, `go vet ./...` (Windows, y vet con GOOS=linux y GOOS=darwin) y `gofmt -l .`: limpios.
- Los tests están escritos y compilan con vet, pero no se ejecutaron, por decisión del usuario.
- Completado después (autorizado por el usuario): `go test ./...` OK; `build.ps1` genera `installer/dist/unicorn-installer.exe`; instalación real con potion y reinstalación con none OK. Detalle en el paso 05.
- No verificado: el asistente interactivo, el alcance `user` real y Linux/macOS.
- El cambio queda listo para archivar cuando el usuario lo autorice.

Los pasos 02, 03 y 04 son independientes entre sí después de 01.

## Cierre

- **Verificación:**
  - `go vet` (Windows, linux, darwin), `go test -count=1` y `gofmt` OK;
  - `build.ps1` empaqueta `installer/dist/unicorn-installer.exe`;
  - pruebas reales en carpetas temporales: instalación con potion, reinstalación con `none`, dos perfiles de Claude y desinstalación completa (pasos 05 y 06);
  - instalación real del usuario en su máquina (2026-11-29), alcance usuario con Codex y Claude Code: funcionó, pero escribió en `~/.claude`. De ahí salió el paso 06.
- **Exclusiones registradas:**
  - el asistente TUI, el borrado real del PATH y un binario bloqueado;
  - Linux y macOS reales;
  - Codex y Copilot sin probar en uso.
- **Docs vivos:** `.litespec/docs/instalador.md`, nuevo, y `.litespec/docs/index.md`.
