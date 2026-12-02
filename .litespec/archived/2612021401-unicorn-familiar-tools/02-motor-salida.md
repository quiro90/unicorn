# 02 Análisis de salida y formato de 2 niveles

**Estado:** done.

**Resultado:** una sola pieza recibe los resultados de cualquier herramienta (líneas, archivos o contenido), entiende qué busca la IA, rankea y devuelve la salida en 2 niveles, dentro de topes configurables.

## Contrato

- **Sin retrocompatibilidad** (ver [Reglas](spec.md#reglas-para-quien-implemente-leer-antes-de-empezar)): se borra y se reescribe; nada de alias, migraciones ni código legacy.

- **Un solo motor, no mini-herramientas** (usuario, 2026-12-01): todos los comandos terminan en lo mismo (líneas con coincidencias, una lista de archivos o el contenido de un archivo). Hay una sola pieza que recibe eso, lo analiza y arma la salida. Prolija y con buenas prácticas: **ejecución** (paso 03), **lectura de la salida** (paso 03), **análisis y ranking** (este paso) y **render** (este paso), separados.
- **Entrada del análisis:** una lista normalizada de resultados, sea cual sea la herramienta:
  - **líneas:** `(ruta, línea, texto)`, de `rg`, `grep`, `Select-String`;
  - **archivos:** `(ruta)`, de `find`, `ls`, `Get-ChildItem`, `rg -l`, `rg --files`;
  - **conteos:** `(ruta, n)`, de `-c`;
  - **contenido:** el texto de un archivo, de `cat`, `head`, `tail`, `sed`, `Get-Content`.
  - Más: el patrón y los términos que usó la IA, `--words` y `--weight`.
- **Qué busca la IA:** de los términos del patrón (literales del regex, identificadores), `--words` (con sinónimos) y `--weight`. Con eso se reutiliza el ranking actual: BM25F, cobertura, bono de definición, constantes nombradas, `query.rs` (identificador o lenguaje natural).
- **Sobre lo que devolvió la herramienta, no sobre todo el directorio.** Se puntúan los archivos y líneas de la salida. Para dar contexto se leen esos archivos (o el índice, si está al día) y se arma el fragmento o la definición que contiene la línea. Puede sumar un archivo vecino si es muy fuerte (por ejemplo la definición de un identificador que aparece en los resultados), pero no recorre el repo entero.
- **Volumen:** una salida puede tener miles de líneas. Se lee con un tope (líneas y tiempo, en `unicorn.toml`). Si se corta, el ranking trabaja con lo leído y la línea final lo dice (`-- output cut at 5000 lines; narrow with -g or a path`).
- **Salida en 2 niveles:**
  1. **Contenido:** los mejores (de 5 a 10) con su fragmento, hasta el tope del nivel 1 (~800 tokens). Si es una definición, va su cuerpo; si una clase no entra, su firma y miembros (`container.rs`).
  2. **El resto, en el formato de la herramienta:** `ruta:línea:texto`, o rutas, o `ruta:n`, en orden de relevancia, hasta el tope total (~1.000–1.100 tokens).
  - Rutas relativas, como las da la herramienta.
  - Sin marcas por línea: el orden es la relevancia.
  - **Línea final:** qué quedó afuera y cómo afinar (`-- 34 more in 12 files (narrow with -g or --words)`).
- **Contenido sin `--words` ni `--weight`** (`cat`, `head`…): sale tal cual, solo con el tope. Si se corta, sugiere un rango.
- **Listas de archivos sin `--words` ni `--weight`:** en el orden de la herramienta, con el tope y el conteo. Con ellos, ordenadas por relevancia del nombre y la ruta.
- **Señales:** `STATUS` con `ok`, `weak` y `empty`.
  - **Strikes:** 2 vacíos o 3 débiles. Con cada débil, un consejo corto con nombres reales del repo cuando los haya (`suggest.rs`: `TRY: HIGH_SCORE`); al tercero, `STOP: answer with what you have`.
  - Sin memoria de búsquedas: el conteo de strikes es lo único que se recuerda entre llamadas, y se reinicia solo (por tiempo).
- **`unicorn.toml`** (usuario y proyecto). Reemplaza a `sources.toml`, que se elimina sin migración:

  ```toml
  [output]
  content_tokens = 800    # nivel 1
  total_tokens = 1100     # nivel 1 + nivel 2
  max_candidates = 10     # con contenido
  [run]
  max_lines = 5000        # de la salida de la herramienta
  timeout_secs = 20
  [strikes]
  empty = 2
  weak = 3
  [web]
  # fuentes, idioma, región y límites
  ```

## Tareas

- [x] Tipo de resultado normalizado (líneas, archivos, conteos, contenido).
- [x] Análisis y ranking sobre esos resultados, reutilizando el motor actual.
- [x] Render de 2 niveles con topes por tokens y línea final.
- [x] Strikes con su estado mínimo y sus mensajes.
- [x] `unicorn.toml` (y eliminar `sources.toml` y su código).
- [x] Tests: topes, niveles, volumen grande, strikes.

## Aceptación

- Con los valores por defecto, ninguna salida supera ~1.100 tokens (contador de `tokens.rs`).
- Cambiar los topes en `unicorn.toml` cambia la salida sin recompilar.
- Con una salida de 50.000 líneas, responde dentro del tiempo de `unicorn.toml`.
