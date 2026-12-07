# 06 · El Manager registra el evento post

Requiere: 00, 05

## Resultado

Al instalar o reinstalar los hooks, cada cliente que entró en 00 recibe el evento post con el matcher de su shell, junto a los que ya tiene.

| Cliente | Qué se escribe |
|---|---|
| Claude Code | grupo `PostToolUse`, matcher `Bash\|PowerShell`, `<bin> hook post-tool --agent claude` |
| Gemini CLI | grupo `AfterTool`, matcher `run_shell_command` (solo si entró) |
| Copilot CLI | cliente nuevo: su archivo de hooks a nivel usuario (solo si entró y está documentado) |
| OpenCode | cliente nuevo: plugin JS mínimo a nivel usuario que llama a `unicorn hook post-tool --agent opencode` (solo si entró) |

## Decisiones locales

- Mismo mecanismo que hoy: reinstalar reemplaza el grupo de unicorn (`isUnicornGroup`) y no lo duplica.
- Desinstalar quita también el evento post y, si existen, el plugin de OpenCode y los hooks de Copilot.
- Un cliente nuevo aparece en Agentes como los demás. Si su instalación no está documentada, no se agrega (queda anotado en 00).

## Tareas

- [ ] `hooks.go`: el evento post por cliente.
- [ ] Clientes nuevos en `clients.go` (si 00 los confirma), con su ruta por `environment` para testear.
- [ ] Tests en Go: instalar y reinstalar escriben un solo grupo post; desinstalar lo quita; el plugin de OpenCode se escribe y se borra.
- [ ] Bindings TS si cambia la lista de clientes.

## Aceptación

- `go test ./...` pasa; con un home temporal, la configuración de Claude Code tiene `PreToolUse` y `PostToolUse` de unicorn.

Docs: pendiente (paso 07).
