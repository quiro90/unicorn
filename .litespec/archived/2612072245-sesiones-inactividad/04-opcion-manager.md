# 04 · Opción «Seguir procesando cuando no uso la PC»

## Resultado

- `[sessions] while_away = true` en `unicorn.toml` (por defecto `true`). En `false`, cada corrida hace solo la tanda base, como hoy.
- Avanzado › Memoria muestra un interruptor «Seguir procesando cuando no uso la PC» / «Keep processing while I'm away», editable solo con la memoria de sesiones activa (como el intervalo y el tope). Texto de ayuda: «Si la PC lleva 10 minutos sin uso y está enchufada, sigue con lo pendiente sin esperar a la próxima corrida. Al volver, termina el bloque en curso y se detiene.»

## Código

- `crates/unicorn-core/src/config/mod.rs`: `Sessions::while_away: bool` (default `true`) y la línea en el ejemplo de `unicorn.toml` del doc del módulo.
- `crates/unicorn-core/src/config/layer.rs`: `RawSessions::while_away: Option<bool>` y su fusión en `sessions`.
- `crates/unicorn-core/src/memory/sessions/run.rs`: `Status::while_away` (lo lee el Manager de `sessions-status`).
- `installer/sessions.go`:
  - `SessionsStatus.WhileAway bool` (`json:"while_away"`);
  - `SessionsSetWhileAway(on bool) error` con `writeSessions(... t["while_away"] = on)`, igual que `SessionsSetBudget`.
- `installer/frontend/src/views/Advanced.svelte`: el interruptor en la tarjeta de sesiones, con el mismo patrón de borrador y guardado que `interval` y `budget`. Bindings TS regenerados (versionados).

## Tareas

- [ ] Config y capa con test: sin la clave → `true`; con `false` → `false`.
- [ ] `Status` y `SessionsStatus` con `while_away`; test de Go de `SessionsSetWhileAway`, que escribe la clave sin tocar las demás.
- [ ] Interruptor en Avanzado, textos es/en, `npm run check` y `npm run build`.

## Aceptación

- Apagar la opción en el Manager deja `while_away = false` en `~/.unicorn/unicorn.toml`, y la siguiente corrida no hace tandas extra (`extra_rounds = 0`).

Docs: paso 07 (`cli.md` `[sessions]`, `instalador.md` Avanzado).
