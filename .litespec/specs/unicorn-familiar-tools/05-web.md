# 05 web

**Estado:** pending.

**Resultado:** la web cuesta como WebFetch o menos. La IA recibe la información ya masticada (los párrafos que responden), sin LLM, y en una sola llamada.

## Contrato

| Forma | Qué hace |
|---|---|
| `unicorn web "consulta"` | Busca con la fuente que elige Unicorn. El nivel 1 trae los extractos de las mejores páginas (1 o 2) respondiendo la consulta; el nivel 2, los demás resultados (título, URL, una línea) |
| `unicorn web FUENTE "consulta"` | Lo mismo, en esa fuente: `github`, `stackoverflow`, `wikipedia`, `crates`, `npm`, `pypi`, `arxiv`, `hackernews`, `ddg` |
| `unicorn web URL ["pregunta"]` | Lee la página. Con pregunta (o `--words`), el nivel 1 trae los párrafos que responden y el nivel 2 los títulos de las otras secciones. Sin pregunta, el principio de la página dentro del tope |

- **El primer argumento decide:** si es una URL, se lee; si es el nombre de una fuente, se busca en ella; si no, es la consulta.
- **Fuente automática:** reglas simples. Un mensaje de error va a `stackoverflow`; un nombre de paquete a `crates`, `npm` o `pypi` según el formato; una URL de repo o "release/issue" a `github`; lo demás a `ddg` + `github`. La IA no necesita llamar a nada antes.
- **Extracción sin LLM:**
  - la página se corta en párrafos o bloques (no en secciones enteras);
  - cada bloque se puntúa contra la pregunta con BM25, proximidad de los términos y, si está, potion;
  - MMR evita bloques repetidos;
  - las tablas, listas y bloques de código se devuelven enteros;
  - los bloques elegidos van en su orden original, hasta el tope del nivel 1.
- **JSON** (por ejemplo `api.github.com`): si la pregunta o `--words` nombran claves (`tag_name`, `published_at`), se devuelven solo esas, por elemento.
- **Tope:** el de `unicorn.toml` (~800 tokens en el nivel 1), no los 6.000 caracteres de hoy.
- La caché, `robots.txt`, los límites por sitio y las claves de API siguen como hoy.

## Tareas

- [ ] Frente `web` con la detección por primer argumento.
- [ ] Reglas de fuente automática.
- [ ] Extracción por párrafo (BM25 + proximidad + MMR, potion opcional) y campos de JSON.
- [ ] Búsqueda que baja y extrae las mejores páginas (con plazo; si no llega, solo la lista).
- [ ] Tests con páginas guardadas (sin red).

## Aceptación

- w01: la línea de la respuesta ("split DFlash speculative decoding into…") está en el nivel 1, con menos de 1.500 caracteres en total.
- w02/w03 por API: solo los campos pedidos.
- En una corrida con Sonnet (paso 08), web no más cara que native, con el mismo acierto.
