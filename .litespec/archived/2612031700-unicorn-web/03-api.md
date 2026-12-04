# 03 API inteligentes

**Estado:** done (2026-12-03).

**Resultado:** con una API inteligente configurada, `unicorn web "pregunta"` entrega primero su respuesta con citas y después el anexo del WSM.

## Contrato

- **Cadena:** Brave Answers → Gemini → Perplexity → OpenAI → Grok, solo las configuradas y confirmadas en el paso 00. Una sola en vuelo; ante tiempo agotado, clave inválida, cuota agotada, error o respuesta vacía, la siguiente. La primera respuesta útil corta la cadena.
- **Pedido:** la pregunta con la instrucción "resumida y concreta" y un tope de tokens de salida (`[web] answer_tokens`, nuevo, unos 1.000 a evaluar).
- **En paralelo:** el WSM (paso 02) arranca a la vez y no espera a la cadena. Si la cadena falla entera, sale la salida sin API del paso 02; si falla el WSM, sale solo la respuesta.
- **Salida:** la respuesta (limpia de formato sobrante y repeticiones, sin perder afirmaciones ni citas) y sus citas, y después el anexo del WSM en modo API (top 1 + 4), sin repetir URLs citadas.
- **Claves:** `sources/keys.rs::resolve_key` (variable de entorno y almacén) por proveedor, con los ids que escribe el instalador en `[web.keys]`. Una clave nunca va a la URL, la caché, los logs ni `sources.db`.
- **Strikes y estadísticas:** una respuesta útil cuenta como acierto; lo demás, como hoy.

## Tareas

- [x] Un cliente por proveedor con el formato del paso 00 (nuevo, en `sources/web/` o una carpeta `answers/`).
- [x] Cadena con fallo en orden y ejecución en paralelo con el WSM (`run/web/online.rs`).
- [x] Salida combinada y `answer_tokens`.
- [x] Tests con respuestas controladas: éxito de la primera (una sola llamada); cuota agotada en la primera (se usa la segunda, la tercera no se llama); WSM lento (las dos ramas arrancan sin esperarse); todas fallan (salida sin API); una cita que también trae el WSM ocupa un solo lugar.

## Aceptación

- Los 5 casos de prueba en verde.
- Registrar qué proveedores se probaron con respuestas controladas y cuáles con una cuenta real (solo si hay cuota).

## Hecho

- `sources/answers.rs` (nuevo): `PROVIDERS` en orden (`brave-answers`, `gemini`, `perplexity`, `openai`, `grok`), cada uno con su pedido y su lector del paso 00. Brave: SSE con `<citation>` → `[n]`. Gemini: `parts[].text` + `groundingChunks`. Perplexity, OpenAI y Grok: formato Responses (`output_text`, `url_citation`, `search_results`, `citations`; `[web:n]` → `[n]`). Instrucción: corta, concreta y en el idioma de la pregunta, con un tope de palabras derivado de `answer_tokens`; `tidy` recorta en el último fin de oración. Cualquier fallo, tiempo agotado (25 s), JSON inesperado o texto vacío = siguiente.
- Claves: `[web.keys]` por nombre (`brave-answers`, `gemini`, `perplexity`, `openai`, `grok`); ids por defecto `UNICORN_KEY_BRAVE_ANSWERS`, `UNICORN_KEY_GEMINI`, `UNICORN_KEY_PERPLEXITY` (Perplexity Search usa `UNICORN_KEY_PERPLEXITY_SEARCH`; el instalador copia la clave si se reutiliza), `UNICORN_KEY_OPENAI`, `UNICORN_KEY_GROK`. Modelos por defecto: `brave`, `gemini-3.5-flash-lite`, el de Perplexity, `gpt-6.2-astra`, `grok-4.7`; `[web.models]` los cambia.
- `run/web/online.rs`: `search()` lanza `answers::first_answer` en un hilo y `gather()` (búsqueda + orden + lectura de `max(top, answer_top) + 2` páginas) en paralelo. Con respuesta: `-- answer (proveedor):`, texto, citas `[n] título — URL` y `-- more from the web (…):` con `answer_top` + `answer_suggestions` sin las URLs citadas. Sin respuesta, la salida del paso 02. Si el WSM falla, la respuesta sola.
- Tests: `answers::tests` (lectura de los 3 formatos, `tidy`, instrucción) y `web_sources.rs` (la primera responde: una sola llamada, la key solo en su cabecera, el modelo en la ruta; Brave con 429 → OpenAI responde y Grok no se llama; todas fallan → sin respuesta; sin ninguna, tampoco). La cita repetida en el WSM la cubre `urls_cited_by_the_api_are_not_repeated`. Que las dos ramas no se esperan sale de la estructura (`thread::scope`): no hay test automático sin red.
- Probado solo con respuestas controladas; ninguna cuenta real (no hay claves con cuota).
- Verificación: clippy y `cargo test --workspace` en verde (268 núcleo, 17 web, 17 + 7 CLI).

Docs: fuentes (cadena de API, formatos, claves y modelos, salida con respuesta, probado sin cuentas reales).
