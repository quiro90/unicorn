# 03 — El Manager y la extensión

- `clients.go`: Pi con hook de tipo extensión: destino `<agent-dir>/extensions/unicorn.ts`, con `PI_CODING_AGENT_DIR` como variable que mueve `~/.pi/agent`, y el aviso de `/reload`.
- `hooks.go`: un hook que es un archivo propio entero (no un grupo JSON fusionado). Escribir, saber si sigue instalado (la marca) y quitar (borrar el archivo) pasan por el mismo `hookSpec`, para que `registry.go`, `detect` y `pruneDeselected` no tengan un caso aparte.
- Tests: `TestClientTargets` con el destino y la variable; instalar, reinstalar sin duplicar, desmarcar y desinstalar borran el archivo; un `unicorn.ts` sin la marca (de la persona) no se toca.

- Hecho: `hookSpec.file` con tres clases (`mergedJSON`, `ownJSON` de Copilot y `tsExtension` de Pi) en lugar de dos booleanos (`mergeHooks`, `containsHooks`, `removeHookEntries`, `manualHint` con el aviso propio de un `unicorn.ts` ajeno), `editConfigFile` (antes `editJSONFile`) y `pi.go`; el aviso de PATH con espacios no cuenta a Pi (lanza sin shell). Tests: `TestClientTargets` (con `PI_CODING_AGENT_DIR`) y `TestPiExtensionFollowsTheSelection`.

Estado: done.
