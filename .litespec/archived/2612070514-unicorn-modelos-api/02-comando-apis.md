# 02 · `unicorn apis` oculto

Estado: done. Requiere: 01.

## Resultado

El Manager obtiene de Rust, en JSON, qué API y motores hay, sus opciones y el estado de `apis.toml`, y puede validar un archivo antes de escribirlo. Mismo patrón que `unicorn settings` (`crates/unicorn-cli/src/settings.rs`).

## Comando

- `unicorn apis` → JSON:
  - `file_error`: motivo si el archivo no se puede leer o parsear; si no, vacío.
  - `apis`: una fila por API y motor con key, en el orden de la cadena: `name`, `stage` (`answer`/`search`), `recommended`, `alternative` (vacío si no hay; vacío también en los motores), `model` y `url` guardados (vacíos si no hay entrada), `problem` (vacío si la entrada es válida).
  - `unknown`: secciones que no se reconocieron.
- `unicorn apis --check ARCHIVO` → sale 0 si el archivo es legible y todas sus entradas son válidas; si no, sale con error y el primer problema en el mensaje.

## Decisiones locales

- Oculto (como `memory` y `settings`): es para el Manager, no para el agente.
- Mensajes de problema cortos y en inglés; el Manager los muestra tal cual en el detalle.

## Tareas

- [x] Subcomando y su registro en la CLI.
- [x] Tests: JSON sin archivo (recomendados y alternativas del paso 01), con una entrada válida, con una inválida (`problem`), con archivo roto (`file_error`), con sección desconocida (`unknown`); `--check` sale 0 y con error.

## Aceptación

`cargo test --workspace`.
