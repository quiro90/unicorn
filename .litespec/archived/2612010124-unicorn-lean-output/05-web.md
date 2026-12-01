# 05 Fuente web

**Estado:** done (2026-12-01).

**Resultado:** las preguntas web (`w01`–`w03`) se resuelven con Unicorn igual que con WebFetch, y cuando algo falla el error se explica.

## Hallazgos (v0.1.2)

- `github.com/.../releases/tag/v1.1.0` devolvió solo el título; `read --query` y `--max-chars` salieron vacíos.
- `github.com/.../commits/master` quedó bloqueado por `robots.txt` (`sources/net.rs`).
- `api.github.com/.../commits/master` volvió vacío. WebFetch sí lo leyó.
- Codex (sandbox): "base de datos de solo lectura" en todas las consultas web: la caché de fuentes no pudo escribir.

## Contrato

- **GitHub:** las URL de `github.com` de releases, tags, commits e issues se resuelven por la API pública (`api.github.com`) y el JSON se presenta como texto legible. Sin token, con el límite público.
- **JSON:** las respuestas JSON de cualquier API pública se aceptan como contenido.
- **Errores explícitos** en lugar de una salida vacía:
  - `BLOCKED: robots.txt`;
  - `EMPTY BODY` (la página necesita JS);
  - `HTTP 403/429`.
  Cada uno sugiere otra fuente (por ejemplo, la API).
- **Base de datos de solo lectura:** si la caché no se puede escribir, la consulta sigue sin caché y avisa `CACHE: off (read-only)`.
- **`robots.txt`:** a decidir con el usuario si se respeta en una lectura que pidió el agente, de una URL puntual.

## Tareas

- [x] Adaptador de GitHub en `sources/`.
- [x] Contenido JSON.
- [x] Errores explícitos (compact y JSON).
- [x] Modo sin caché.
- [ ] ~~Tests con un servidor local (como `fake-mcp`) para vacío, robots, JSON y caché de solo lectura.~~ (desvío, ver Hecho)

## Aceptación

- `w01`–`w03` con la variante unicorn (Sonnet, 1 corrida): las mismas respuestas que native.
- Con la carpeta del índice en solo lectura, la búsqueda web responde.

## Hecho

- Las páginas de `github.com` (commits, releases, tags, issues/PR, raíz) se leen por la API pública (`github_api`), y su JSON se entrega un campo por línea sin URLs ni ids (`readable_json`). Las líneas de más de 300 caracteres se parten (`wrap_long_lines`), así `read` no queda vacío.
- Caché de solo lectura: `Store::open_default` cae a una base en memoria con un aviso, y los errores de lectura/escritura de la caché ya no hacen fallar la consulta. Verificado con la base en solo lectura.
- Desvío: `robots.txt` se sigue respetando (GitHub se resuelve por la API, no saltándolo). Los tests son unitarios (`github_api`, JSON, líneas largas); no se armó un servidor local para vacío/robots/caché.
