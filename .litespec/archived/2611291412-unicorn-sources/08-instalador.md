# 08 · Instalador

Execution: medium

**Prerrequisitos:** 07 (formato de `sources.toml` y marcadores de la skill).

**Resultado:** el instalador activa las fuentes web, ofrece los servidores MCP que encuentra en los clientes y genera la skill y el MCP mencionando solo lo activo.

## Decisiones
- Paso nuevo del asistente y flags `--web <lista|all|none>` y `--mcp-sources <lista|all|none>`. Por defecto: todas las web y ningún MCP.
- Los servidores detectados se leen con las rutas de `mcpconfig.go`. A `sources.toml` solo se escribe el nombre del servidor y su cliente de origen (la definición se sigue leyendo del cliente en tiempo de ejecución, así no se copian secretos).
- Escribe `~/.unicorn/sources.toml` con fusión mínima, como `config.toml`. Lo registra en `installations.json` y la desinstalación lo quita.
- `skill.go` filtra `<!-- sources: … -->` e inserta la lista de las fuentes activas.

## Tareas
- [ ] Opciones/plan, el paso del asistente y los flags.
- [ ] Detección de servidores MCP por cliente (excluyendo `unicorn`) y escritura de `sources.toml`.
- [ ] El filtro de la skill y los tests (`options_test.go`, `skill_test.go` y un test nuevo de `sources.toml`) con `environment` inyectado.

**Nota de revisión:** el paso 12 reemplaza los flags `--web`/`--mcp-sources`, los multiselect y los placeholders de nombres MCP. El resto de lo hecho aquí sigue vigente.

**Hecho (2026-11-29).** Executed: executor; corrections: 1 (`sources.toml` como lista de MCP permitidos, y lectura de `projects.<ruta>.mcpServers` en el instalador).
- Evidencia: `go vet ./...` y `go test ./...` en verde (`TestRepoSkillTemplate`: 3 motores × 4 combinaciones de fuentes, todas ≤25 líneas; `TestRunWebNoneSkillMentionsNoSources`; `TestInstallWritesSourcesWithoutSecrets`; `TestWriteSourcesKeepsForeignKeys`; `TestUninstallRemovesSources`). Cargo fmt, clippy (con y sin `--no-default-features`) y test en verde (core `tests/mcp_source.rs` 14).
- Regla de MCP activos (decisión del padre, coherente con el acuerdo 8):
  - si algún `sources.toml` define `mcp` (aunque esté vacío), solo se ofrecen esos;
  - si no lo define ninguno, se ofrecen todos los stdio descubiertos;
  - una `[mcp.x]` sin `command` toma la definición del cliente.
- Go: `installer/sources.go` (catálogo de las 9 fuentes, `selection`, `detectMCPServers`, `applySources`/`writeSources`); los flags `--web` (all) y `--mcp-sources` (none); `skill.go` filtra `engine|sources` y reemplaza `{{web_sources}}`/`{{mcp_sources}}` por los nombres separados por comas; `sources.toml` queda registrado y se desinstala.

Docs: instalador.md — los flags `--web`/`--mcp-sources` y el paso de fuentes; `sources.toml` solo guarda nombres (`web = [...]`, `[mcp.x]` vacías), nunca command ni env; la skill filtra `<!-- sources: … -->`.

## Aceptación
- `go vet ./... && go test ./...` en `installer/`.
- Con `--web none`, la skill instalada no menciona `--web` ni ninguna fuente web.
- Un fixture de `.claude.json` con un MCP con `env` secreto: `sources.toml` no contiene el secreto.
