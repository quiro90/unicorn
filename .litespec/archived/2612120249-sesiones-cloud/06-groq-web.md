# 06 · Groq en las respuestas web

**Resultado.** Groq aparece en Servicios API › Respuestas inteligentes y responde `unicorn web "pregunta"` con texto y fuentes.

**Requiere del 01:** clasificación de fallos de Groq y `api_quota_hours`.

## Contexto

Groq ofrece [`browser_search`](https://console.groq.com/docs/tool-use/built-in-tools/browser-search) con `openai/gpt-oss-20b` y `openai/gpt-oss-120b`, resuelto en su servidor. La cadena de `sources/answers.rs` acepta un proveedor nuevo como una entrada de `PROVIDERS`.

- **Precio:** la documentación remite a una página que hoy no lo muestra. Según terceros es gratis durante la beta. No se promete gratuidad en la ventana: «Incluida en el plan gratuito según el proveedor; puede cambiar».
- **Límites del plan gratis:** 8.000 tokens por minuto y 200.000 por día en cada modelo. Navegar consume tokens: algunas preguntas pueden superarlos.
- **Citas:** el texto trae marcas `【2†L6-L10】`. Dónde viene la URL de cada una no está documentado con un ejemplo completo.

## Diseño

- Entrada `groq`, clave `UNICORN_KEY_GROQ`, **propia de la web**: no se lee, copia ni ofrece la de la memoria, y al revés.
- Recomendado `openai/gpt-oss-120b`; alternativa `openai/gpt-oss-20b`. Los límites figuran por modelo y la memoria usa el 20B: con otro modelo, la web no debería gastarle el cupo aunque la persona use la misma cuenta.
- Pedido: chat completions con `tools: [{type: browser_search}]`, `tool_choice: required`, `reasoning_effort: low` y salida acotada a `answer_tokens` más un margen para el razonamiento.
- Las marcas se convierten en `[n]` con su URL. Una marca sin URL se quita. **Sin ninguna fuente, la respuesta se descarta** y sigue la cadena: Unicorn promete respuestas con fuentes.
- Posición predeterminada: última, para no cambiar el orden de nadie. Se puede reordenar.
- Usa el mismo tiempo máximo (25 s), pausas y límites que los demás.

## Tareas

- [ ] **Primero:** obtener una respuesta real y guardarla como ejemplo sin datos personales. Necesita una clave de la persona o que ella corra el pedido. Sin esa muestra, este paso queda `blocked`: el formato de las fuentes no se adivina.
- [ ] Entrada, pedido y lectura en `answers.rs`.
- [ ] Ficha en `installer/providers.go` y pruebas del catálogo que enumeran proveedores.
- [ ] Documentar en `fuentes.md`, incluida la separación de claves.

## Aceptación

- La muestra real produce texto limpio, sin `【】`, y al menos una fuente con URL.
- Una respuesta sin fuentes pasa al siguiente proveedor.
- Con solo la clave de memoria cargada, Groq no aparece como configurado en la web; con solo la de la web, no participa en la memoria.
- Un cupo agotado en la web no pausa a Groq en la memoria.
- Las instalaciones sin clave de Groq conservan el mismo orden y los mismos pedidos.

## Resultado

No se empezó: falta una respuesta real de `browser_search`. Queda como pendiente abierto.
