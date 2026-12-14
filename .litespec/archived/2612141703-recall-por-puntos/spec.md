# Recall por puntos y notas sin recorte

Estado `done` · Archivada el 14 de diciembre de 2026 a pedido de la persona («perfecto, archiva los spec entonces»). Pendientes: `check_recall.py` ([index.md](../../docs/index.md#pendientes-abiertos)), medir `OTHER_PROJECTS` y abrir la ventana del Manager ([memoria.md](../../docs/memoria.md#sin-verificar)).

## Objetivo

1. **Guardar lo que escribe el modelo, completo.** La brevedad se pide en el prompt, no se impone cortando.
2. **Que `unicorn recall` traiga los puntos que responden, sin importar de qué tema son**, más una pista breve de lo que queda afuera.

Un **punto** es una fila de `lines`: una idea completa escrita por el modelo. Puede ocupar varios renglones.

Fuera de alcance:
- El prompt de extracción (`extract::PROMPT`): queda como está.
- Los mínimos de `relevance.rs` (0,39 con Blink, 0,5 sin Blink) y cómo se decide si un punto responde. Solo cambia el orden: el bono de título deja de contar ahí (paso 02).
- Flags nuevos en `recall`.
- `pipeline::MAX_TOKENS` (1536): frena a un modelo que se desboca. Si una respuesta llega a ese tope, su última línea puede quedar incompleta; no se trata acá.
- Recuperar puntos ya guardados con recorte.

## Diagnóstico

| Dónde | Hoy | Problema |
|---|---|---|
| `topics::clamp` | Corta cada línea a 400 caracteres y cada nota a 30 líneas | Pierde contenido sin aviso. En la memoria real hay un punto que termina a mitad de frase alrededor de ese largo |
| `edit::clean` | Aplica el mismo corte a las correcciones del Manager | Ídem |
| `extract::parse` | Quita `-`, `*`, `>`, `#` y espacios del comienzo, todos juntos | Un punto que empieza en negrita pierde los `**` de apertura y conserva los de cierre |
| `recall` | 3 temas, 5 líneas por tema, techo de 1500 tokens | `recall "instalador"` mostró 6 puntos y 35 títulos de «81 more topics» |
| `recall::index` | Título, fecha y cantidad de notas | No dice por qué coincide el tema |
| `recall` por título | `is_the_title` vale si el título contiene todas las palabras de la consulta, y no da prioridad | Los temas llamados `instalador` quedaron en el índice, sin mostrarse |
| Memoria corta (`memory/recent.rs`) | `recall` no la usa | Repetir una consulta devuelve lo mismo |

## Decisiones

| Tema | Decisión |
|---|---|
| Guardado | Sin tope de largo por línea ni de líneas por nota. Siguen los topes de título (200) y tags (12): son etiquetas |
| Puntos principales | Hasta `recall.points` (16) entre todos los temas, del más al menos relevante, completos. Es un máximo: si responden 4, salen 4 |
| Agrupado | Por tema. Los temas van por su mejor punto; dentro de cada uno, de lo más nuevo a lo más viejo, para leer la evolución |
| Proyecto | El actual sigue primero en los puntos. En los temas secundarios, hasta 3 de otros proyectos van primero (ver Ajustes) |
| Techo de tokens | Se elimina. La cantidad de puntos es el límite |
| Temas secundarios | Hasta `recall.extracts` (8) temas que coinciden y no tienen puntos a la vista, con un extracto breve de su mejor punto |
| Tags | Una sola línea para toda la respuesta, sin repetidos, hasta 5. Es una pista para buscar con otras palabras |
| Título exacto | El tema va primero, con sus 25 puntos más nuevos. Los demás temas que coinciden van como secundarios |
| Solo por fecha | Los `recall.points` puntos más nuevos del período, con la misma lista secundaria |
| Memoria corta | Un punto ya mostrado completo a ese agente dentro de `memory.recent_secs` no se repite: entra el siguiente que responde. Un extracto no cuenta como visto |
| Configuración | `recall.topics` y `recall.tokens` se eliminan. Entran `recall.points` y `recall.extracts`, también en el Manager |

## Salida

Ejemplo inventado:

```
topic: Propuesta LLM Cloud · 27 points · 2026-12-10..2026-12-12
  hint (2026-12-12 05:28): El modelo local es siempre la última opción.
  hint (2026-12-12 00:53): Decidido: orden de prueba Cloud → Local.
  … 25 more
topic: descarga de modelos · 21 points · 2026-12-02..2026-12-04
  hint (2026-12-04 20:09): Manager busca `llama-server` instalado o propone build según hardware
  … 20 more
-- more matches (unicorn recall "<title>" for one):
  Cambios de motor · 3 points · 2026-12-08..2026-12-11 · "se reemplazó el motor por…"
  google-api · 9 points · 2026-12-05..2026-12-06 · "la cuota gratuita alcanza para…"
  … 5 more topics
-- related tags: groq, cuota gratuita, llama-server
```

Si se repite la consulta dentro de la ventana, empieza con `-- 16 points already shown 40 s ago, omitted`. Si no queda ninguno nuevo: `-- no other points than those shown 40 s ago; change the words or the period`.

## Continuidad

- `preserve` · `required`: `--since`, `--until`, `--project`, `(unverified)`, fechas de líneas combinadas, `· project: RAÍZ`, `no session memory for this` con `-- topics here:`, línea de inicio del hook, registro de temas mostrados (interés), memoria corta de las búsquedas.
- `replace` · `breaking-approved`: formato de la respuesta de `recall`, y `recall.topics` y `recall.tokens` en `unicorn.toml`.
- Reemplaza el paso 04 de [salida-adaptativa](../2612141703-salida-adaptativa/04-memoria-sesiones.md) y lo que su acuerdo dice de `recall` (techo de 1500 tokens y `[recall] topics`). El resto de ese spec sigue igual.
- Sin migración. Un `unicorn.toml` con las claves viejas es incompatible y **se pisa entero con los valores por defecto**, como en cambios anteriores: se pierden también los demás ajustes personalizados.

## Pasos

| Paso | Qué | Estado |
|---|---|---|
| [01](01-guardar-completo.md) | Guardar sin recorte y limpieza del texto | done |
| [02](02-seleccion-por-puntos.md) | Configuración y selección por puntos, temas secundarios y tags | done |
| [03](03-memoria-corta.md) | Memoria corta en `recall` | done |
| [04](04-manager-docs-medicion.md) | Opciones avanzadas del Manager, documentación y medición | done |

## Riesgos

- **Más tokens con puntos largos:** se estiman de 600 a 1600 por los 16 puntos, más unos 400 de pistas. Falta medirlo (paso 04).
- **Menos contexto en temas chicos:** hoy un tema de hasta 5 líneas sale entero aunque algunas no respondan; ahora salen solo las que responden, y `… N more` avisa del resto.
- **Un proyecto con muchas coincidencias flojas** puede ocupar los 16 puntos y dejar lo de otro proyecto en la lista secundaria o afuera. Es la prioridad que ya existe; se mira en la medición.

## Ajustes al implementar

Donde esta tabla y los pasos difieren, vale la tabla.

| Tema | Quedó | Motivo |
|---|---|---|
| Título exacto con pocos puntos | Si tiene menos de `points`, se completa con los demás que responden | Un tema «memoria» de 2 puntos dejaba todo lo demás en extractos |
| Qué es un título exacto | Las mismas palabras (o su plural) y los mismos números | «instalación» pasaba por «instalador», y «versión 0.5.9» por «Versión» |
| Título que contiene la consulta | Sus puntos tienen que llegar al mínimo | Antes entraba el tema entero |
| Palabra solo en el título o los tags, al ordenar | Vale un cuarto, no la mitad | Dos así empataban con una dicha en el punto |
| Tags | Primero los compartidos por los temas mostrados y raros en el resto de la memoria; solo del proyecto actual si hay alguno | Por cantidad sola salían «git» y «unicorn» |
| Otros proyectos en la lista secundaria | Hasta 3 temas (`OTHER_PROJECTS`) ocupan los primeros lugares, dentro de `extracts` | El riesgo «muchas coincidencias flojas»: los del actual ya tienen los 16 puntos |
| Puntaje | `Scorer::evaluate` decide si responde y su lugar en una pasada; un título exacto no se puntúa y una consulta por fecha no carga vectores | Se separaban las palabras de cada punto dos veces |

## Medición

Números en [memoria.md](../../docs/memoria.md#en-caliente). Ninguna consulta dejó de encontrar su punto.

- El fixture usa las notas Faro y Delta del bench, con vectores. `export DOCX PDF` falla antes y después.
- La copia real: 60 puntos elegidos al azar (semilla fija), buscados por tres de sus palabras. Mide si se los encuentra por palabras, no con preguntas naturales.
- `bench/general/check_recall.py` no sirve hoy: `seed_memory` crea la base con `user_version=1` y el binario espera 3, así que M1 y M2 fallan también sin este cambio. Queda pendiente arreglarlo.
- Sin medir: el lugar de otros proyectos en la lista secundaria (`OTHER_PROJECTS`), solo con tests.
- Sin verificar: la ventana del Manager con las opciones nuevas (solo compilación y chequeo de tipos).

## Cierre

- **Verificado:** `cargo fmt`, `clippy` y 816 tests; `npm run check` y `build`; `gofmt`, `go vet` y `go test`. Solo en Windows.
- **Docs:** memoria.md, cli.md, instalador.md.
