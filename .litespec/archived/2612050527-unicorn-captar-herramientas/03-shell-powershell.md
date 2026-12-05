# 03 Shell y alias de PowerShell

**Resultado:** en PowerShell, y en los agentes que en Windows corren comandos sin decir en qué shell, se captan también `ls`, `cat`, `gc`, `dir` y `type`, y los comandos que vienen envueltos.

Requiere:
- **00:** forma real de `command` en Codex y Devin en Windows.
- **02:** `rewrite(line, shell)`.

## Diseño

- **Alias de PowerShell → cmdlet.** En `Shell::PowerShell`:
  - `ls`, `dir`, `gci` → `unicorn Get-ChildItem …`
  - `cat`, `gc`, `type` → `unicorn Get-Content …`

  Así la línea hace lo mismo que el alias: los flags son los del cmdlet. `curl` y `wget` en PowerShell no se tocan, porque en Windows PowerShell 5 son `Invoke-WebRequest` y en pwsh 7 son `curl.exe`.
- **Comando envuelto** (solo si 00 lo confirma):
  - `bash -lc "LINE"` / `bash -c "LINE"` → se analiza `LINE` como `Posix`.
  - `powershell[.exe] [-NoProfile] -Command "LINE"` / `pwsh …` → se analiza como `PowerShell`.

  Se reescribe solo el interior y se conserva el envoltorio. Si `command` es una lista (`["bash","-lc","LINE"]`), se reescribe el último elemento.
- **Shell `Unknown`:** si 00 muestra que algún agente indica su shell (campo o envoltorio), se usa. Si no, queda como hoy: solo los nombres de `ANY`.

## Tareas

- [x] `crates/unicorn-core/src/run/wrap.rs`: alias → cmdlet en `rewrite` con `Shell::PowerShell`; tests (`ls -Recurse src` → `unicorn Get-ChildItem -Recurse src`, `cat a.rs` → `unicorn Get-Content a.rs`; `curl x` en PowerShell → nada).
- [x] ~~`crates/unicorn-cli/src/hook.rs`: desenvolver y volver a envolver según 00~~. Descartado: 00 confirmó que Codex manda `command` como string sin envolver y sin la shell, así que no hay nada que desenvolver.
- [x] Docs: `.litespec/docs/hook.md` (nombres por shell, envoltorios).

## Aceptación

- Los ejemplos de arriba dan la salida indicada.
- Un comando de Codex en Windows con la forma confirmada en 00 se reescribe; con una forma desconocida, sin salida.

## Hecho

- `wrap.rs::powershell_alias` (dentro de `rewrite`): `ls` y `cat` en PowerShell pasan a `Get-ChildItem` y `Get-Content`. `dir`, `type` y `gc` ya se envolvían como alias reconocidos. `curl` no se toca.
- **Desenvolver comandos y la shell de Codex:** no aplica. Codex sigue como `Unknown` en Windows, porque la shell no llega al hook.
- **Checks (2026-12-05):**
  - `powershell_aliases_become_their_cmdlet` (wrap).
  - `hook::tests::powershell_uses_its_own_names` actualizado: `ls src` → `unicorn Get-ChildItem src`.
  - Todo verde.

Docs: hook — alias de PowerShell reescritos con su cmdlet; Codex sin shell en el evento (queda `Unknown`).
