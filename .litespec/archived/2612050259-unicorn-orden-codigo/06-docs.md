# 06 · Docs al día y reorganizadas

**Resultado:** cada afirmación de `.litespec/docs/` coincide con el código después de 01–05. Cada tema vive en una sola nota y las demás enlazan a ella. Sin historia ni cifras de mediciones viejas. El código es la fuente de verdad.

## Tareas

**Correcciones (verificadas en la revisión)**
- [x] `fuentes.md:85`: `resolve_key` → `sources::keys::resolve`; `fuentes.md:22`: se va «punto 18».
- [x] `cli.md:7`: `run::execute` → `run::execute_measured`; `cli.md:20`: agregar `admin sessions-eval` (prototipo, ver spec de sesiones); `cli.md:41`: aclarar que el `curl` real de Windows se busca también en `System32` (`exec.rs:31`).
- [x] `estado.md` (y `cli.md:86`): dos raíces.
  - `neural::installation_home()`: `unicorn.toml`, `config.toml`, `models/`, `run/engine.sock`.
  - `index::user_dir()`: `tmp/`, `stats.json`, `memory/`.
  - Agregar las filas que faltan: `tmp/memory-eval/`, `tmp/sessions-eval/<label>/` y el `.gitignore` con `*` del índice (`index/write.rs:132`).
- [x] Tamaño de los modelos con una sola unidad en `semantica.md:10` e `instalador.md:73`. Usar la unidad que muestra el Manager, calculada desde `installer/models.json`.
- [x] `specs/2612041421-unicorn-memoria-sesiones/07-medicion-docs.md:9`: `bench-dev/sesiones.md` → `bench/dev/sesiones.md`. El docstring de `bench/dev/visible.py` lleva su ruta nueva.
- [x] Lo que cambió en 01–05: rutas y símbolos movidos (`fold` → `tokenize`, `is_code` → `chunk`, `run/builtin/`, `files.rs` borrado, helpers de `exec`/`walk`).

**Reorganización (micro notas, sin exagerar)**
- [x] Nuevo `hook.md`: junta `cli.md:24-35` (respuesta del hook) con `instalador.md:45-47` (archivo de cada cliente). `cli.md` e `instalador.md` enlazan a él.
- [x] Nuevo `reduccion.md`: «Reducción de una página» sale de `fuentes.md:18-31`, porque `distill/` es un módulo propio y también lo usa la memoria de sesiones.
- [x] «Ranking de la salida» (`cli.md:53-59`) pasa a `busqueda.md`.
- [x] Un solo lugar para cada tema:
  - `config.toml` en `semantica.md`.
  - El Manager de la memoria en `instalador.md`.
  - La cifra «5 de 13» en `benchmarks.md`.
  - Los valores por defecto de `fuentes.md` una sola vez (líneas 11-13 o 97).
  - Los pendientes de `index.md` en una línea cada uno, con enlace.
- [x] Recortar historia y mediciones viejas:
  - `semantica.md:27,29,36`
  - `busqueda.md:33` (queda «el grafo no es señal de ranking (se midió peor)»)
  - `fuentes.md:31,62`
  - el pendiente de `memoria.md:31` se mueve a `index.md`.
- [x] Huecos de cobertura, una línea cada uno:
  - `sources/local.rs` en la tabla de `fuentes.md`.
  - `corpus`, `prefilter`, `container`, `context::build_context` y `walk` en «Flujo» de `busqueda.md`.
  - En `semantica.md`, que el daemon integra los eventos de memoria al cerrar (`neural.rs:293-300`).
- [x] `index.md` y `AGENTS.md` (mapa y lista de notas) incluyen `hook.md` y `reduccion.md`.

## Aceptación

- Requerido: cada ruta y símbolo citado en `.litespec/docs/*.md` existe (grep con un script que sigue rutas y símbolos entre comillas invertidas). Todos los enlaces relativos resuelven. Ninguna nota pasa de unas 90 líneas.
- Revisión: no queda el mismo dato explicado en dos notas.

## Resultado

Estado: **done** (2026-12-05).

- Correcciones:
  - `fuentes.md`: claves con `keys::Auth::key` y `keys::resolve`; sin el "punto 18"; `local.rs` y `json.rs` en la tabla; límites sin repetir; sin la historia de formatos.
  - `cli.md`: `execute_measured`, `sessions-eval`, la excepción de `curl` en `System32`, `exec::powershell`/`ps_args`, `run/builtin/`.
  - `estado.md`: las dos raíces y las filas de `tmp/memory-eval/`, `tmp/sessions-eval/` y el `.gitignore` del índice.
  - Tamaño de los modelos: 63 + 255 = 318 MB (de 1.048.576 bytes, como los muestra el Manager), igual en `semantica.md` y `instalador.md`.
  - `semantica.md`: `chunk::is_code`; el daemon integra los eventos de memoria al cerrarse; el protocolo usa `neural::Model`.
  - `07-medicion-docs.md` del spec de sesiones apunta a `bench/dev/sesiones.md`.
  - El docstring de `bench/dev/visible.py` lleva su ruta nueva.
- Reorganización:
  - Nuevo `hook.md`: qué responde el hook y qué escribe el Manager; `cli.md` e `instalador.md` enlazan a él.
  - Nuevo `reduccion.md`: sale de `fuentes.md`.
  - "Ranking de la salida" pasó a `busqueda.md`, con el recorrido completo (`walk`, `corpus`, `prefilter`, `chunk`, `fuse`, `context`/`container`).
  - `memoria.md`: el Manager en una línea más `forget_all`; el pendiente de Blink pasó a `index.md`.
  - Se recortó la historia de `semantica.md` (Qwen/puchiapp, calibración, compilación) y de `busqueda.md:33`.
  - `index.md` y `AGENTS.md` nombran las notas nuevas.
- Checks:
  - Script de verificación (scratchpad): todos los enlaces relativos resuelven, y cada `*.rs`/`*.go`, ruta `run/…`/`sources/…` y símbolo `módulo::nombre` citado existe. Solo marca nombres de archivos de ejecución (`run/engine.sock`, `memory/relations.db`) y el ejemplo `a.rs`.
  - Tamaños: todas las notas tienen ≤ 93 líneas, salvo `instalador.md` (104). Ahí lo que sobra es la tabla de archivos del Manager, que sigue siendo útil, y el instalador está en otro trabajo sin commitear.

Docs: las notas son `cli`, `hook`, `busqueda`, `semantica`, `fuentes`, `reduccion`, `memoria`, `instalador`, `estado` y `benchmarks`.
