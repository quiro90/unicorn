# unicorn-blink: mediciones livianas

Juego fijo en [`bench/blink/queries.json`](../../../bench/blink/queries.json): 6 consultas de código y 4 de prosa sobre `bench/work/corpus-unicorn` (commit 8871e4362d53), y 4 páginas web guardadas (`bench/blink/pages/*.local.html`, no se versionan: Rust Book, Wikipedia, MDN y GeeksforGeeks; Stack Overflow devuelve 403 a los scripts y se cambió por MDN). Se corre con `python bench/blink/run.py --label NOMBRE` (unos 25 s; sin red) sobre el binario de `~/.unicorn/bin/`.

- **Código y prosa:** `unicorn rg --words "…"` (la prosa con la carpeta `.litespec/docs`, porque `rg` no entra a carpetas ocultas). Evidencia = puesto del archivo / puesto del bloque que contiene las líneas.
- **Web:** `unicorn admin page ARCHIVO "pregunta"` (la misma extracción que `web URL`, sin red ni strikes). Hechos = frases que deben aparecer.
- **Similitud:** `unicorn admin similar` (máximo / mediana de los 90 primeros candidatos léxicos o de los bloques de la página, y la de la evidencia con su puesto). Es la base para calibrar los umbrales.
- **Tiempos:** frío = sin `semantic.db`; caliente = la misma consulta otra vez. Proceso nuevo en cada llamada (sin daemon).

## Base: potion-code-16M-v2 (2026-12-03)

| id | evidencia (archivo / bloque) | hechos | caracteres | frío ms | caliente ms | sim máx / mediana / evidencia (puesto) |
|---|---|---|---|---|---|---|
| c01 | 1 / 1 | — | 2583 | 1656 | 1689 | 0.664 / 0.102 / 0.664 (1) |
| c02 | 1 / 1 | — | 2475 | 733 | 656 | 0.713 / 0.124 / 0.406 (17) |
| c03 | 1 / 1 | — | 2466 | 147 | 120 | 0.378 / 0.085 / 0.308 (5) |
| c04 | 1 / 2 | — | 2543 | 1536 | 1452 | 0.494 / 0.14 / 0.372 (5) |
| c05 (es) | 1 / 1 | — | 2417 | 511 | 433 | 0.504 / 0.218 / 0.504 (1) |
| c06 (es) | 1 / 1 | — | 2456 | 991 | 969 | 0.514 / 0.319 / 0.482 (3) |
| p01 | 1 / 1 | — | 2530 | 289 | 245 | 0.463 / 0.134 / 0.463 (1) |
| p02 | 1 / 1 | — | 2450 | 258 | 193 | 0.562 / 0.22 / 0.562 (1) |
| p03 | 1 / 1 | — | 2499 | 261 | 225 | 0.506 / 0.324 / 0.506 (1) |
| p04 | 1 / 1 | — | 2423 | 395 | 282 | 0.731 / 0.301 / 0.731 (1) |
| w01 | — | 3/3 | 1740 | 211 | 184 | 0.752 / 0.222 |
| w02 (es) | — | 0/2 | 286 | 226 | 177 | 0.277 / 0.06 |
| w03 | — | 2/3 | 1856 | 222 | 237 | 0.724 / 0.158 |
| w04 (es) | — | 0/1 | 795 | 219 | 189 | 0.362 / 0.095 |

- **Código y prosa:** el léxico ya pone la evidencia primera en las 10 consultas; lo que puede mejorar es la semántica (c02: la evidencia queda 17.ª por similitud) y el tiempo.
- **Web en español sobre páginas en inglés (w02, w04): 0 hechos.** potion es de código y no cruza idiomas; w02 devuelve "(no readable text: the page is built with JavaScript…)", un mensaje equivocado: la página tiene texto, solo que nada coincidió con la pregunta (paso 04). En w04, los bloques de código de GeeksforGeeks salen en una sola línea (paso 03).
- **Carga del modelo:** `admin similar` sobre una página mínima tarda 250–370 ms contra 78 ms de `unicorn --version`: cargar potion cuesta unos 200 ms por proceso.
- **Umbrales actuales:** `HIGH_SIMILARITY` 0,5 deja como alta la punta de cada consulta (máximo 0,38–0,75); `UNRELATED_SIMILARITY` 0,2 está cerca de la mediana.

## Blink: code 16M + multilingual 64M (2026-12-03, paso 01)

| id | evidencia (archivo / bloque) | hechos | caracteres | frío ms | caliente ms | sim máx / mediana / evidencia (puesto) |
|---|---|---|---|---|---|---|
| c01 | 1 / 1 | — | 2583 | 3700 | 2259 | 0.671 / 0.161 / 0.671 (1) |
| c02 | 1 / 1 | — | 2476 | 1409 | 1376 | 0.739 / 0.079 / 0.387 (21) |
| c03 | 1 / 1 | — | 2466 | 142 | 126 | 0.584 / 0.162 / 0.349 (12) |
| c04 | 1 / 2 | — | 2550 | 2185 | 2151 | 0.465 / 0.151 / 0.454 (3) |
| c05 (es) | 1 / 1 | — | 2478 | 1166 | 1086 | 0.49 / 0.062 / 0.49 (1) |
| c06 (es) | 1 / 1 | — | 2391 | 1840 | 1887 | 0.537 / 0.159 / 0.537 (1) |
| p01 | 1 / 1 | — | 2517 | 1123 | 1080 | 0.555 / 0.086 / 0.555 (1) |
| p02 | 1 / 1 | — | 2470 | 788 | 716 | 0.567 / 0.124 / 0.567 (1) |
| p03 | 1 / 1 | — | 2490 | 811 | 751 | 0.455 / 0.192 / 0.455 (1) |
| p04 | 1 / 1 | — | 2423 | 1015 | 1051 | 0.599 / 0.103 / 0.599 (1) |
| w01 | — | 3/3 | 1740 | 817 | 706 | 0.647 / 0.066 |
| w02 (es) | — | 0/2 | 286 | 703 | 690 | 0.439 / 0.148 |
| w03 | — | 2/3 | 1825 | 797 | 753 | 0.72 / 0.157 |
| w04 (es) | — | 0/1 | 795 | 700 | 710 | 0.512 / 0.129 |

- **Ranking:** la evidencia sigue primera en las 10 consultas de código y prosa, también las dos en español sobre código (c05, c06): no hace falta comparar comentarios con el modelo de texto. En prosa, la similitud de la evidencia sube y la mediana baja (más separación: p01 0,46 → 0,56 con mediana 0,13 → 0,09).
- **Multilingüe:** en una prueba chica, "predicción de saltos del procesador" da 0,35 contra el párrafo en inglés que responde y 0,13 contra uno ajeno. En las páginas, w02 y w04 siguen en 0 hechos porque la extracción solo suma la similitud a bloques que ya puntúan (paso 04).
- **Dos modelos en una búsqueda:** primero se unieron por RRF y en c02 un README (grupo de texto, flojo) quedó primero, a la par del mejor fragmento de código. Ahora se comparan por similitud / umbral alto de su modelo, y c02 vuelve a 1.
- **Umbrales:** code `high` 0,5 (máximos 0,47–0,74 por consulta); text `high` 0,45 (evidencia de prosa 0,455–0,6; mejores bloques web 0,44–0,72); `UNRELATED_SIMILARITY` 0,2 sigue (texto ajeno ~0,1, relacionado en otro idioma ~0,35).
- **Carga:** cargar el multilingüe tal cual tardaba ~4,4 s; 3,5 s eran las ~30.000 palabras chinas y japonesas que el tokenizador trae como tokens agregados (el autómata que las busca se arma en cada carga). Sin ellas (`neural::without_added_words`) la carga baja a ~0,7 s y las similitudes en texto latino son idénticas (ese texto CJK pasa a partirse por carácter). Code 16M: ~0,2 s, como potion.
- **Tiempo por consulta:** +0,5–1 s contra potion cuando entra el modelo de texto (prosa, web, o código con docs entre los candidatos). Es lo que ataca el daemon (paso 02).

## Daemon de embeddings (2026-12-03, paso 02)

Mismo juego con `engine_idle_minutes = 0` (cada proceso carga los modelos) y con el daemon (por defecto, 2 minutos): **las 14 salidas son idénticas byte a byte**. Tiempos de la corrida completa con daemon (frío = sin caché de vectores, con el daemon ya vivo de la consulta anterior):

| id | sin daemon frío / caliente ms | con daemon frío / caliente ms |
|---|---|---|
| c01 | 2638 / 2589 | 2018 / 1619 |
| c02 | 1548 / 1473 | 907 / 668 |
| c03 | 168 / 133 | 132 / 121 |
| c04 | 2239 / 2166 | 1505 / 1406 |
| c05 | 1231 / 1238 | 535 / 387 |
| c06 | 1817 / 1759 | 1129 / 988 |
| p01 | 1386 / 1029 | 327 / 206 |
| p02 | 1135 / 1172 | 155 / 119 |
| p03 | 1166 / 875 | 190 / 127 |
| p04 | 1072 / 1119 | 318 / 196 |
| w01 | 808 / 775 | 109 / 56 |
| w02 | 975 / 902 | 94 / 75 |
| w03 | 831 / 769 | 137 / 76 |
| w04 | 811 / 810 | 103 / 59 |

Las 3 consultas acordadas, una tras otra (ms):

| id | sin daemon (3 veces) | daemon apagado → 1.ª | 2.ª | 3.ª |
|---|---|---|---|---|
| c01 (código) | 2417 · 2472 · 2451 | 2679 | 1615 | 1587 |
| p02 (prosa) | 922 · 854 · 860 | 949 | 107 | 117 |
| w01 (web) | 876 · 801 · 833 | 991 | 68 | 55 |

- **Sí ahorra:** sin recargar los modelos, prosa y web pasan de ~0,85 s a ~0,1 s por consulta (más rápido que potion en la base: ~0,2 s), y código ~0,8 s menos. Lo que queda en c01/c04 es el trabajo léxico sobre muchos archivos, no el modelo.
- **La primera** (daemon apagado) cuesta lo mismo que sin daemon más ~0,1–0,2 s de lanzarlo: espera a que el daemon cargue en vez de cargar dos veces.
- **Windows:** el daemon heredaba la salida estándar de quien lo lanzaba y el lector (el agente, o el script de medición) esperaba hasta que el daemon se cerrara: se lanzan con las manijas estándar no heredables (`engine::PrivateStdHandles`).

## Reducción web (2026-12-04, paso 04)

| id | hechos base (potion) | hechos ahora | caracteres base → ahora | ms (con daemon) |
|---|---|---|---|---|
| w01 Rust Book | 3/3 | 3/3 | 1740 → 1838 | 85 / 62 |
| w02 Wikipedia (es) | 0/2 | **1/2** | 286 → 1698 | 84 / 62 |
| w03 MDN | 2/3 | 2/3 | 1856 → 2023 | 130 / 81 |
| w04 GeeksforGeeks (es) | 0/1 | **1/1** | 795 → 956 | 81 / 43 |

- **De 5/9 a 7/9 hechos**, y lo que sube es justamente la pregunta en español sobre páginas en inglés: la similitud calibrada de Blink multilingüe deja entrar bloques sin palabras en común (antes w02 devolvía un aviso de "sin texto"). Código y prosa sin cambios (la reducción es solo web).
- Más caracteres porque ahora sí hay contenido (w02) y cada sección lleva su ruta y su ancla (`## Variants › Eager execution (#Eager_execution)`); el tope de `[web]` sigue siendo el máximo.
- **Ruido que salió en las pruebas y se quitó:** listas de la sección "References"/"See also" (por semántica se parecían a la pregunta), notas "See also:", etiquetas de pestaña ("Python").
- **Lo que falta:** w02 no trae la oración "guessing" del primer párrafo (el cruce de idiomas la deja debajo de otras); w03 no trae "ETag", que está en el segundo párrafo de su sección, debajo de bloques de código con `no-cache`.

## Relaciones de código (2026-12-04, paso 05)

Anexo `-- related:` debajo de la etapa alta; el ranking no cambia (primer acierto igual en las 6 de código).

| id | evidencia (archivo / bloque) | anexo | caracteres antes → ahora | ms caliente antes → ahora |
|---|---|---|---|---|
| c01 | 1 / 1 | `order_by_score`, `path_hit`, `bm25f` | 2583 → 2557 | 1942 → 1531 |
| c02 | 1 / 1 | `order_by_score` | 2476 → 2535 | 672 → 745 |
| c03 | 1 / 1 | — | 2466 → 2466 | 127 → 180 |
| c04 | 1 / 2 | `chunk_file_in` | 2550 → 2562 | 1323 → 1358 |
| c05 | 1 / 1 | — | 2478 → 2478 | 383 → 428 |
| c06 | 1 / 1 | — | 2391 → 2391 | 1027 → 1092 |

- **Tiempo agregado:** 35–75 ms con daemon (lectura de los archivos mostrados y sus carpetas); c01 bajó por ruido. Plazo propio de 400 ms: si vence, no hay anexo.
- **Consulta de definición** (`rg "fn bm25f" --words bm25f`): `-- related: bm25f is called in 2 places: …score.rs:208, …sources/rank.rs:88`, ~200 ms en total.
- **Lo que salió en la primera medición y se quitó:** una línea de prosa de un `.py` tomada como definición (c06: ahora solo el mismo lenguaje que el código mostrado), un campo `pub relevance: Relevance` tomado como la definición de `.relevance(` (ahora la línea tiene que declarar algo que se llama), y recorrer todo el repo por cada nombre (hasta +250 ms: ahora solo para nombres que nombran la consulta).
- **Evidencia que faltaba en el top:** ninguna pregunta del juego tiene la evidencia en una definición llamada (c04 la tiene en un segundo bloque del mismo archivo), así que el anexo no cambia el puntaje del juego; aporta contexto (c01 trae `bm25f`, que la consulta nombra).

## Conclusiones

- **Blink** mantiene la evidencia primera en las 10 preguntas de código y prosa (también en español sobre código) y abre la web a preguntas en otro idioma que la página.
- **Daemon:** misma salida, ~0,85 s → ~0,1 s en prosa y web; la primera consulta cuesta como sin daemon.
- **Reducción web:** 5/9 → 7/9 hechos, con más caracteres porque ahora hay contenido y estructura (rutas y anclas).
- **Relaciones de código:** anexo útil en 3 de 6 preguntas por 35–75 ms; no cambia el ranking.
