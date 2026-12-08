# 06 · Pruebas cortas (10–15 min) y extrapolación

## Resultado

Con tres pruebas de 10–15 min en la PC del usuario (Windows, GPU integrada) se sabe:

- cuánto tarda cargar el modelo y cuánto cada bloque;
- si las tandas extra encadenan sin recargar el modelo;
- cuánto tarda en liberar la PC al volver.

Con eso se **calcula** la ganancia en una hora (o en la primera carga entera) sin correrla.

## Preparación (la hace el agente; la corrida y el mouse, el usuario)

- Compilar `unicorn` con `dev-pace` (paso 05) y usarlo directamente (`target/release/unicorn memory sessions`), sin reinstalar el Manager.
- Pausar la tarea programada durante las pruebas (Manager › Memorias › Sesiones, o `schtasks /Change /TN "Unicorn session memory" /DISABLE`), para que no se cruce.
- Necesita bloques pendientes. Si no hay suficientes: «Olvidar todo» en una copia de `~/.unicorn/memory` (con `UNICORN_HOME` apuntando a una carpeta de prueba con `unicorn.toml` copiado), nunca sobre la base real.
- En el `unicorn.toml` de prueba: `max_minutes = 5`, para que la tanda base termine dentro de la prueba.

## Pruebas

| # | Config | Qué hace el usuario | Duración | Se espera en `sessions-pace.jsonl` |
|---|---|---|---|---|
| P1 | `while_away = false` | Lanza la corrida y no toca la PC | ~8 min (termina sola) | `loaded` una vez, bloques hasta ~5 min, `stop` por límite. Da **carga** y **s/bloque** |
| P2 | `while_away = true` | Lanza y no toca la PC | 12–15 min (corta el usuario con Ctrl+C o Cancelar) | Un solo `loaded`; tras la tanda base, `check` ausente y `round` extra; los bloques siguen sin hueco |
| P3 | `while_away = true` | Lanza, no toca nada ~8 min y después **mueve el mouse y anota la hora** | ~12 min | El bloque en curso termina; `check` presente; `stop` `returned`; `llama-server` desaparece del Administrador de tareas |

## Qué se mide y cómo se usa

- **De P1:** `load_ms`, ms por bloque (mediana) y hueco entre bloques (debería ser ~0).
- **De P2:** que no haya un segundo `loaded` y que el hueco entre la tanda base y la extra sea < 5 s.
- **De P3:**
  - *detección*: hora del `check` presente − hora anotada; es el tiempo restante del bloque;
  - *liberación*: `stop` − `check`; debería ser < 2 s.
- **Extrapolación a una hora con la persona ausente:**
  - hoy: `bloques/h = 60 / (intervalo efectivo)`, con el calendario real de la tarea (15 min de intervalo, `IgnoreNew`, base de 30 min);
  - con el cambio: `bloques/h ≈ 3600 / s_por_bloque`.

  La razón entre las dos es la ganancia esperada. Se anota también en cuántas horas terminaría la primera carga actual: bloques pendientes de `sessions-status`.

## Criterio para abrir otro spec (prioridad, hilos o cortar en caliente)

- Si en P3 el bloque en curso **se nota** al volver (tirones o lentitud que el usuario percibe), evaluar cortar el bloque en curso, con cuidado de no llamar a `step_down`.
- Si en P2 el Administrador de tareas muestra la CPU lejos del 100 % de los hilos asignados con la PC ociosa, evaluar más hilos (exige relanzar el servidor).

## Tareas

- [ ] Preparar la build y la carpeta de prueba; pasar al usuario los comandos exactos.
- [ ] El usuario corre P1, P2 y P3.
- [ ] Anotar resultados y extrapolación en `bench/dev/sesiones.md` (sección «Ritmo y ausencia»), con fecha, equipo y args de calibración.
