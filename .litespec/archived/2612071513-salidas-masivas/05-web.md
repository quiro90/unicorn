# 05 · Techo masivo en el contenido web

Requiere: 02

## Resultado

El extracto de una página enorme y la respuesta larga de una API inteligente usan `massive_budget` sobre su propia base, en vez de cortarse en el tope normal. La cantidad de resultados no cambia.

| Contenido | Base | Techo por defecto |
|---|---|---|
| Extracto de página | `web.content_tokens` 700 | 1750 |
| Respuesta de API | `web.answer_tokens` 900 | 2250 |
| Extracto con API | `web.answer_content_tokens` 300 | 750 |

## Decisiones locales

- El tamaño crudo es el texto extraído de la página (no el HTML), o el largo de la respuesta de la API.
- Página: el espacio extra va a más pasajes que responden, en el orden del lector. Si pocos pasajes responden, se entrega lo que responde (techo, no meta).
- Respuesta de API: ya es un resumen, así que se corta por párrafos o secciones completas, nunca a mitad de una.
- Revisar si hoy se le pide un largo máximo a la API; si se pide, el techo masivo nunca se alcanza y este caso no aplica.

## Tareas

- [ ] Usar `massive_budget` en `run/web/online.rs` y `retrieve.rs`, donde hoy se aplica `content_tokens` y `answer_tokens`.
- [ ] Tests (servidor en 127.0.0.1): página enorme con muchos pasajes que responden (más de 700, como mucho 1750); página enorme con un solo pasaje (como hoy); página chica (igual que hoy); respuesta de API larga (corta en un párrafo completo, como mucho el techo); siguen siendo 3 + 5 resultados.

## Aceptación

- `cargo test -p unicorn-core web` pasa.

Docs: pendiente (paso 06).
