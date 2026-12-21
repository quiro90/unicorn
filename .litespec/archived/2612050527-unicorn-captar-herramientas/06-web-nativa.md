# 06 Web nativa en más agentes

**Resultado:** la búsqueda y la lectura web nativas de Qwen, Qoder y Devin se niegan con `unicorn web …`, como ya pasa en Claude (`WebSearch`/`WebFetch`) y Gemini (`google_web_search`/`web_fetch`).

Requiere **00**: nombre y campos confirmados. Lo que no se confirme queda con la skill.

## Diseño

- Se extiende `hook.rs::web_replacement` con las filas que confirme 00:
  - Qwen: `web_search` (`query`) → `unicorn web 'QUERY'`; `web_fetch` → como Gemini si trae las URLs en `prompt`, o como Claude si trae `url` y `prompt`.
  - Qoder: `WebSearch`/`search_web`, `WebFetch`/`fetch_content`.
  - Devin: `webfetch` (no tiene búsqueda).
- Se reutilizan los dos armados de hoy (consulta; URL + pregunta). Solo se agrega cómo se lee cada entrada.
- Si falta la consulta o la URL: nada, como hoy.

## Tareas

- [x] `crates/unicorn-cli/src/hook.rs`: filas nuevas en `web_replacement` (usa la distinción de agentes de 05 si ya está; si no, la agrega) y tests por fila.
- [x] `installer/hooks.go`: sumar las herramientas web a los matchers de Qwen, Qoder y Devin; tests en Go.
- [x] Docs: `.litespec/docs/hook.md` («Web nativa») y la tabla de `unicorn-web` 00 no se toca (es historia); el hallazgo nuevo va en 00 de este spec.

## Aceptación

- Qwen `web_search {"query":"rust async"}` → deny con `unicorn web 'rust async'`.
- Devin `webfetch` con URL → deny con `unicorn web URL …`.
- Una herramienta sin confirmar → sin salida.

## Hecho

- `web_replacement`: Qwen `web_search` (`query`) se arma igual que `WebSearch`, y Qwen `web_fetch` (`url`, `prompt`) igual que `WebFetch`. Los campos están confirmados en 00.
- **Qoder y Devin (`webfetch`) quedan con la skill:** sus campos no están confirmados. Devin no tiene búsqueda web.
- Matcher de Qwen: se agregó en 05.
- **Checks (2026-12-05):** `native_web_tools_are_denied_with_unicorn_web`, con los casos de Qwen, más los tests de Go. Todo verde.

Docs: hook — web nativa de Qwen negada con `unicorn web`; Qoder y Devin quedan solo con la skill.
