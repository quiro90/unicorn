# 05 · Documentación

Estado: done. Requiere: 01–04 (se actualiza en el mismo cambio que cada paso; este paso cierra lo que falte).

## Resultado

La documentación viva y los README describen `apis.toml`, los modelos por defecto y el selector del Manager, y ya no mencionan `[web.keys]` ni `[web.models]`.

## Tareas

- [x] `.litespec/docs/fuentes.md`: tabla de API con recomendado y alternativa, `apis.toml` (formato, reglas, qué se apaga, aviso en la salida), Perplexity `effort`/`model`.
- [x] `.litespec/docs/instalador.md`: selector, Personalizado, Restablecer, escritura validada de `apis.toml`.
- [x] `.litespec/docs/estado.md`: `apis.toml` (quién lo escribe y quién lo lee).
- [x] `.litespec/docs/cli.md`: sacar `[web.keys]`/`[web.models]` de `unicorn.toml`; `unicorn apis` oculto.
- [x] `README.md` y `README.ES.md`: cadena de API con los modelos nuevos y cómo cambiarlos.
- [x] `skills/unicorn/SKILL.md`: sin cambios (el agente no elige modelos); confirmar.

## Aceptación

Una búsqueda de `web.keys`, `web.models` y `gpt-6.2-astra` en docs y README no devuelve nada.
