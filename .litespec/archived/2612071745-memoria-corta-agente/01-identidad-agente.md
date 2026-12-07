# 01 · Identidad del agente

**Resultado:** `agent::identity() -> Option<String>` (nuevo, `crates/unicorn-core/src/agent.rs`) devuelve lo mismo para dos comandos de la misma sesión de un agente y algo distinto para otra sesión u otro agente.

## Diseño

1. **Variable de sesión**, si existe y no está vacía: solo `CLAUDE_CODE_SESSION_ID` (comprobada). Resultado `env:<NOMBRE>:<valor>`. `OPENCODE_SESSION_ID` y `GEMINI_SESSION_ID` quedaron afuera por no estar comprobadas: el proceso los cubre.
2. **Proceso del agente:** desde el padre del proceso actual, subir mientras el nombre (sin `.exe`, en minúsculas) esté en `SKIP`; el primero que no está es el agente. Resultado `proc:<nombre>:<pid>:<inicio>`. La hora de inicio evita confundir un PID reutilizado.
   - `SKIP` (nuevo): shells (`bash`, `sh`, `dash`, `zsh`, `fish`, `pwsh`, `powershell`, `cmd`), envoltorios (`env`, `timeout`, `nohup`, `sudo`, `conhost`, `git-bash`, `doas`) y `unicorn` (el hook o una reescritura).
   - Tope de 16 saltos; un ciclo, un error o la raíz del árbol → `None`.
3. Nada encontrado → `None`. El llamador sigue solo con el proyecto.

Plataformas (todo detrás de `cfg`):
- **Windows:** `CreateToolhelp32Snapshot` + `Process32FirstW/NextW` para padre y nombre; `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `GetProcessTimes` para el inicio. Agregar la feature `Win32_System_Diagnostics_ToolHelp` a `windows-sys` en `crates/unicorn-core/Cargo.toml`. Una sola foto por llamada.
- **Linux:** `/proc/<pid>/stat` (campos `comm`, `ppid` y `starttime`; `comm` va entre paréntesis y puede tener espacios: cortar en el último `)`).
- **macOS:** `libc::proc_pidinfo` con `PROC_PIDTBSDINFO` (`pbi_ppid`, `pbi_comm`, `pbi_start_tvsec`). Agregar `libc` como dependencia de `cfg(target_os = "macos")` en el núcleo.

Para testear, `from_env` recibe el entorno y `agent_process` una función `pid -> Option<Proc>` inyectados (regla de `AGENTS.md`); las funciones por plataforma solo la alimentan.

## Tareas

- [x] `agent.rs` con `identity()`, `from_env` y `agent_process` (inyectables para los tests).
- [x] Lectura por plataforma (Windows, Linux, macOS).
- [x] Tests: variable presente gana; variable vacía se ignora; subida que saltea `pwsh` → `bash` → `unicorn` y para en `claude`; ciclo y tope de saltos → `None`; PID igual con otro inicio → identidad distinta.
- [x] Medición única en Windows (depuración: el costo es de las llamadas al sistema): tiempo de `identity()` con la variable borrada, para forzar la subida, en 20 corridas. Anotar mediana y máximo acá.
- [x] Prueba real en Claude Code: un comando oculto temporal o un test ignorado que imprima la identidad (con y sin `CLAUDE_CODE_SESSION_ID`); dos comandos seguidos dan el mismo proceso. Anotar la cadena de procesos vista. Si Codex está instalado, lo mismo.

## Aceptación

- Tests unitarios verdes (`cargo test -p unicorn-core agent`).
- En Claude Code (Windows), dos llamadas seguidas sin la variable dan el mismo `proc:…`; la cadena saltea el shell.
- Costo medido en Windows anotado; si pasa de ~20 ms, avisar antes de seguir.
- Linux y macOS: compilan por `cfg`; probarlos queda como verificación del usuario.

## Evidencia

- `cargo test -p unicorn-core --lib agent`: 6 tests verdes (Windows, debug).
- Medición única (test ignorado temporal, ya borrado; build de depuración, 20 corridas, sin variable): mediana 8,4 ms, máximo 12,1 ms desde la herramienta Bash; mediana 10,0 ms, máximo 18,7 ms desde la herramienta PowerShell. Con la variable de sesión no se sube por el árbol (0 ms). Por debajo del aviso de ~20 ms.
- Claude Code real (app de escritorio, Windows): la cadena desde Bash es `cargo <- bash <- bash <- bash <- claude:12408 <- claude <- claude`; desde PowerShell, `cargo <- pwsh <- cmd <- claude:12408 <- …`. Las dos herramientas llegan al mismo proceso de la sesión, y la identidad es igual en las 20 corridas. Codex no está instalado: sin prueba.
- Linux y macOS: sin compilar acá (solo hay Windows); `parse_stat` tiene test bajo `cfg(linux)`.

- Ajuste posterior: `Proc::start` es `Option`; solo se exige la hora del proceso elegido, así un shell sin acceso no corta la subida (test `a_shell_without_a_readable_start_is_climbed_past_but_the_agent_needs_one`).

Estado: done.

Docs: memoria — identidad del agente en `agent.rs`: `CLAUDE_CODE_SESSION_ID` o el primer ancestro que no es shell, envoltorio ni `unicorn` (`proc:nombre:pid:inicio`); en Windows, una foto de procesos de ~10 ms por búsqueda solo cuando no hay variable.
