# 00 Medición base con potion

**Estado:** done (2026-12-03).

**Resultado:** una línea de base liviana y reproducible con el motor actual (potion), contra la que se comparan Blink, la reducción web y las relaciones de código, y con la que se calibran los umbrales.

## Contrato

- **Juego chico y fijo** en `bench/blink/` (nuevo):
  - **Código (~6):** tomadas de `bench/first-hit-unicorn.json` (corpus del propio Unicorn en commit fijo), con su evidencia (archivo y líneas). Al menos 2 con palabras conceptuales en español, para ver el caso "pregunta en español sobre código".
  - **Prosa y docs (~4):** preguntas conceptuales sobre `.litespec/docs/` y READMEs, con la sección que responde.
  - **Web (~4):** páginas guardadas en disco (una doc técnica, una de Wikipedia, una de Stack Overflow, una con mucho ruido o armada con JavaScript), cada una con su pregunta y los **hechos clave** que el extracto debe contener. Las páginas guardadas son contenido de terceros: van como `*.local.html` (no se versionan); el JSON con preguntas y hechos sí. **Preguntar antes de bajarlas** (URL y tamaño).
- **Qué se anota por consulta:** posición de la evidencia (top 1/3), hechos presentes y faltantes (web), tokens de la salida, tiempo total (primera consulta y siguiente) y la **distribución de similitudes** (mínimo, mediana y máximo; qué cayó sobre `HIGH_SIMILARITY` 0,5 y bajo `UNRELATED_SIMILARITY` 0,2). Estas cifras son las que se recalibran en 01.
- **Cómo se corre:** sin agentes, con el binario. Código y prosa con `unicorn rg … --words …`/`admin eval`; web con `unicorn web <archivo local o servidor en 127.0.0.1> "pregunta"`. Si hace falta, un modo de `admin eval` (o un script chico en `bench/blink/`) que lea el JSON y escriba la tabla. Nada de corridas largas.
- **Supuesto:** `unicorn web` hoy no lee archivos locales; servir las páginas con un servidor en 127.0.0.1 choca con `guard.rs` (bloquea loopback). Resolver con la vía mínima: una entrada de prueba que pase el HTML guardado directo a la extracción (por ejemplo, un modo de `admin eval` que no sale a la red). Decidir al implementar y anotar.

## Tareas

- [x] Elegir las preguntas y escribir `bench/blink/queries.json` (código, prosa, web; evidencia y hechos clave).
- [x] Bajar y guardar las 4 páginas como `bench/blink/pages/*.local.html` (con permiso).
- [x] Vía de ejecución sin red para las páginas guardadas.
- [x] Correr con potion y anotar en `.litespec/docs/bench-dev/blink.md` (sección "base"): tabla por consulta y la distribución de similitudes.
- [x] Medir el tiempo de carga de potion (primera consulta en frío y en caliente) como referencia para el daemon.

## Aceptación

- `bench/blink/queries.json` versionado; las páginas no.
- `bench-dev/blink.md` tiene la tabla base completa y se puede repetir con un comando documentado.
- Correr el juego entero tarda menos de ~1 minuto.

## Hecho

- `bench/blink/queries.json` (6 código, 2 de ellas en español; 4 prosa; 4 web, 2 en español sobre páginas en inglés) y `bench/blink/run.py` (unos 25 s, sin red; resultados en `bench/blink/results/*.local.json`).
- Páginas guardadas (permiso del usuario, 2026-12-03): Rust Book, Wikipedia, MDN, GeeksforGeeks (~800 KB). Stack Overflow devolvió 403 y se cambió por MDN.
- **Vía sin red** (decisión del supuesto): `unicorn admin page ARCHIVO "pregunta" [--url URL]` (`run::web::saved_page`, misma extracción que `web URL`, sin strikes) y `unicorn admin similar "consulta" [RUTA] [--page ARCHIVO]` (similitud con los candidatos léxicos o los bloques; `run::web::saved_page_blocks`). `reader.rs::html_document` arma el `Document` igual que `read`.
- `.gitignore`: `bench/**/*.local.*` (antes solo `bench/*.local.*`).
- Medición base anotada en [bench-dev/blink.md](../../docs/bench-dev/blink.md#base-potion-code-16m-v2-2026-12-03). Carga de potion ≈ 200 ms por proceso.
- Checks: `cargo build --release` en verde; la corrida completa terminó sin errores.

Docs: benchmarks (juego `bench/blink/` y `bench-dev/blink.md`); cli (`admin page` y `admin similar`, de mantenimiento).
