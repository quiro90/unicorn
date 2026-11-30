# 05 Preferir una ruta (`--prefer`)

**Resultado:** cuando la IA sospecha dónde está algo, lo sube en el orden sin tirar lo demás (a diferencia de `--path`/`--include`, que restringen).

- `--prefer GLOB` (repetible o con coma, mismas formas de ruta que el paso 01): multiplica el score de los candidatos que coinciden por un factor fijo (nuevo, constante `PREFER_BOOST`; empezar en 1.5 y fijarlo midiendo) antes de MMR (`context.rs`) y de las semillas del grafo (`related.rs`).
- Nunca quita candidatos ni cambia `min_score` de los demás. `FILTER: prefer src/state/`.
- Interfaz que usa el paso 06: una función que recibe los candidatos rankeados y un conjunto de rutas preferidas y devuelve el orden ajustado (nuevo).

## Tareas

- [ ] Boost por glob, con la normalización de rutas del paso 01.
- [ ] CLI y MCP.
- [ ] Tests: un candidato de la ruta preferida con score algo menor pasa adelante; los demás siguen apareciendo.
- [ ] Medir en A: preguntas donde la primera búsqueda ya mostró el directorio correcto como ref; fijar `PREFER_BOOST`.
- [ ] README EN/ES y `cli.md`.

## Aceptación

- Se conserva si en A sube decisivas de ref a visible sin perder otras; si un factor no alcanza sin desordenar, se descarta.
