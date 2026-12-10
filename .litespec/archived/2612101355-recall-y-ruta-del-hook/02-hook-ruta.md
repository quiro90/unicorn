# 02 Hook con la ruta del binario

Resultado: el hook de Claude Code y los comandos que reescribe funcionan aunque la sesión arranque sin `~/.unicorn/bin` en el PATH.

## Decisiones

- Instalador (`installer/hooks.go`, `hookCommand`): si la ruta tiene espacios y el cliente ejecuta sus hooks en bash, la ruta va entre comillas dobles. Es el caso de Claude Code: Git Bash en Windows, confirmado por `/usr/bin/bash` en sus transcripts. El cliente lo declara en `hookSpec` con un campo nuevo, y solo Claude lo marca. A los demás no se les confirmó la shell y siguen con `unicorn`.
- Reescritura (`crates/unicorn-cli/src/hook/mod.rs`, `unicorn_command`): si `unicorn` no está en el PATH, devuelve la ruta del binario sin comillas. La forma de invocarlo según la shell se arma en una función nueva, `run::invocation(program, Shell)`, en `crates/unicorn-core/src/run/wrap.rs`, junto a `Shell`:
  - sin espacios, tal cual;
  - Posix: `"ruta"`;
  - PowerShell: `& "ruta"`;
  - Unknown: `unicorn`.
- Sin esto, una sesión sin PATH que recibe el hook arreglado reescribiría `rg` como `unicorn rg` y el comando fallaría.

## Tareas

- [x] `hookSpec.posixShell` (solo Claude) y `hookCommand` con las comillas; test en `TestHookCommandWithSpacesUsesThePath`. El reconocimiento de hooks propios (`hooks.go`, que busca `unicorn` y ` hook `) sigue valiendo con comillas.
- [x] `run::invocation` y su uso en `pre_tool`. `unicorn_command` ya no decide las comillas. Tests: `a_path_with_spaces_is_quoted_for_its_shell` (wrap.rs) y `without_unicorn_on_the_path_the_rewrite_quotes_the_binary_for_its_shell` (hook).
- [x] Docs: `hook.md` (comando reescrito e instalación). `instalador.md` no describe el comando: no cambia.

## Evidencia

- `cargo test -p unicorn-cli hook` y el test de `invocation`: ok. `installer`: `gofmt -l .` vacío, `go vet` y `go test` ok.

Docs: hook. Claude Code recibe el hook con la ruta absoluta entre comillas. El comando reescrito usa `run::invocation` según la shell cuando `unicorn` no está en el PATH.

## Aceptación

- `go test ./...`: con espacios, Claude tiene `"C:/…/unicorn.exe" hook pre-tool --agent claude`; Codex sigue con `unicorn hook …`.
- `cargo test`: `invocation("C:/A B/unicorn.exe", Posix)` = `"C:/A B/unicorn.exe"`, y con PowerShell = `& "C:/A B/unicorn.exe"`.
- Lo comprueba el usuario: reinstalar desde el Manager y abrir una sesión de Claude.
