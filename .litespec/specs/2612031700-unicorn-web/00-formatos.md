# 00 Formatos de proveedores y herramientas web de los agentes

**Estado:** done (2026-12-03).

**Resultado:** el formato exacto de cada API y de cada herramienta web nativa, confirmado en la documentación oficial, para que 03 y 05 no tengan que investigar.

## Contrato

Por **API**, anotar en "Hecho": endpoint, autenticación (cabecera), forma del pedido (pregunta, instrucción "resumida y concreta", tope de tokens de salida), dónde vienen el texto y las citas, códigos de clave inválida y de cuota agotada, y la URL oficial para crear la clave (la que muestra el instalador).

- Inteligentes: Brave Answers (`/res/v1/chat/completions`, plan de IA), Google Gemini con Google Search, Perplexity Sonar, OpenAI (`web_search` en Responses), Grok (xAI, búsqueda web).
- De búsqueda: Brave Search (lo que hoy usa `sources/web/brave.rs`), Perplexity Search.
- Confirmar si una misma clave de Brave sirve para Answers y Search, y si una de Perplexity sirve para Sonar y Search.

Por **agente con hook** (tabla `hookSpecs` en `installer/hooks.go`): nombre de la herramienta de búsqueda web y de lectura de URL nativas, sus campos de entrada (consulta, URL, prompt) y si el hook antes de la herramienta puede negarlas con un motivo. Candidatas: Claude Code `WebSearch`/`WebFetch`; Gemini CLI `google_web_search`/`web_fetch`; Qwen Code `web_search`/`web_fetch`; Codex, Qoder y Devin, a confirmar.

## Tareas

- [x] Leer la documentación de cada API y llenar la tabla.
- [x] Leer la documentación de hooks de cada agente para sus herramientas web.
- [x] Codex: cómo se usan varios perfiles (`CODEX_HOME`, carpetas `~/.codex*`) y dónde lee cada uno sus hooks y skills (para el paso 06).
- [x] Cualquier dato no confirmado queda marcado así, y su proveedor o herramienta queda fuera de 03 o 05 hasta confirmarlo.

## Aceptación

- Ninguna API ni herramienta web entra en 03 o 05 sin su formato confirmado en la documentación oficial (con fecha y URL).

## Hecho

Leído en la documentación oficial el 2026-12-03. Los ids de modelo cambian seguido: van como valor por defecto configurable en `[web.models]`, no fijos en el código.

### API

| API | Pedido | Texto y citas | Clave |
|---|---|---|---|
| Brave Answers | `POST https://api.search.brave.com/res/v1/chat/completions`, `x-subscription-token`; `{"model":"brave","messages":[un solo user],"stream":true,"enable_citations":true}` (un solo mensaje: con system o historia da 422) | SSE: `choices[0].delta.content`; citas como texto `<citation>{"url",…}</citation>`, uso en `<usage>`; las citas solo existen con `stream: true` | panel de Brave, plan Answers |
| Brave Search | `GET https://api.search.brave.com/res/v1/web/search?q=&count=`, `X-Subscription-Token` | `web.results[].{title,url,description}` | plan Search |
| Gemini | `POST https://generativelanguage.googleapis.com/v1beta/models/<modelo>:generateContent`, `x-goog-api-key`; `{"contents":[{"parts":[{"text":…}]}],"tools":[{"google_search":{}}]}`; modelo por defecto `gemini-3.5-flash-lite` | `candidates[0].content.parts[].text`; `groundingMetadata.groundingChunks[].web.{uri,title}` (uri: enlace de redirección de Google) | https://aistudio.google.com/apikey; 5.000 búsquedas gratis por mes (Gemini 3+) |
| Perplexity (respuesta) | Sonar ya no está documentado: la doc remite a la Agent API. `POST https://api.perplexity.ai/v1/responses`, `Authorization: Bearer`; `{"input":…,"effort":"low"}` | `output[].content[]` de tipo `output_text`; ítem `search_results` con `results[].{id,title,url,snippet}`; en el texto, `[web:n]` | https://console.perplexity.ai/project/keys |
| Perplexity Search | `POST https://api.perplexity.ai/search`, `Authorization: Bearer`; `{"query","max_results"}` | `results[].{title,url,snippet}` | misma clave que la Agent API (documentado) |
| OpenAI | `POST https://api.openai.com/v1/responses`, `Authorization: Bearer`; `{"model":"gpt-6.2-astra","tools":[{"type":"web_search"}],"input":…}` | ítem `message` → `content[].text`; `annotations[]` `url_citation` `{url,title}` | https://platform.openai.com/api-keys |
| Grok | `POST https://api.x.ai/v1/responses`, `Authorization: Bearer`; `{"model":"grok-4.7","input":[{"role":"user","content":…}],"tools":[{"type":"web_search"}],"include":["no_inline_citations"]}` | ítem `message` → `content[]` `output_text`; `citations` (lista de URLs) y `annotations[]` `url_citation` | https://console.x.ai/ |

- **Errores:** solo Brave los documenta (429 `RATE_LIMITED`/`QUOTA_LIMITED`, 402 `CREDIT_EXHAUSTED`/`USAGE_LIMIT_EXCEEDED`, 422 parámetros). Para el resto no hay lista confirmada. Decisión: cualquier respuesta que no sea 2xx, tiempo agotado, JSON inesperado o texto vacío = fallo → siguiente proveedor. No hace falta distinguir el motivo.
- **Brave, una clave para los dos planes:** no confirmado. Las claves son por suscripción y los planes Search y Answers son distintos. Se mantiene el diseño: dos claves, con Enter para reutilizar.
- **Tope de tokens:** no confirmado en Brave ni en Perplexity Agent. Se pide "concisa" en la instrucción y unicorn recorta a `answer_tokens` en todos.
- **"Perplexity Sonar" pasa a llamarse "Perplexity"** en el menú (usa la Agent API).

### Herramientas web de los agentes

| Agente | Búsqueda | Lectura de URL | Negar |
|---|---|---|---|
| Claude Code | `WebSearch` (`query`) | `WebFetch` (`url`, `prompt`) | `hookSpecificOutput.permissionDecision: "deny"` + `permissionDecisionReason` (ya usado para `Grep`/`Glob`) |
| Gemini CLI | `google_web_search` (`query`) | `web_fetch` (`prompt` con las URLs dentro) | `{"decision":"deny","reason":…}` |
| Codex | `WebSearch` es una herramienta alojada: el hook **no** la ve | — | queda con skill para la web |
| Qwen Code | sin confirmar (doc 404) | — | queda con skill para la web |
| Qoder | `search_web`/`WebSearch`, `fetch_content`/`WebFetch`; campos sin confirmar | | queda con skill para la web |
| Devin | sin búsqueda; `webfetch`, campos sin confirmar | | queda con skill para la web |

- Aviso de la doc de Gemini CLI: lo reemplazó Antigravity CLI el 2026-06-18. Se mantiene igual que en `unicorn-hooks`.
- **Perfiles de Codex:** documentado solo `CODEX_HOME` (por defecto `~/.codex`, con `hooks.json` adentro). No está documentado usar varias carpetas como perfiles ni dónde van sus skills. Supuesto para el paso 06: un perfil es una carpeta `~/.codex*` con `config.toml`; hooks en `<perfil>/hooks.json` y skill en `<perfil>/skills/unicorn/`.

Fuentes: api-dashboard.search.brave.com (answers, web-search, pricing, rate-limiting), docs.perplexity.ai (portada, quickstart, llms.txt), aistudio.google.com/docs (google-search, models, api-key), developers.openai.com (tools-web-search, responses), docs.grok.com (search-tools, citations), code.claude.com/docs/en/hooks y tools-reference, geminicli.com/docs (hooks/reference, tools/web-search, tools/web-fetch), learn.chatgpt.com/docs/hooks, docs.qoder.com/extensions/hooks.md, docs.devin.ai/cli/extensibility/hooks.

Docs: fuentes (formatos de API confirmados, falla = siguiente), instalador (Perplexity con una sola clave; perfiles de Codex supuestos).
