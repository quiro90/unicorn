# 01 · El post-tool lee la salida completa

Requiere: 00

## Resultado

Si el evento trae la ruta de la salida completa (`persistedOutputPath` en Claude Code), `shell_run` la lee y `after::reduce` analiza todo, no la vista previa.

## Decisiones locales

- Se lee como máximo `run.max_lines` líneas o unos pocos MB; lo que pase de ahí se cuenta, no se analiza.
- Si el archivo no existe o no se puede leer, se usa la vista previa como hoy (ante la duda, no actuar).
- Con el archivo del agente, el marcador apunta a **ese** archivo y no se copia a `after/`. `after/` queda para los agentes que no guardan la salida (Copilot, si 00 lo confirma).
- La respuesta mantiene la forma de la herramienta: solo cambia `stdout`.

## Tareas

- [ ] `ShellRun` con la ruta opcional de la salida completa; `shell_run` la lee para Claude Code.
- [ ] `after::Ran` recibe la salida completa y, si existe, la ruta para el marcador.
- [ ] Tests: evento con vista previa + ruta (lee el archivo y reduce); ruta inexistente (usa la vista previa); sin ruta (igual que hoy).

## Aceptación

- `cargo test -p unicorn-cli hook` y `cargo test -p unicorn-core after` pasan.

Docs: pendiente (paso 06).
