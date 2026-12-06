# 02 · Base `sessions.db` y temas con Blink

**Recorrido actual.** `memory/store.rs` es el modelo a seguir para `relations.db`: WAL, `auto_vacuum = INCREMENTAL`, esquema descartado si cambia la versión, ruta inyectada. El prototipo agrupa notas en memoria (`notes.rs`): 70 % Blink contra el promedio del tema y 30 % tags en común.

## Base (`memory/sessions/store.rs`)

- [x] Abre `~/.unicorn/memory/sessions.db` y crea el esquema; si la versión no coincide, la descarta.

  | Tabla | Qué guarda |
  |---|---|
  | `projects` | raíz, excluido, bloques procesados (el reloj del interés) |
  | `sources` | historial: ruta, agente, sesión, proyecto, `head_hash`, `offset`, tamaño, fecha |
  | `seen` | hash de cada mensaje ya procesado de un historial (para relecturas desde 0) |
  | `topics` | proyecto, título, tags, vector promedio, fechas |
  | `notes` | tema, título, tags, agente, sesión, fecha y hora, offset, vector |
  | `lines` | nota, tema, texto, vector, reemplazada por (otra línea) |
  | `events` | tema, tipo, sesión, bloque del proyecto (único por tema, tipo y sesión) |
  | `state` | clave y valor: estado de la última corrida y motivo de desactivación |

- [x] **Un solo escritor:** la corrida (`sessions.lock` con el PID). La lectura en caliente es de solo lectura, con espera de 20 ms; si falla, no hay salida de memoria.
- [x] **Operaciones:** guardar una nota en un tema (nuevo o existente), marcar líneas reemplazadas, registrar eventos, leer el estado vigente de un tema, buscar temas, listar, borrar (nota, tema, proyecto, todo), excluir proyecto y tamaño real.
- [x] `[sessions] budget_mb` en `config.rs`: entre 300 y 3072, 500 por defecto; fuera de rango es error.

## Temas

- [x] Cada nota se suma al tema del proyecto con mejor puntaje, si pasa el **umbral de unión** (0,5, calibrado en el 00). Si ninguno lo pasa, abre un tema nuevo.
  - **Puntaje:** 0,7 × similitud Blink de la nota con el promedio del tema + 0,3 × tags en común.
  - Es una pasada lineal sobre los temas del proyecto.
- [x] Al guardar, se recalculan el vector promedio y los tags del tema.
- [x] **Lo nuevo reemplaza a lo viejo:** dentro del tema, una línea anterior muy parecida a una línea nueva (similitud Blink ≥ 0,85) queda marcada como reemplazada por la nueva. Así, «se propuso X» de un bloque viejo cede ante «se eligió X» de uno nuevo, y `recall` muestra lo vigente.

## Pruebas

- Esquema nuevo, y uno viejo que se descarta.
- Tope fuera de rango.
- Una nota parecida se une al tema y una distinta abre otro.
- Una línea nueva reemplaza a la vieja parecida y no a una distinta.
- La lectura en caliente no espera a quien escribe.

**Aceptación.** Con 5.000 temas sintéticos, elegir el tema de una nota tarda menos de 50 ms. Sin base, ninguna salida cambia.
