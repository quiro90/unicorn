# 00 Corpus, arnés y línea de base

**Estado:** done (2026-12-04).

**Resultado:** un corpus chico, real y reproducible, con consultas por idioma de dos tipos (palabras clave y preguntas naturales), un arnés que mide cada variante con el binario real, y la base (variante A, el código de hoy) anotada.

## Contrato

- **Corpus real (nuevo):** `bench/multilingue/fetch.py` baja artículos de Wikipedia en una **revisión fija** (`oldid`, licencia CC BY-SA 4.0) de japonés, chino, coreano, tailandés, árabe, hindi, italiano, alemán, ruso, español e inglés: "Hash table" y "Compiler".
  - Guarda el HTML (para `distill`, con `unicorn admin page`) y una versión en texto (para la búsqueda local) en `bench/work/multilingue/` (fuera de git).
  - La procedencia queda en `bench/multilingue/SOURCES.md`: URL, revisión, licencia y fecha.
- **Casos difíciles (nuevo, versionados, escritos a mano):** `bench/multilingue/fixtures/`. Incluye:
  - código con comentarios en japonés;
  - el límite `東京都`/`京都`;
  - partículas coreanas (`사용자가`/`사용자를`);
  - virama en hindi;
  - un documento mixto español-japonés.
- **Consultas:** `bench/multilingue/queries.json`, por idioma: palabras clave como las escribiría un agente en `--words` y preguntas naturales.
  - La evidencia es un fragmento de texto, no un número de línea, para que sobreviva cambios del extractor.
  - Los casos difíciles tienen además una evidencia que **no** debe salir primera (falsos positivos).
- **Arnés:** `bench/multilingue/run.py`, mismo estilo que `bench/blink/run.py`:
  - local: `unicorn rg --words`;
  - preguntas sobre páginas: `unicorn admin page`;
  - anota si el archivo de la evidencia sale primero, si su línea aparece en los primeros 1.000 caracteres y si aparece en la salida; los hechos en `distill`, los caracteres y los tiempos. (El puesto de la línea se descartó: con un solo archivo las líneas salen en el orden del documento.)
  - Resumen por idioma y tipo de consulta.
- **Costos:** tamaño del binario, tamaño de `line_tokens` (sumado desde `.unicorn/index.db`) y tiempo de `unicorn admin index` sobre el corpus.

## Tareas

- [x] `fetch.py`, `SOURCES.md`, casos difíciles y `queries.json`.
- [x] `run.py` con resumen por idioma y tipo.
- [x] Base A y `bench/blink --label multilingue-base`, anotadas en `.litespec/docs/bench-dev/multilingue.md`.

## Aceptación

- El arnés corre de punta a punta sobre el binario actual y la tabla de base muestra dónde falla cada idioma.

## Evidencia

- `python bench/multilingue/fetch.py --pin` (22 páginas, revisiones en `sources.json`); 51 consultas locales y 11 páginas validadas contra el texto.
- `run.py --label A-full` con el binario de 737b6a6 en `<home>/bin` (con Blink) y `bench/blink --label multilingue-A`: tablas en `bench-dev/multilingue.md`.
- Hallazgo: un binario fuera de `<home>/bin` no encuentra los modelos (`neural.rs::installation_home`). Así se mide el motor léxico solo.

Docs: bench-dev/multilingue.md, la base y su lectura (japonés, chino y tailandés con pregunta natural dan salida vacía; Blink no crea candidatos).
