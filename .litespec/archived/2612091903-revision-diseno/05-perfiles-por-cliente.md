# 05 Go + TS: perfiles por cliente desde la tabla

Estado: done · Requiere: —

## Resultado

Que un cliente tenga perfiles (varias carpetas de configuración) se declara en su fila de `clients`. `Plan`, `ApplyRequest`, `State`, la detección, la desinstalación y la ventana leen los perfiles por nombre de cliente. Para sumar uno nuevo alcanza con agregar una fila con su detector. Los archivos en disco y lo que se ve en la ventana no cambian.

## Hallazgos (árbol del 2026-12-09)

Hoy los tres clientes con perfiles (Claude Code, Codex y MiniMax Code) están escritos uno por uno en estos sitios:

| Sitio | Qué repite |
|---|---|
| `profiles.go:13-21` | `profileKind` (`noProfiles`, `claudeProfile`, `codexProfile`, `minimaxProfile`) |
| `profiles.go:25` | `profiles struct{ claude, codex, minimax []string }` |
| `profiles.go:80-82` | `allProfiles()` arma la struct con los tres detectores |
| `profiles.go:85-94` | `of(kind)`: `switch` por familia |
| `plan.go:15-17` | `Plan.ClaudeProfiles`, `CodexProfiles`, `MiniMaxProfiles` |
| `plan.go:33-35` | `plan.profiles()` |
| `plan.go:52-67` | `newPlan`: tres `if has(…)` con `knownProfiles` |
| `service.go:32-34` | `ApplyRequest`: tres campos JSON |
| `state.go:26-28`, `111-113` | `State`: tres campos y tres asignaciones |
| `state.go:151-152` | `clientDetected`: `allProfiles().of(client.profile)` |
| `install.go::appliedRequest` | tres líneas `selectedPaths` |
| `clients.go:32`, `53`, `57`, `92` | `profile profileKind` en el tipo y en tres filas |
| `hooks.go:84-97`, `clients.go:167-180` | `userHookFiles` y `userSkillRoots` reciben la struct `profiles` |
| `uninstall.go:83` | `detect`: `env.allProfiles()` |
| `frontend/src/lib/app.svelte.ts:147-149`, `162-164`, `272-283` | el borrador `claude`/`codex`/`minimax`, `request()` y `PROFILE_CLIENTS` |
| `frontend/src/components/AgentCards.svelte:24-27` | `profilesOf` busca en `PROFILE_CLIENTS` |
| Tests | 21 referencias en `clients_test.go`, `hooks_test.go`, `service_test.go`, `skill_test.go` y `uninstall_test.go` |

**Cambio que hoy obliga a tocar todo junto:** darle perfiles a un cuarto cliente, por ejemplo Gemini con `GEMINI_CLI_HOME`, exige unos 15 sitios en 8 archivos más los bindings. Así se agregó MiniMax.

**Precedente en la misma tabla:** `Client.detectDir func(env environment, client Client) string` (`clients.go:20`) ya es una función por fila. Los perfiles siguen ese mismo patrón.

## Decisiones

- **Tipo `Client`:** `profile profileKind` se reemplaza por `profiles func(env environment) []string`. Es `nil` si el cliente no tiene perfiles; si no, es el detector que ya existe (`environment.claudeProfiles`, `codexProfiles` o `minimaxProfiles`, como method values). Se conserva `profileSkills`. Los detectores siguen separados porque cada uno tiene su regla (MiniMax exige `config.yaml` y descarta la raíz que no existe).
- **Elegidos:** `type chosenProfiles map[string][]string` (nuevo), con el nombre del cliente como clave. Reemplaza a `profiles` y a `of()`. `userHookFiles` y `userSkillRoots` reciben `chosenProfiles` y leen `chosen[client.Name]`.
- **`Plan.Profiles chosenProfiles`** reemplaza los tres campos y `plan.profiles()`. `newPlan` recorre los clientes elegidos que tienen `profiles != nil` y aplica `knownProfiles(req.Profiles[c.Name], c.profiles(env), lang)`. Los perfiles pedidos para un cliente no elegido se siguen ignorando, como hoy hace `has()`.
- **`env.allProfiles()`** pasa a devolver `chosenProfiles` con todos los clientes que tienen detector. Lo usan `detect` (desinstalar) y `clientDetected` (`allProfiles()[client.Name]`).
- **JSON (`breaking-approved`, solo entre Go y su frontend):**
  - `ApplyRequest.Profiles map[string][]string` (`json:"profiles"`) reemplaza `claudeProfiles`, `codexProfiles` y `minimaxProfiles`.
  - `ClientState.Profiles []ProfileState` (`json:"profiles"`, `nil` si el cliente no tiene perfiles) reemplaza los tres campos de `State`. Así cada tarjeta lleva sus perfiles y la ventana deja de necesitar una tabla propia.
- **`appliedRequest`:** arma `req.Profiles` desde `state.Clients[i].Profiles` elegidos.
- **Frontend:**
  - el borrador pasa a `profiles: SvelteMap<string, SvelteSet<string>>`, con el nombre del cliente como clave;
  - se borra `PROFILE_CLIENTS`;
  - `chosenProfiles(d)` recorre `d.clients` y `d.profiles`;
  - la detección de cambios sin aplicar (`app.svelte.ts:108`) recorre `state.clients` con `profiles`;
  - `request()` envía `profiles: Object.fromEntries(…)`;
  - `AgentCards.profilesOf(name)` usa `client.profiles` y el `Set` del borrador.
- Los textos de la ventana no cambian. `installations.json` no cambia.

## Tareas

- [x] `clients.go`: campo `profiles` y filas de Codex, Claude Code y MiniMax Code. Actualizar el comentario del campo.
- [x] `profiles.go`: borrar `profileKind`, `profiles` y `of`; `chosenProfiles` (nuevo); `allProfiles` devuelve el mapa.
- [x] `plan.go`: `Plan.Profiles`, `newPlan` en un solo bucle; borrar `plan.profiles()`.
- [x] `service.go`: `ApplyRequest.Profiles`. `state.go`: `ClientState.Profiles`, borrar los tres campos de `State` y sus asignaciones; ajustar `clientDetected`.
- [x] `install.go::appliedRequest`, `hooks.go` (`userHookFiles`, `installHooks`), `skill.go` (`installSkills`), `clients.go` (`userSkillRoots`) y `uninstall.go` (`detect`).
- [x] Tests Go: ajustar las 21 referencias. Test nuevo en `clients_test.go`: todo cliente con `profiles != nil` aparece en `State` con `Profiles` no nulo, y todo cliente sin perfiles lo tiene nulo. Así se detecta una fila a medio hacer.
- [x] `wails3 generate bindings -ts -i` y ajustar `frontend/src/lib/app.svelte.ts` y `components/AgentCards.svelte`.
- [x] Docs `instalador.md`:
  - tabla de `State()` (línea 40): «perfiles de Claude Code, Codex y MiniMax Code» pasa a «perfiles en cada cliente que los tiene (`ClientState.profiles`)»;
  - «Tabla única» (línea 54): el detector de perfiles es parte de la fila.

## Aceptación

- Requeridos: `cd installer && gofmt -l . && go vet ./... && go test ./...`, y `cd installer/frontend && npm run check && npm run build`.
- Tests que tienen que seguir cubriendo el comportamiento: los de perfiles de Claude Code (`.claude.json` y `~/.claude*`), Codex (`config.toml`) y MiniMax (`MINIMAX_DATA_DIR` y `MAVIS_DATA_DIR`) en `clients_test.go`; los hooks por perfil en `hooks_test.go`; la skill por perfil en `skill_test.go`; `detect` en todos los perfiles en `uninstall_test.go`; `newPlan` con un perfil desconocido o sin perfiles elegidos en `service_test.go`.
- Grep de cierre: `grep -rn "ClaudeProfiles\|CodexProfiles\|MiniMaxProfiles\|profileKind\|PROFILE_CLIENTS\|claudeProfiles\|minimaxProfiles\|codexProfiles" installer --include=*.go --include=*.ts --include=*.svelte` sin resultados fuera de los detectores `environment.claudeProfiles()`, `codexProfiles()` y `minimaxProfiles()` y de los bindings regenerados.
- Diff de los bindings: solo en `ApplyRequest`, `State` y `ClientState`.
- Prueba en la app (la hace el usuario):
  1. con dos perfiles de Claude Code, marcar uno solo y aplicar → el hook queda solo en ese `settings.json`;
  2. reabrir el Manager → sigue marcado ese perfil;
  3. desmarcar Codex y aplicar → se quita su `hooks.json`.

## Resultado de checks

- Hecho el 2026-12-09, todo ok:
  - `gofmt -l .` vacío, `go vet ./...` y `go test ./...`;
  - `npm run check`: 0 errores y 0 avisos en 190 archivos;
  - `npm run build`.
- **Test nuevo** `TestStateReportsProfilesOnlyForClientsThatHaveThem`, en `clients_test.go`. Agregué el helper `profilesOf(state, name)` en `helpers_test.go`.
- **Bindings:** `wails3 generate bindings -ts -i`. En `models.ts`, `ApplyRequest` y `State` pierden los tres campos, y `ApplyRequest.profiles` y `ClientState.profiles` son nuevos. El diff de `managerservice.ts` (comentarios de `Uninstall`) ya existía antes de este cambio.
- **Grep:** solo quedan los detectores `environment.claudeProfiles`, `codexProfiles` y `minimaxProfiles`, sus comentarios y sus tests.
- **Diferencia visible menor:** la lista «Perfiles» del resumen del asistente (`Wizard.svelte`) sigue ahora el orden de la tabla `clients` (Codex antes que Claude Code). Antes seguía el orden de la vieja `PROFILE_CLIENTS`.
- **Prueba en la app:** pendiente; la hace el usuario.

Docs: instalador. Cada fila de `clients` declara su detector de perfiles (`Client.profiles`, `nil` si no tiene). `Plan.Profiles` y `ApplyRequest.profiles` son mapas por nombre de cliente, y `State` informa los perfiles en `ClientState.profiles`.
