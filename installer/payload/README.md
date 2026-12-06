# payload

Esta carpeta se embebe en el instalador con `go:embed`.

Antes de compilar el instalador, `unicorn_build.ps1` o `unicorn_build.sh` (en la raíz)
copian aquí el binario de unicorn (`unicorn` o `unicorn.exe`) y la skill
(`skills/unicorn/SKILL.md`), que se instala tal cual. Nada de eso se versiona.
