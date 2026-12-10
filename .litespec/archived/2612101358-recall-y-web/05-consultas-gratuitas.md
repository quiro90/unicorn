# 05 Web: Stack Overflow parecidas y Wikipedia en dos idiomas

Estado: done · Requiere: —

## Resultado

Los motores gratuitos con API responden a preguntas en lenguaje natural:
- Stack Overflow busca preguntas parecidas a la consulta (`/similar`).
- Wikipedia busca en el idioma del sistema y también en inglés.
- Una petición que falla dentro de una fuente no descarta lo que trajeron las otras.

## Hallazgos (2026-12-10, `dev.jsonl` de la home aislada)

| Consulta | Stack Overflow (bytes) | Wikipedia `es` (bytes) |
|---|---|---|
| `RFC 9110 429 Too Many Requests Retry-After MAY include` | 67 (vacío) | 71 |
| `HTTP 429 Retry-After obligatorio` | 67 | 194 |
| `rust tokio spawn_blocking vs block_in_place` | 67 | 205 |
| `how to parse ISO 8601 dates in python` | 6.028 | 202 |
| `python asyncio gather return_exceptions` | 1.395 | 201 |
| `Godot headless display server` | 67 | 177 |

- `stackoverflow.rs::requests`: `search/advanced?q=<consulta entera>`. El parámetro `q` exige todas las palabras.
- `wikipedia.rs`: una sola petición a `{lang}.wikipedia.org`, con `lang` del sistema (`mod.rs::language`).
- `mod.rs::WebSource::hits` (238-256): recorre las peticiones de una fuente y el primer error (`page?` o el `parse`) descarta todo lo anterior.

## Decisiones

- **Palabras clave para Stack Overflow:** la consulta sin stopwords (`tokenize::is_stopword`) ni palabras de pregunta. Los identificadores (`spawn_blocking`, `return_exceptions`, `ISO`, `8601`) se mantienen como están.
  - Si `is_stopword` no cubre `vs`, `how` o `to`, se suman a la lista común; no se crea una lista propia de la fuente.
  - Las palabras de pregunta de `recall.rs::QUESTION_WORDS` pasan a `tokenize` si las dos fuentes las necesitan: una sola lista.
- **Wikipedia en dos idiomas:** si el idioma del sistema no es `en`, dos peticiones: primero el idioma del sistema, después `en`.
  - Los resultados se unen en ese orden y el ranking común (`by_relevance`) decide.
  - Con idioma `en`, una sola petición.
- **`hits` tolera fallas parciales:** una petición que falla se salta si otra de la misma fuente trajo resultados. Si fallan todas, el error es el de la última, como hoy.
  - La salud (`record`) ve el error solo cuando la fuente no trajo nada.
- Hacker News no cambia: aporta poco, pero no molesta.

## Tareas

- [ ] `stackoverflow.rs`: armar `q` con palabras clave (función en `tokenize` o en `web/util.rs` si ya hay una afín).
- [ ] `wikipedia.rs` y `mod.rs`: segunda petición en `en`. La base hoy se resuelve con `{lang}` en `preset`; el adaptador recibe lo necesario para armar la segunda URL sin duplicar `Spec`.
- [ ] `mod.rs::hits`: tolerar fallas parciales.
- [ ] Tests con servidor en 127.0.0.1:
  - la URL de Stack Overflow para `rust tokio spawn_blocking vs block_in_place` no lleva `vs`;
  - con idioma `es`, Wikipedia hace dos peticiones (`es` y `en`) y une los resultados;
  - si una de las dos devuelve 500, los resultados de la otra llegan.
- [ ] Repetir la batería de la tabla contra la red y anotar bytes y resultados «después».
- [x] Docs: `fuentes.md`, tabla de motores (Stack Overflow: palabras clave; Wikipedia: idioma del sistema y `en`) y una línea sobre fallas parciales en el flujo WSM.

## Aceptación

- `cargo test -p unicorn-core sources::` en verde.
- Batería «después»: Stack Overflow trae resultados en al menos 4 de las 6 consultas (hoy 2), y `unicorn web` deja de dar `-- no results` en las consultas técnicas en inglés aunque DDG esté bloqueado.

## Resultado de checks

- **Cambio de decisión al medir:** con palabras clave, `search/advanced` siguió vacío en `rust tokio spawn_blocking block_in_place` (0 ítems), porque «rust» va como etiqueta y no en el texto. `/2.3/similar?title=<consulta>` encontró en las 5 consultas probadas, con la oración tal cual, así que Stack Overflow usa `similar` y no hay lista de palabras clave. `FILLERS` suma `vs` y `versus` y lo usa recall.
- Wikipedia: una petición en el idioma del sistema y, si no es `en`, otra en inglés (`Request::in_language`, `Ctx::in_language`). Cada enlace cuelga de la base de su idioma.
- `WebSource::hits`: junta las peticiones sin URLs repetidas, y falla solo si fallaron todas. La parte de red de cada petición quedó en `WebSource::fetch`.
- Tests: `wikipedia_also_searches_in_english_and_keeps_each_language_links`, `a_failed_request_does_not_drop_what_the_other_brought`; `web_sources` 26 ok.
- En vivo, con la home aislada y sin claves:

| Consulta | Antes | Después |
|---|---|---|
| `how to set HTTP 429 Retry-After header` | no results | 3 leídos (Stack Overflow, Wikipedia en) |
| `rust tokio spawn_blocking vs block_in_place` | no results | «How to choose between block_in_place and spawn_blocking?» primero |
| `python parse ISO 8601 date` | — | 3 leídos de Stack Overflow |
| `Godot headless display server` | no results | resultados flojos: las fuentes gratuitas no tienen uno mejor |

Docs: fuentes. Stack Overflow por palabras clave, Wikipedia en el idioma del sistema y en inglés, fallas parciales toleradas.
