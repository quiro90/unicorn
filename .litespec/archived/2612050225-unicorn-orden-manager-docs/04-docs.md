# 04 · Docs breves por tema

**Resultado:** la IA abre `index.md`, elige una nota por tema y encuentra el flujo central, sus excepciones y dónde está el código, sin historia ni versiones en el medio. Todo lo que dicen coincide con el código.

## Estructura de cada nota

`# Tema`, una o dos líneas de qué es, y después solo las secciones que hagan falta: **Flujo** · **Reglas y excepciones** · **Dónde está el código** · **Sin verificar**. Sin "Historia", sin "(spec X, vY)" dentro de los puntos, sin números de mediciones salvo los que sostienen una decisión vigente (y entonces con enlace a `bench/dev/`). Lo histórico queda en `archived/` y git.

## Tareas

- [x] `index.md` (< 40 líneas): qué es Unicorn (3–4 líneas), tabla de notas (enlace y para qué sirve) y **Pendientes abiertos** con una línea y enlace cada uno: 4 medición semántica, 8 `unicorn-semantic-recall`, 9 `defs`, 10 sugerencias `TRY:`, 11 primer acierto, 18 binarios/documentos/web, 22 modelo que resuma, 28 memoria de sesiones (spec activo), 29 trazas. Los puntos hechos se van (están en `archived/`). Se quita la mención a MCP del punto 13.
- [x] Nueva `estado.md`: cada archivo y carpeta que existe por Unicorn, quién lo escribe y quién lo lee. `~/.unicorn/`: `bin/` (unicorn, unicorn-manager, ícono en Linux), `models/` (+`manifest.json`), `tmp/` (`sources.db`, `semantic.db`, `strikes.json`, `memory-shown.json`), `run/engine.sock`, `unicorn.toml`, `config.toml` (motor; **trampa:** es otro archivo que `unicorn.toml`), `stats.json`, `installations.json`, `memory/`. En el proyecto: `.unicorn/index.db`, `.unicorn/unicorn.toml`. En cada cliente: skill, archivo de hooks y `.bak-unicorn`. Fuera de archivos: claves en el almacén (`unicorn`/id), PATH, acceso directo. Verificar cada ruta contra el código antes de escribirla.
- [x] `instalador.md`: estructura nueva; corregir "del CLI usa…" (también `unicorn memory …`), llevar "Memorias" a su lugar, completar la lista de `environment` (`memory`), quitar "los 14 de liteSpec", reflejar la tabla única de clientes (paso 02), los archivos nuevos del paso 01 y los errores traducidos del paso 03. Agregar un **Flujo** corto de instalación a uso (Manager → `install()` → hook de sesión → `pre-tool` → `unicorn <herramienta>`), enlazando a `cli.md` para el resto.
- [x] `cli.md`, `busqueda.md`, `fuentes.md`, `semantica.md`, `memoria.md`: misma estructura; partir los puntos de más de ~3 líneas, quitar historia y etiquetas de versión. En `memoria.md`, anotar como excepción que la exploración lee solo `~/.codex/sessions` (`history.rs`) aunque el Manager maneja `CODEX_HOME` y perfiles de Codex. No cambiar hechos que no se verificaron.
- [x] `benchmarks.md`: quitar "va en el cambio `unicorn-final-eval`" (archivado); dejar dónde está cada cosa (`bench/`, `bench/dev/`).
- [x] Mover `.litespec/docs/bench-dev/` a `bench/dev/` (`git mv`) y actualizar las rutas de los enlaces en `.litespec/docs/`, `bench/README.md`, `bench/v0.1.2/README.md`, `bench/v0.1.3/README.md`, `.litespec/specs/2612041421-unicorn-memoria-sesiones/07-medicion-docs.md` y `.litespec/archived/**` (solo la ruta). No tocar `bench/work/` (fuera de git).
- [x] `AGENTS.md`: la línea de notas de `.litespec/docs/` suma `estado.md`; el mapa nombra `bench/dev/`.

## Aceptación

- `index.md` < 40 líneas; ninguna nota tiene sección "Historia".
- Ningún enlace roto en `.litespec/` ni en `bench/` (script corto que resuelve cada `](ruta)` relativo; se ignoran URLs y anclas).
- `bench-dev` no aparece fuera de `archived/` (salvo este spec); en `archived/` solo como texto histórico, que no se reescribe.
- Revisión manual de `estado.md` e `instalador.md` contra el código.

## Evidencia (2026-12-05)

- `index.md`: 31 líneas (recorrido, tabla de notas, pendientes abiertos de una línea). Ninguna nota tiene "Historia"; se quitaron las marcas de spec y versión de `cli`, `busqueda`, `semantica`, `fuentes` y `memoria`.
- `estado.md` nueva; rutas verificadas en el código: `index::user_dir`/`temp_state_dir`, `stats.rs`, `strikes.rs`, `semantic.rs`, `sources/store.rs`, `memory/mod.rs`, `memory/suggest.rs`, `engine.rs`, `neural.rs::installation_home` (`config.toml`).
- `instalador.md` con Flujo, servicio, tabla de clientes, errores traducidos, archivos nuevos y `environment.memory`; `memoria.md` con la excepción de Codex (`history.rs` solo lee `~/.codex/sessions`); `benchmarks.md` sin la referencia a `unicorn-final-eval` y con conclusiones vigentes.
- `git mv .litespec/docs/bench-dev bench/dev`; script de reenlace (scratchpad `relink.py`): 73 enlaces recalculados en docs, `bench/` y `archived/`; chequeo de enlaces relativos: 0 rotos (el único aviso es el ejemplo literal `](ruta)` de este paso).
- Ajuste de la aceptación: `bench-dev` sigue apareciendo como **texto** histórico en `archived/` (por ejemplo "se movió a `.litespec/docs/bench-dev/`"), que no se reescribe; fuera de `archived/` y de este spec, 0 menciones.
- `AGENTS.md`: suma `estado.md`, la estructura de las notas y `bench/dev/`.

Docs: estado — nota nueva con cada archivo que deja Unicorn; las mediciones de desarrollo viven en `bench/dev/`.
