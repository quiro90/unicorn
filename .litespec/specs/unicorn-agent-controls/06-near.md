# 06 Contexto desde un archivo (`--near`)

**Resultado:** la IA le dice a Unicorn "estoy mirando este archivo (y esta línea)" y la búsqueda prioriza lo conectado a él: lo que ese código llama, define o referencia. Es la forma de darle contexto sin LLM.

- `--near PATH[:LINE]` (una vez). Prerrequisito: el boost y la normalización de rutas del paso 05.
- Cómo (nuevo, `related.rs`):
  - el fragmento de PATH que contiene LINE (o los de PATH si no hay línea) entra como candidato aunque no coincida con la consulta, y siembra el PageRank personalizado (`personalized_pagerank`, hoy sembrado solo con los 10 primeros léxicos, `SEED_COUNT`);
  - los identificadores de ese fragmento se suman como términos de expansión de bajo peso (como `EXPANDED`), para que entren candidatos que lo referencian aunque la consulta no los nombre;
  - el propio fragmento de `--near` no se entrega como resultado (la IA ya lo tiene), salvo que coincida con la consulta.
- Asunción a verificar midiendo: el grafo actual une candidatos por identificadores compartidos; sembrarlo desde afuera mejora el orden. Si no mejora, el paso se descarta y se registra.
- `FILTER: near src/state/save.dart:88` y `EXPANDED` muestra los términos agregados.

## Tareas

- [ ] Candidato y semilla desde PATH[:LINE]; expansión con sus identificadores; no repetir el fragmento propio.
- [ ] CLI y MCP.
- [ ] Tests (`related.rs`): con `--near` en un fixture, un candidato que referencia un símbolo del archivo sube; sin `--near` el orden no cambia.
- [ ] Medir en A: preguntas de flujo (q02 `isBusy`, q04 Dart → Rust) con `--near` en el archivo de la primera respuesta, contra la misma consulta sin él.
- [ ] README EN/ES, `cli.md` y `busqueda.md` (semillas del grafo).

## Aceptación

- Se conserva si en A, en q02 y q04, la segunda búsqueda con `--near` trae la decisiva siguiente (p. ej. el destino del FFI) visible o con menos tokens que sin él.
