# 05 Instalador: hook o skill

**Estado:** done (2026-12-03).

**Resultado:** el instalador no pregunta "Skill / MCP". Por cada cliente elegido pone el hook, si lo soporta, o si no la skill. Registro y desinstalación incluidos.

## Contrato

- **Sin MCP:** se borran `mcpconfig.go`, `mcp_toml.go` y sus tests, `kindMCP`, `--components` y la pregunta de componentes del asistente. `Plan.Skill` y `Plan.MCP` desaparecen.
- **Tabla de hooks** (`hooks.go`, como antes `mcpSpecs`): por cliente, el archivo de usuario y de proyecto, la familia de formato y el `matcher`, según el paso 00. Un cliente que no está en la tabla recibe la skill.
- **Qué se escribe:**
  - Dos entradas, inicio de sesión y antes de la herramienta, con el comando **con ruta absoluta**: `<home>/bin/unicorn hook … --agent <cliente>`. No depende del PATH (que puede faltar con `--no-path`).
  - Fusión mínima JSON por posición, con `.bak-unicorn`: es la de `mcp_json.go`, que se generaliza.
  - El alcance (`--scope`) elige el archivo de usuario o el de proyecto.
- **Perfiles de Claude Code:** igual que antes con el MCP. Los hooks van al `settings.json` de cada perfil.
- **Avisos al terminar:** Codex necesita aprobar el hook una vez con `/hooks`. Qwen y Qoder necesitan confiar en el proyecto si el alcance es de proyecto.
- **Resumen final:** por cliente, `hook` o `skill`.
- **Registro:** `kindHook` con el archivo. La desinstalación quita solo las entradas cuyo comando contiene `unicorn hook` y deja el resto del archivo intacto.
- **`--agents-md`:** sin cambios.
- **Sin legado:** no se detectan ni se quitan entradas MCP de versiones anteriores ni `kind: mcp` del registro (el usuario limpia a mano).
- **Carpetas compartidas:** si la skill de un cliente sin hook cae en una carpeta que también lee un cliente con hook, se instala igual. Hook y skill conviven (ver `spec.md`).

## Tareas

- [x] Quitar el MCP (código, flags, pregunta, tests).
- [x] `hooks.go` con la tabla y la escritura; generalizar la fusión JSON.
- [x] Elección automática hook o skill en `plan.go` y `install.go`.
- [x] Registro, detección y desinstalación de hooks.
- [x] Tests: cada familia escribe lo esperado; un archivo con otros hooks se conserva; instalar dos veces no duplica; la desinstalación quita solo lo de unicorn; un cliente sin hook recibe la skill.

## Aceptación

- `go vet ./...` y `go test ./...` en verde.

## Hecho

- Borrados `mcpconfig.go`, `mcp_toml.go`, `mcpconfig_test.go`, `--components`, la pregunta "Skill / MCP", `Plan.Skill`, `Plan.MCP` y `kindMCP`. `mcp_json.go` pasó a `json_edit.go`, con `upsertElement`, `removeElements`, `removeMember`, `elementsAt` y `scanElements` para los arreglos de hooks.
- `hooks.go`: `hookSpecs` (6 clientes), `installHooks`, `removeHookEntries`, `containsHooks`, `editJSONFile` y avisos por cliente. Devin: `%APPDATA%\devin\config.json` en Windows y el archivo de proyecto sin raíz `hooks`.
- No usa la forma `args` (sin shell) que mencionaba el paso 00: si un cliente no la entendiera, correría `unicorn` sin argumentos y saldría con 2, que en Claude bloquea. Se usa la línea de comando: con espacios en la ruta, `unicorn` del PATH. Si falla, el cliente sigue con su comando.
- El asistente explica hook o skill al elegir clientes; el resumen muestra `Cliente (hook)` o `Cliente (skill)`.
- Tests: `hooks_test.go` (archivo nuevo exacto, conserva lo ajeno byte a byte y vuelve al original al quitar, reinstalar sin duplicar, archivo compacto, JSONC sin tocar, formas inesperadas, cada cliente con su archivo, matcher y agente, archivos de usuario, ruta con espacios, posiciones al quitar, resumen). `uninstall_test.go` y `skill_test.go` reescritos para hooks.
