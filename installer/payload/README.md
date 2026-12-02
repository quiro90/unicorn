# payload

Esta carpeta se embebe en el instalador con `go:embed`.

Antes de compilar el instalador, `scripts/build.ps1` copia aquí el binario
completo de unicorn (`unicorn` o `unicorn.exe`, compilado con
`--features embeddings`) y la skill (`skills/unicorn/SKILL.md`), que se instala tal cual.
Nada de eso se versiona.
