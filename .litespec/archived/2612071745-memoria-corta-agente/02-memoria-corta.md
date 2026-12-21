# 02 · Memoria corta compartida

**Resultado:** `memory::recent` (nuevo, `crates/unicorn-core/src/memory/recent.rs`) recuerda, por proyecto y agente, qué rutas se entregaron y cuándo, durante `memory.recent_secs`.

Requiere de 01: `agent::identity() -> Option<String>`.

## Diseño

- Archivo `recent.json` en `index::temp_state_dir()` (junto a `strikes.json`). Forma: lista de `{ project, agent, kind, path, at }` (`kind`: `shown` o `suggested`, para que una sugerencia no cuente como resultado ya visto), con `path` relativa a la raíz del proyecto y separada con `/`. Al cargar se descarta lo vencido.
- API:
  - `Recent::load(cwd, window, now)`: resuelve la raíz (`stats::project_root`) y la identidad, y lee el archivo.
  - `shown_at(kind, path) -> Option<u64>`: hace cuánto se entregó (o sugirió) a este agente en este proyecto.
  - `remember(kind, paths, now)` y `save()`.
  - Para los tests, `load_in(file, project, agent, window, now)` con todo inyectado.
- Agente `None` → clave solo con el proyecto (lo de hoy, sin regresión).
- Tope: 2.000 entradas; al pasarlo, salen las más viejas. Escritura completa del archivo (es chico); si falla, sin recuerdo.
- **Config:** `[memory] recent_secs` en `config.rs` (`Memory`, `RawMemory`, `Layer::over`, `Config::parse`, la lista de valores, `BOUNDS` con tab `memory`, grupo `files`, unidad `secs`, de 30 a 900) y el comentario de cabecera del archivo. Por defecto 120.

## Tareas

- [x] `memory/recent.rs` con la API y su test: guarda y lee; vence con la ventana; agentes distintos no se ven; rutas desde subcarpetas coinciden; tope de entradas.
- [x] `memory.recent_secs` en `config.rs`, con test de valor por defecto y de rango (29 y 901 rechazados).
- [x] `estado.md` en el paso 05 (no acá).

## Aceptación

- `cargo test -p unicorn-core recent` y los tests de `config` verdes.
- `unicorn.toml` con `[memory] recent_secs = 60` cambia la ventana (test de `Config::parse`).

## Evidencia

- `memory/recent.rs`: índice `(kind, ruta) → hora` al cargar, para consultar miles de rutas de una salida. `load` usa `agent::identity`; en `cfg(test)` cada carga es otro agente con un archivo temporal (los tests del núcleo no se mezclan ni tocan el estado real).
- `cargo test -p unicorn-core --lib -- memory::recent config`: verde (3 tests de `recent`; `defaults_without_files` comprueba 120 y `recent_secs = 60`; los tests genéricos de `BOUNDS` cubren 30 y 900 y rechazan 901).

Estado: done.

Docs: memoria — `tmp/recent.json` con `{project, agent, kind, path, at}`, rutas relativas a la raíz, tope 2.000 entradas; `[memory] recent_secs` 120 (30–900).
