# payload

Esta carpeta se embebe en el instalador con `go:embed`.

Antes de compilar el instalador, `scripts/build.ps1` copia aquí el binario
completo de unicorn (`unicorn` o `unicorn.exe`, compilado con
`--features embeddings`) y la plantilla de la skill (`skills/unicorn/SKILL.md`).
Nada de eso se versiona.
