# Avanzado más claro · Pestaña Memoria y límite de líneas medido

Estado del cambio: **done** (2026-12-07, archivado). Explore en la charla del 2026-12-07.

## Objetivo

Que las opciones avanzadas del Manager se entiendan sin conocer el código, sin sacar ninguna:

- Textos que expliquen qué hace cada opción con palabras simples (cortos), sobre todo en «Ruido y relevancia» y «Ejecución».
- Grupos ordenados: cada opción en el grupo que le corresponde y ningún grupo repetido.
- Una pestaña **Memoria** en Avanzado que junte los ajustes de las dos memorias y los de llama-server, bien separados.
- Las vistas de Memorias quedan para ver y actuar (métricas, procesar, vaciar, proyectos y temas); sus selectores pasan a Avanzado.
- Medir el límite de líneas (`run.max_lines`, hoy 5000) con 10.000 y 20.000, y subir el valor por defecto si el costo es chico.

Fuera de alcance: sacar opciones, cambiar rangos (salvo lo que decida la medición), el asistente de activación de la memoria de sesiones (su paso «Frecuencia» queda igual).

## Acuerdo (Explore)

- «Ruido y relevancia»: «no cambiar todos los textos… pero mejorar un poco las explicaciones, que no parezca que es algo de test o cosas de unicorn… sin ser textos larguísimos».
- «NO quiero sacar nada, solo reacomodar y ajustar textos para que sean entendibles… y evaluar la nueva pestaña memoria en avanzado.»
- Pestaña Memoria: «tiempo de procesar, tope de memoria de sesiones, tope de relación de archivos, todo ahí… reducir el ruido visual en memorias». «Ojo que en memoria recordar separar bien.»
- Memorias: «dejaría fácil de ver las memorias, esos historiales que muestra y arma».
- Límite de líneas: «midamos y veamos si podemos 10000 o 20000… es importante aclararlo» (que la descripción diga que es lo que se analiza, no lo que recibe el agente).
- Se aprobó la propuesta: grupo «Prioridad por tipo de archivo», «Archivos que se ordenan» a Ejecución, «Salida» en un solo bloque, pestaña Memoria con tres secciones, enlace «Ajustar en Avanzado» en Memorias.
- Implementación: autorizada el 2026-12-07 («Sí, aplicá»), los cuatro pasos. Medición: el usuario eligió la versión corta.

## Decisiones compartidas

- **Rust define tabs, grupos y orden** (`config::BOUNDS`, `config::catalog`); el Manager solo pone los textos y agrupa las opciones seguidas (`grouped` en `Advanced.svelte`). Por eso el orden de `BOUNDS` es el orden en pantalla.
- **Hallazgo:** `output.massive_trigger` y `output.massive_factor` (grupo `output`) están después de los anexos en `BOUNDS`, así que «Salida» aparece dos veces.
- **`run.max_lines` no toca las salidas masivas:** solo corta lo que Unicorn lee de la herramienta que ejecuta (`run/exec.rs` `run`, usado por `rg`/`find`/`ls` y los envíos directos de `run/web/online.rs`). El `post-tool` lee la salida guardada con su propio tope (`hook.rs` `FULL_MAX_BYTES`, 32 MB) y las páginas usan `web.page_bytes`.
- **Tres formas de guardar en la pestaña Memoria**, todas detrás del mismo «Guardar»:
  - `unicorn.toml` validado por Rust (`SetAdvanced`): `recall.*`, `output.often_used_max` y el tope de la memoria de archivos (`[memory] relations_mb`).
  - Memoria de sesiones desde Go: intervalo (`SessionsSetInterval`, reprograma la tarea) y tope (`SessionsSetBudget`).
  - llama-server: como hoy (`LlamaArgs.svelte`).
- Textos en español e inglés, como el resto del Manager.

## Continuidad

- `extend` `config.rs` (`BOUNDS`: orden, tabs y una opción nueva en el catálogo), `Advanced.svelte` (textos, pestaña Memoria), `Memory.svelte` y `Sessions.svelte` (enlace a Avanzado).
- `replace` la pestaña «llama-server» de Avanzado por una sección dentro de «Memoria»; los selectores de intervalo y tope de las vistas de Memorias pasan a Avanzado.
- `preserve` todas las opciones y sus valores, los rangos (salvo `run.max_lines` si la medición lo decide), el asistente de activación, las acciones de Memorias (procesar, explorar, vaciar, excluir, borrar) y la lista de proyectos y temas.
- Compatibilidad: `not-applicable` (las claves de `unicorn.toml` no cambian de nombre; solo cambia dónde se muestran).

## Aceptación general

- En Búsqueda y lectura: Salida (un solo bloque) → Anexos → Prioridad por tipo de archivo → Exclusiones → Búsquedas sin resultado → Motor semántico → Ejecución; ningún grupo repetido (test en Rust).
- Las descripciones de los pesos hablan de «archivos de tests de tu proyecto», «archivos generados o de terceros» y «documentación», sin términos internos.
- La pestaña Memoria muestra tres secciones separadas: Memoria de archivos, Memoria de sesiones y llama-server; las de sesiones se ven, pero no se editan con la memoria de sesiones apagada.
- Memorias ya no tiene selectores de intervalo ni de tope; tiene «Ajustar en Avanzado», que abre la pestaña Memoria. Proyectos y temas siguen a la vista.
- `run.max_lines` tiene el valor por defecto que decidió la medición, con su tabla en el paso 00.
- Verificación global de `AGENTS.md` (Rust, frontend y Go).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [00](00-medir-lineas.md) | Medición de `run.max_lines` (5000, 10.000, 20.000) y valor por defecto decidido | — | done |
| [01](01-busqueda-lectura.md) | Búsqueda y lectura ordenada y con textos claros | 00 | done |
| [02](02-pestana-memoria.md) | Pestaña Memoria en Avanzado con tres secciones | 01 | done |
| [03](03-vistas-memorias.md) | Memorias sin selectores, con enlace a Avanzado; docs al día | 02 | done |

01 dependía de 00 solo por el texto de `run.max_lines`, que al final no menciona el número.

## Verificación global (2026-12-07)

- `cargo fmt --all --check` (ok después de `cargo fmt`), `cargo clippy --workspace --all-targets -- -D warnings` (sin avisos), `cargo test --workspace` (559 pasan).
- `npm run check` (0 errores), `npm run build` (ok); `gofmt -l .` (vacío), `go vet ./...`, `go test ./...` (ok).
- `run.max_lines` pasó a 15.000 (paso 00); después de eso, `cargo test -p unicorn-core config` y `cargo fmt --all --check`.
- Sin verificar en la ventana real (el usuario archivó sin correrla; queda anotado en `instalador.md` › Sin verificar): Búsqueda y lectura sin grupos repetidos; Avanzado › Memoria con sesiones activa y apagada; Guardar cambia el intervalo (se ve en Memorias › Sesiones); «Ajustar en Avanzado» abre la pestaña Memoria.

## Cierre (2026-12-07)

- Archivo autorizado por el usuario («archivemos»).
- Docs vivas: `.litespec/docs/instalador.md` (pestañas de Avanzado y su orden, pestaña Memoria, Memorias sin selectores, quién guarda cada valor) y `.litespec/docs/cli.md` (`[run] max_lines` 15.000: lo que se analiza antes de ordenar). `memoria.md` e `index.md` no cambian: no dicen dónde se ajustan los topes y la nota del instalador ya cubre las opciones avanzadas.
- También: `README.md` y `README.ES.md` (ejemplo de `[run]`).
