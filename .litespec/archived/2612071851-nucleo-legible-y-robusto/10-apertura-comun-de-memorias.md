# 10 · Apertura común de las dos bases de memoria

**Resultado.** La memoria de archivos (`relations.db`) y la de sesiones (`sessions.db`) siguen siendo dos bases separadas con esquemas propios (decisión del proyecto), pero abren, versionan y escriben con un solo código.

**Punto de partida.** `Store::open`, `Store::open_existing`, `Store::conn`, `Store::write` y `version_of` están copiados casi letra por letra en [memory/store.rs](../../../crates/unicorn-core/src/memory/store.rs) y [memory/sessions/store.rs](../../../crates/unicorn-core/src/memory/sessions/store.rs); solo cambian el esquema y su versión.

**Decisiones.**
- Módulo nuevo `memory/db.rs`: `Db<S>` con `open`, `open_existing`, `conn` y `write`, y el trait `Schema` (`SQL`, `VERSION`). El trait tiene exactamente dos implementaciones, una por base: es lo que distingue cuál se abre.
- Cada módulo declara su esquema (`Relations`, `Sessions`) y `pub type Store = Db<…>`: los llamadores (`Store::open(path)`, `store.write(…)`) no cambian.
- La tabla de lotes (`batch::SCHEMA`) la crea `Db::open` para las dos.
- Se borra el comentario huérfano «Borra la base y sus archivos de WAL» de `memory/store.rs`.

**Tareas**

- [x] `memory/db.rs` con sus comentarios del porqué (WAL, solo lectura en caliente, versión 0 = base vacía).
- [x] Las dos `store.rs` usan `Db`; borrar su copia de `open`/`open_existing`/`write`/`version_of`.
- [x] Docs: `memoria.md` (dónde vive la apertura común).

**Comprobaciones (requeridas).** La suite de memoria pasa sin cambios; un test de `db`: una base de otra versión se descarta al abrir y `open_existing` no la abre.

**Hecho (2026-12-07).** `memory/db.rs` (`Db<S>`, `Schema`, `version_of`) con el test `a_base_of_another_version_is_not_read_and_is_replaced_on_open`; `store.rs` declara `Relations` y `sessions/store.rs` `Sessions`, cada una con `pub type Store = Db<…>`. Los llamadores no cambiaron. Se borró el comentario huérfano.
Docs: memoria — apertura común en `db.rs`.
