# Propuestas de mejora para Unicorn (Claude Sonnet 5.5)

Origen: corrida del benchmark con Claude Code 2.1.332 + `claude-sonnet-5-5`, unicorn 0.1.2, 2026-11-30, Windows. Datos en `2026-11-30-claude-claude-sonnet-5-5-windows-3fa767.csv`; resumen en `notas-claude-sonnet-5-5.md`; transcripts en `bench/work/<id>/output.raw`.

Para quien analice esto (modelo más potente): cada propuesta separa **evidencia** (lo que se vio en las respuestas o en las medianas) de **hipótesis** (lo que NO verifiqué). No leí los transcripts completos de las 153 corridas. Conviene confirmar en `output.raw` y en `unicorn.log` de cada corrida antes de tocar código.

## Contexto de los números
- Código (14 preguntas, 43 filas por variante): 43/43 correctas en las tres variantes. Unicorn no cambia la corrección, solo el costo y el tiempo.
- `mixed` frente a `native`: -27 % tokens de salida, -9 % costo, -4 % tiempo, 1 llamada menos. Mejora modesta.
- `unicorn` (solo Unicorn): +9 % costo, +23 % tiempo frente a `native`.
- Web: `unicorn` 2/9, `native` y `mixed` 8/9.

## P1. Fuente web: páginas de GitHub vuelven vacías (prioridad alta)
- **Evidencia:** en `unicorn` w01/w02/w03 la lectura de `github.com/ggml-org/llama.cpp/releases/tag/v1.1.0` devolvió solo el título; `read --query` y `--max-chars 8000` salieron vacíos; `commits/master` apareció bloqueada por robots.txt; la API (`api.github.com/.../commits/master`) devolvió contenido vacío en `unicorn` r1 de w03 pero sí funcionó con WebFetch en `native`/`mixed`.
- **Hipótesis:** el cuerpo de la página se renderiza con JS o se recorta en la extracción; el user-agent o el robots.txt bloquean; el JSON de la API no se interpreta como contenido.
- **Propuesta:** (a) extraer el cuerpo de las páginas de release de GitHub (o usar el `.atom`/API JSON); (b) devolver un error explícito ("bloqueado por robots.txt", "cuerpo vacío") en lugar de una salida vacía; (c) decidir si respetar robots.txt para una acción pedida por el usuario; (d) aceptar JSON de APIs públicas.
- **Cómo medir:** repetir w01-w03 solo con `unicorn`; objetivo, igualar 8/9.

## P2. `mixed` casi no usa Unicorn (prioridad media)
- **Evidencia:** mediana de 1 llamada a Unicorn en `mixed`. En q03 (prueba) `mixed` respondió con 1 herramienta nativa y 0 llamadas a Unicorn.
- **Hipótesis:** en un repo ya indexado y con preguntas de una sola búsqueda, Grep/Read nativos le parecen suficientes al modelo; la guía `skills/unicorn/SKILL.md` no marca cuándo Unicorn gana.
- **Propuesta:** revisar `SKILL.md`: criterios concretos ("preguntas por concepto, no por nombre exacto; más de 2 archivos candidatos") y un ejemplo corto. Comprobar con `unicorn.log` en qué preguntas `mixed` sí llama y en cuáles no.
- **Cómo medir:** porcentaje de corridas `mixed` con al menos una llamada a Unicorn; comparar costo y tiempo por pregunta.

## P3. Variante solo-Unicorn: más turnos y más tiempo (prioridad media)
- **Evidencia:** 16,4 s contra 13,3 s de mediana; q03 (prueba) 22,7 s y 4 llamadas contra 10,4 s y 1 de `native`; en q03, q07, q10 y q13 `unicorn` es la más lenta. Costo mediano 0,0291 USD contra 0,0267 USD.
- **Hipótesis:** hacen falta varias llamadas (`search` y luego `read`) para confirmar `archivo:línea`; las respuestas de `search` no traen suficiente contexto para citar directo.
- **Propuesta:** que `search` devuelva el rango de líneas exacto y un fragmento suficiente para citar sin un `read` posterior; opción para pedir "respuesta con cita" en una sola llamada.
- **Cómo medir:** llamadas a Unicorn por corrida en `unicorn` (columna `unicorn_calls`) y turnos.

## P4. Regex: falsos positivos dentro de identificadores (prioridad baja)
- **Evidencia:** en q11 la búsqueda regex de `xla` devolvió `coopMatLoad` (shaders de Vulkan) y `cublasLtMatrixLayoutDestroy` (CUDA), que contienen "xLa" dentro de otras palabras. El modelo lo detectó y lo descartó.
- **Hipótesis:** el regex no es sensible a límites de palabra por defecto, o el ranking no penaliza coincidencias dentro de identificadores.
- **Propuesta:** sugerir `\b` en la guía o una opción de palabra completa; bajar el ranking de coincidencias en medio de un identificador.

## P5. Sin umbral de relevancia en "no hay evidencia" (prioridad baja)
- **Evidencia:** para "TPU" el único resultado fue `.devops/nix/package.nix:147-192`, sin relación. El modelo respondió bien, pero el resultado se presentó como un hallazgo.
- **Hipótesis:** se devuelve el mejor fragmento aunque su puntuación sea baja.
- **Propuesta:** umbral de puntuación mínima y un mensaje explícito de "sin coincidencias relevantes", para que el agente concluya antes y gaste menos turnos.
- **Cómo medir:** q11, comparar turnos y tiempo; las 9 corridas hoy dan "no hay evidencia" (correcto).

## P6. Poca cobertura del benchmark (para quien analice)
- Un solo modelo, una máquina, una fecha. Con 14 preguntas de código y 100 % de aciertos en las tres variantes no hay señal de corrección; solo de costo y tiempo. Conviene sumar preguntas más difíciles (varias fuentes, repos grandes) donde `native` falle.
- Las preguntas web no son reproducibles; sirven para detectar fallas de herramienta, no para comparar calidad.
- Las filas de prueba de q03 quedaron en el mismo CSV (q03 tiene 4 corridas por variante).

## Orden sugerido
P1 (arregla una falla clara), luego P2 y P3 (afectan el costo y el uso real), P4 y P5 después.
