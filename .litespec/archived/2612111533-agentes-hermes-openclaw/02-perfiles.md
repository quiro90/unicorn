# 02 — Perfiles de Hermes y OpenClaw en el Manager

En `installer/profiles.go`, con el mismo estilo que `claudeProfiles` y `codexProfiles`.

## OpenClaw

```go
// openclawProfiles: $OPENCLAW_STATE_DIR (o ~/.openclaw) y cada ~/.openclaw-<nombre> con su
// openclaw.json (`openclaw --profile <nombre>`).
func (env environment) openclawProfiles() []string
```

- `profilesUnder(".openclaw", "OPENCLAW_STATE_DIR", tiene openclaw.json)`, sin código nuevo de búsqueda.
- Si `OPENCLAW_CONFIG_PATH` está definido, el criterio del principal mira ese archivo. Va en una función chica `openclawConfig(dir)`, para que la regla esté en un solo lugar.

## Hermes

```go
// hermesProfiles: $HERMES_HOME (o ~/.hermes) y cada ~/.hermes/profiles/<nombre> con
// config.yaml. Los perfiles están dentro de la carpeta principal, no al lado.
func (env environment) hermesProfiles() []string
```

- Función hermana `profilesInside(primary, sub string, isProfile)`, con el mismo `isProfile`. No se toca `profilesUnder`.
- Si el paso 00 confirma que con `HERMES_HOME` apuntando a un perfil no hay que listar `profiles/` de nuevo, se respeta.
- `active_profile` no se usa. La ventana muestra todos.

## Filas en `clients.go`

- `{Name: "Hermes Agent", UserSkills: ".hermes/skills", profiles: environment.hermesProfiles, profileSkills: "skills", hook: …, note: …}`.
- `{Name: "OpenClaw", UserSkills: ".openclaw/skills", profiles: environment.openclawProfiles, profileSkills: "skills", hook: …, note: …}`.
- Se actualizan el comentario de fuentes y fechas de `clients` (2026-12-11), y la lista de quiénes comparten `~/.agents/skills` (OpenClaw la **lee** pero no se instala ahí).

## Tests

- `TestClientTargets`: con `HERMES_HOME`, `OPENCLAW_STATE_DIR` y `OPENCLAW_CONFIG_PATH`, y con perfiles en un home temporal.
- Una carpeta sin `config.yaml` u `openclaw.json` no cuenta como perfil.
- `~/.openclaw-x` sin `openclaw.json` no cuenta.
- `~/.hermes/profiles/x` sin `config.yaml` no cuenta.

Estado: done.
