# 04 Web: DDG bloqueado como bloqueo

Estado: done · Requiere: —

## Resultado

Cuando DuckDuckGo devuelve su página de desafío, Unicorn lo informa como bloqueo (`ddg ✗ blocked (bot check)`), no como cambio de formato, y deja de consultarlo durante el tiempo de salud que ya existe (1 h). Así no gasta la petición, ni el segundo de intervalo, en cada búsqueda.

## Hallazgos

- 2026-12-10, 7 de 7 búsquedas: `html.duckduckgo.com/html/?q=…` respondió **HTTP 202**, 15 KB, con `anomaly-modal` y sin `div.result`.
- `ddg.rs::parse` (49-58): sin `div.result` ni `div.no-results`, devuelve `unknown_format()`.
- `mod.rs::WebSource::record` (264-275): solo una key rechazada desactiva la fuente, y solo varios timeouts seguidos la apagan. Un error de formato «no es de la salud».
- `store.rs`: una fuente desactivada vuelve sola tras 1 h (`fuentes.md`, `store.rs`).

## Decisiones

- **`ddg.rs::parse`** distingue la página de desafío por su marca (`anomaly-modal` o el formulario de desafío) y devuelve un error de bloqueo propio (`blocked (bot check)`). El caso de diseño cambiado sigue como `unknown format`.
- **`record`:** un error de bloqueo desactiva la fuente con ese motivo, con la vuelta automática de 1 h. Vale para cualquier fuente que lo devuelva; hoy solo DDG lo detecta.
- **Lo que ve el agente:** el nombre del motor con `✗ blocked (bot check)` en la línea de motores, igual que hoy con los errores. Mientras está desactivado, aparece como desactivado (formato actual de las fuentes apagadas).
- Sin cambio de user-agent, sin imitar navegadores y sin reintentos para pasar el desafío (decisión del spec.md).

## Tareas

- [ ] `ddg.rs`: detectar el desafío y devolver el error de bloqueo.
- [ ] `web/util.rs` o `web/mod.rs`: el error de bloqueo y su reconocimiento en `record`.
- [ ] Tests con servidor en 127.0.0.1:
  - una respuesta 202 con `anomaly-modal` da `blocked (bot check)` y la salud queda desactivada con ese motivo;
  - una página sin resultados ni desafío sigue dando `unknown format` y no desactiva.
- [x] Docs: `fuentes.md`, tabla de motores (DDG: «best effort; si pide desafío, se apaga 1 h») y el párrafo de salud de `store.rs`.

## Aceptación

- `cargo test -p unicorn-core sources::` en verde, con los tests nuevos.
- Reproducción contra la red (si DDG sigue bloqueando): `unicorn web "Godot headless display server"` muestra `ddg ✗ blocked (bot check)` en la primera búsqueda. La segunda no hace la petición a DDG: se ve en `dev.jsonl` (`net fetch`), con una build `--debug`.

## Resultado de checks

- `ddg.rs::parse`: sin `div.result`, `div.no-results` da cero hits; `anomaly-modal` o `form[action*=anomaly]` da `Blocked`; cualquier otra cosa, `unknown format`. El selector se verificó contra la página real guardada en el diagnóstico.
- `mod.rs::record`: `Blocked` apaga la fuente con el motivo `asked for a bot check`, y vuelve sola tras 1 h. Un formato desconocido no la apaga.
- Fixtures: `ddg_challenge.html` (desafío) y `ddg_unknown.html` (diseño cambiado). Tests: `a_ddg_bot_check_is_reported_and_turns_ddg_off_for_a_while` y el de formato desconocido.
- En vivo: `ddg ✗ blocked (bot check)` en la cabecera de la búsqueda.

Docs: fuentes. Un desafío anti-bot de DDG se informa como bloqueo y apaga el motor 1 h.
