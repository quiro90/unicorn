# CLI

`unicorn <comando conocido> … [--words "…"] [--weight "…"]` corre la herramienta real, ordena su salida y la entrega por etapas dentro de un tope de tokens. Crates: `crates/unicorn-core` (biblioteca; la superficie está en `run/`) y `crates/unicorn-cli` (binario).

## Flujo

1. `main.rs` atiende `hook` sin clap (siempre sale con 0); manda a clap `stats`, `recall`, `admin`, `memory`, `settings` y `apis` (ocultos, para el Manager; `settings` da el catálogo de `config::catalog` en JSON y `settings --check ARCHIVO` valida un `unicorn.toml` antes de guardarlo; `apis` hace lo mismo con `apis.toml`, ver [fuentes.md](fuentes.md)), `engine` (oculto), `--help` y `--version`; todo lo demás va a `unicorn_core::run::execute_measured`.
2. `Tool::recognize` (lista blanca) reconoce la herramienta; se quitan `--words` y `--weight`.
3. Se ejecuta la herramienta real sin shell (`run/exec.rs`, `run/real.rs`) o, si no está, el respaldo interno; lo que no es lectura pasa tal cual.
4. `run/analyze.rs` ordena la salida con el motor ([busqueda.md](busqueda.md), [semantica.md](semantica.md)).
5. `run/page/` arma la salida por etapas.
6. El CLI imprime, vacía stdout y después llama a `stats::record` y `memory::record` (eventos de la [memoria de archivos](memoria.md)).

Con `dev-log` ([benchmarks.md](benchmarks.md#features-de-compilación-para-medir)), `main` empieza el registro (`devlog::init`) y deja `process start` (argv, cwd, exe, versión), `run done` (el `stats::Sample`), `run recorded` (ms de las estadísticas y la memoria), `process error` y `process end` (código). `--version` lleva `+dev-log`/`+dev-pace` si el binario las tiene. Un `unicorn.toml` que no se pudo leer o parsear queda en `config invalid` (`Config::load_files`, el único lector de las capas).

## Superficie

- **Búsqueda:** `rg`, `grep` (y `egrep`), `Select-String` (`sls`), `git grep` (`-n -z --no-color`; `tool::join_subcommand` une `git grep` en un solo comando y ningún otro subcomando de git se reconoce) y `findstr` (flags `/X` y `/X:valor`, `args::Style::Slash`; se le suma `/N` y `real::parse_findstr` lee `archivo:línea:texto` o `línea:texto` con un solo archivo).
- **Archivos:** `find`, `ls`, `Get-ChildItem` (`gci`, `dir`), `fd` (`fdfind`; `--color never`) y `tree` (`-f -i -n --noreport`: una ruta por línea).
- `fd`, `tree`, `git grep` y `findstr` no tienen respaldo interno: sin el programa, `-- error: … is not installed`. Escrituras que corren tal cual (`is_direct`): `fd -x/-X`, `tree -o`, `git grep -O`.
- **Lectura:** `cat`, `head`, `tail`, `sed`, `Get-Content` (`gc`, `type`); atajos `ARCHIVO:A-B` y `ARCHIVO#nombre` (definición por nombre, ruta `symbol` del motor).
- **Web:** `web "pregunta"`, `web URL ["pregunta"]` y `curl`/`wget`/`Invoke-WebRequest` (`iwr`) con captura propia. Unicorn decide consulta o URL; la IA no elige fuentes ni API ([fuentes.md](fuentes.md)).
- **Memoria de sesiones.** `unicorn recall ["tema"] [--since DÍA] [--until DÍA] [--project R]` busca notas guardadas sin ejecutar el LLM, primero del proyecto actual y después de los demás (marcados con `project:`), y muestra los puntos que responden, agrupados por tema. La tarea programada y el Manager usan los subcomandos `memory sessions*`. [Memoria de sesiones](memoria.md#memoria-de-sesiones)
- **Mantenimiento:** `unicorn admin index|status|eval|stats|similar|page|memory-eval|sessions-eval` (`--index-dir` oculto, o `UNICORN_INDEX_DIR`). `sessions-eval` mide la [memoria de sesiones](memoria.md#memoria-de-sesiones) con sesiones reales. `eval` acepta `--mode` (`text` es la línea de base sin motor), `--no-index`, `--stem`, `--no-synonyms`, `--prf`, `--no-proximity`. `similar` y `page` sirven para calibrar. `unicorn engine [--stop]` es el daemon de embeddings; `admin status` muestra su línea `ENGINE:`.
- **Estadísticas:** `unicorn stats [RUTA] [--all]`: sin ruta, todos los proyectos. No borra (eso es `admin stats --reset`).
- **Documentación de uso:** un solo texto, `skills/unicorn/SKILL.md`. Rust lo incluye (`run::guide()`, sin el frontmatter) como guía de `session-start`; el Manager lo instala como skill en todos los clientes. Su `description` es una orden (usarlo siempre en vez de rg, grep, curl, WebSearch y WebFetch); la sección Web no nombra fuentes ni API. Test: `run::tests::every_command_in_the_skill_is_whitelisted` (cada comando nombrado está en la lista blanca y viceversa; cuerpo < 450 tokens).

## Hook

`unicorn hook pre-tool|session-start --agent …`: en [hook.md](hook.md).

## Ejecución (`run/exec.rs`, `run/real.rs`)

- Proceso directo sin shell, `stdin` nulo, tope de líneas (`[run] max_lines`, 15.000: lo que se analiza antes de ordenar, no lo que recibe el agente) y de tiempo (`timeout_secs`, 20).
- Solo se agregan flags que existen en GNU y BSD: `rg -n --no-heading --with-filename --null`, `grep -H -n --null` (no `-Z`: en macOS es descomprimir). Los flags de la IA pasan tal cual; una diferencia de BSD le llega como error de la herramienta.
- **Windows:** se saltea `System32` al buscar el programa (su `find` no es el de Unix), salvo para `curl` (`exec::locate_any`: el `curl.exe` real de Windows vive ahí) y se pasa `MSYS=noglob`/`CYGWIN=noglob` (Git para Windows expande `l*`). PowerShell va por `pwsh -NoProfile -NonInteractive -Command` (`exec::powershell`, `exec::ps_args`) con valores entre comillas simples y nombres de parámetro validados; los casos simples van al motor interno.
- **Unix:** el programa del `PATH` tiene que ser ejecutable.
- **Respaldo interno** (`run/builtin/`, con `ignore` y `regex`) si la herramienta no está: mismas formas de salida; un flag desconocido sale como `NOTE: -x ignored (built-in rg)`, nunca como error. `run/tests_tools.rs` compara herramienta real y respaldo.
- **Sin bloqueos:** Unicorn no maneja permisos (lo decide el agente). Solo se rechaza `tail -f` (`tool::refusal`: nunca termina).
- **Paso directo** (`tool::is_direct`, `real::direct`, `page::direct`): lo que no es lectura corre en la herramienta real sin flags agregados y vuelve tal cual bajo `-- <tool> ran as-is:` (con `-- exit code N` o `-- done, no output`), sin ranking ni strike. Incluye `sed` que no solo imprime (`-i`, `w`, `e`, flags no de lectura o abreviados), `find -delete/-exec/-ok*/-fprint*/-fls`, `rg --pre/--hostname-bin` y `curl`/`iwr` que envían (`-d`, `--json`, `-F`, `-T`, `-X` distinto de GET/HEAD, `-K`, `-Method`, `-Body`, `-InFile`). Sin la herramienta, error: el motor interno no emula escrituras.

## Documentos y comprimidos (`content/`)

- `docx`, `xlsx`, `pptx`, `odt`, `ods` y `odp` se leen y se buscan como Markdown, sin flags. `content::classify` es el único lector de archivos del proyecto (motor, índice, respaldo, `-- related:`) y convierte por extensión.
  - Texto: títulos (por el nombre interno del estilo, así `Ttulo1` de un Word en español es `#`), listas y tablas.
  - Planillas: `## hoja` y bloques de 40 filas con el encabezado repetido; valores calculados, no fórmulas. Una celda de Excel con formato de fecha u hora (integrado o propio, según `xl/styles.xml`) sale como `2026-12-06`, `2026-12-06 14:30` o `14:30`, con la serie de 1900 o la de 1904 que declare el libro.
  - Presentaciones: `## Slide N: título`, el texto como lista y `> notes:`.
- La herramienta real no los lee. Si el comando nombra un documento, responde el motor interno; una búsqueda real de un directorio suma lo que el motor interno encuentra en los documentos del alcance (`real::with_opaque`, `builtin::search_opaque`).
- Una lectura avisa `NOTE: ARCHIVO read as Markdown converted from docx, …; line numbers refer to it`. `ARCHIVO:A-B`, `head` y `sed -n` cortan ese Markdown.
- Topes: el documento se lee hasta 20 MB (está comprimido) y el Markdown hasta 1 MB en la búsqueda y el índice, 20 MB en una lectura; lo que no entra se corta con `truncated` en el aviso. Cada parte XML, hasta 64 MB descomprimidos, leída con las mismas reglas que una entrada de comprimido (`archive::zip_entry`: cifrada o con proporción sospechosa, error). Un documento dañado o cifrado es binario.
- **Comprimidos como carpetas** (`content/archive.rs`): `zip`, `7z`, `tar`, `tar.gz` y `tgz`. `backup.zip/src/a.rs` es una ruta para todos los comandos (`content::resolve`; si existe una carpeta real con ese nombre, gana la carpeta). Nada se extrae a disco.
  - `find`, `ls`, `Get-ChildItem` y `rg --files` listan las entradas, con las carpetas internas que salen de sus rutas (`tree` y `fd` no, porque no tienen motor interno); `rg` busca adentro, también en los documentos; `cat`, `head`, `sed -n`, `ARCHIVO:A-B`, `#nombre` y `--words` leen una entrada. `cat backup.zip` responde que se liste con `ls`.
  - Con la herramienta real, el comando que nombra un comprimido o una ruta interna va al motor interno, y un listado o búsqueda de un directorio suma las entradas (`builtin::files_opaque`, `builtin::search_opaque`). Para eso, un recorrido en paralelo que solo mira nombres junta los documentos y comprimidos del alcance, con las reglas de ocultos, ignore y profundidad de la herramienta (`walk::opaque_files`); sin ninguno no se suma nada, y con alguno el motor interno trabaja solo sobre esa lista. Con el binario de debug: `find crates` (sin comprimidos), 0,3 s; `find .` sobre 41.000 archivos con un tar en `node_modules`, 1,2 s, de los que unos 0,5 s son ese recorrido.
  - Al recorrer carpetas, un zip se abre siempre (su índice central es barato); un tar o 7z, solo hasta 8 MB, porque listarlo obliga a descomprimirlo. Uno nombrado se abre igual. Un comprimido dentro de otro se lista pero no se abre.
  - Topes: comprimido de hasta 256 MB, 20.000 entradas y 512 MB descomprimidos; una entrada, hasta 20 MB; proporción de compresión de hasta 200 por entrada de zip o en un tar.gz (zip bomb). Si se pasa, solo nombres: el listado las muestra y la búsqueda no las lee. Una entrada cifrada se lista y no se lee.
  - tar y 7z de hasta 64 MB se descomprimen una vez enteros a una caché del proceso (un solo comprimido); los más grandes se recorren hasta la entrada pedida.
  - `unicorn unzip -l X`, `tar -tzf X`, `7z l X` (listar) y `unzip -p X m`, `tar -xzOf X m` (imprimir) se traducen a `find X` y `cat X/m` antes de reconocer la herramienta (`run/archives.rs`); las demás formas no se reconocen.

## `--words` y `--weight` (`tool::reserved`, `run/words.rs`; `fold` en `tokenize.rs`)

- Separados por espacio o coma; normalizados como el tokenizador (minúsculas, sin acentos, identificadores partidos, letras y números juntos: `bm25`, `k1`).
- `--words` sin patrón: se arma `-i -e palabra…` con las palabras de 3+ letras o con dígitos y sus sinónimos; en chino, japonés o tailandés, sus palabras segmentadas desde 2 caracteres (`grep` suma `-r` y `.`; `Select-String`, `-Pattern a,b -Path .`). Un posicional que existe como ruta es ruta, no patrón.
- `--weight`: un término con `/` o comodín es zona; si no, palabra. Suma, nunca filtra.

## Salida por etapas (`run/page/`, `budget.rs`)

Un mensaje corto al inicio de cada etapa, sin línea de estado general. Todas las políticas de tamaño viven en `crates/unicorn-core/src/budget.rs` (`Proportional`, `take_lines` y `keep_if_smaller`), y las claves numéricas de `[output]` son: `min_tokens` (600, piso sin recorte porcentual), `max_tokens` (5000, techo de seguridad indicativo), `search_high_percent` (40 %), `search_rest_percent` (20 %), `list_percent` (40 %), `max_candidates` (10), `related_tokens` (120), `related_max` (3) y `often_used_max` (3). Ningún techo obliga a rellenar, y si los extractos pesan más que el original crudo se entregan las líneas originales reordenadas; en una búsqueda, los anexos `-- related:` y `-- often used with:` se conservan aunque sumen sobre el original. `take_lines` corta por líneas enteras; solo una primera línea que sola supera el techo (minificado, JSON o log de una línea) se corta. Cada clave numérica tiene rango y paso en `config/catalog.rs` (`BOUNDS`), que también lee el Manager; un valor fuera de rango, de paso o con claves del formato anterior hace fallar la carga.

- **Sin `--words` ni `--weight`:** Unicorn no recorta por relevancia; reordena por pesos (`test_weight`, `noise_weight`, `docs_weight`) y frena limpiamente en `output.max_tokens` (en listados grandes que superan `max_tokens`, agrupa por carpeta con `run/group_paths.rs`, conserva el encabezado con el total y reparte el espacio que sobra en más nombres por carpeta). En una búsqueda salen igual `-- related:` y `-- often used with:`, armados con los primeros `max_candidates` resultados; no hay extractos de código.
- **Con `--words` o `--weight`:** por debajo de `min_tokens` reordena sin recorte porcentual; por encima calcula techos máximos `clamp(% × original, min_tokens, max_tokens)` y aplica freno de relevancia (`budget::KNEE = 0,35` en etapa alta, el mismo de la reducción web, `LOW_KNEE = 0,15` en etapa baja) para no rellenar con ruido.
- `-- high relevance (K of N matches in F files):` y bloques `[n] ruta:a-b símbolo` con sus líneas (`N:` coincidencia, `N-` contexto). Un fragmento de más de 12 líneas sale como la primera línea y ±2 alrededor de cada coincidencia.
- **Abreviación** (`page/rows.rs::abbreviated`): un bloque que no entra conserva su cabecera con el rango original y las filas que caben, en orden y con `…` en los huecos. En una búsqueda, solo coincidencias reales (primero una definición exacta del patrón, después las de mayor cobertura); en una lectura con `--words`, las líneas con las palabras y la firma. Si no cabe ni una fila, el bloque pasa a la etapa baja. `K` y `-- related:` cuentan solo lo impreso.
- `-- related:` (`run/related.rs`, solo código, plazo 400 ms): hasta `related_max` (3) definiciones que llama el código mostrado, del mismo lenguaje, no mostradas y relacionadas con la consulta (palabra en común o similitud de code ≥ 0,5); y si la consulta nombra el símbolo del primer resultado, cuántas llamadas tiene y dónde. No cambia el ranking.
- `-- often used with:` (`memory/suggest.rs`, solo búsquedas con resultado bueno, después de `-- related:`): hasta `often_used_max` (3) archivos de la memoria ([memoria.md](memoria.md)).
- `-- low relevance:` y `ruta:línea:texto` en orden de relevancia.
- Pie: `-- omitted N files with no relation to --words` (desde 2), `-- N more matches in F files (narrow with -g, a path or --words)`, `NOTE:` del corte o del respaldo, `TRY:` (nombres reales parecidos, en una búsqueda débil) y `STOP: no useful results in N searches; answer with what you have or change the approach`.
- Sin resultados: `-- no results (engine)`; error: `-- error (engine):` y su mensaje.
- Archivos: `-- N files (engine):` ordenados por nombre y ruta con las palabras. Conteos (`-c`): `-- T matches in F files (engine):` con el total aunque la lista se corte. `-q`, `--json`, `--stats`: tal cual.
- Lectura de archivos y documentos (`content_plain`, `content_words`): sin `--words`, entrega el texto limpio completo hasta `output.max_tokens` (con `sed -n 'X,Yp'` e índice `-- other sections:` de encabezados si es Markdown u Office y se corta); con `--words`, extrae las partes relevantes que superan el freno de relevancia hasta `max_tokens`, lista el resto como `ARCHIVO:A-B` compacto y aplica `keep_if_smaller`.
- **Rutas:** relativas al directorio actual (absolutas fuera de él), con `/`.
- **Exclusiones** (`[search] exclude`, `exclude.rs`; por defecto `*.min.js`, `.git/` y `.unicorn/`, sin ninguna ruta fija aparte): lo que no aparece cuando la IA explora. Una lista propia reemplaza a la de por defecto: para seguir ocultando `.git/` y `.unicorn/` hay que incluirlos. Valen en búsquedas, listados, comprimidos, `-- related:`, `-- often used with:` y `post-tool`, sin aviso.
  - Sintaxis de `.gitignore`, anclada en la raíz del proyecto (`stats::project_root`): valen igual desde una subcarpeta. Fuera del proyecto valen los patrones sueltos, no los anclados.
  - **Lo nombrado se muestra:** `cat dist/x.js`, `dist/x.js#simbolo`, `ls .git/`, `rg x dist/` y `find . -name '*.min.js'` levantan, solo para ese comando, la exclusión que cubre lo que escribió la IA (`run/exclude.rs::named`). Estar parado dentro de una carpeta excluida cuenta como nombrarla.
  - La herramienta real corre sin flags agregados: se filtra su salida antes del ranking. Los recorridos propios podan la carpeta.
  - La memoria de archivos y la de sesiones no las usan al aprender; solo se filtra lo que muestra `-- often used with:`.
- **Límites** del respaldo y del motor: binarios (byte NUL) y archivos de más de 1 MB quedan afuera (una lectura nombrada, hasta 20 MB; los documentos, ver arriba). No se ocultan `.env*`, claves ni certificados: rigen `.gitignore` en recorridos amplios y el pedido explícito del usuario o la IA.

Si el agente repite una búsqueda dentro de la ventana de la [memoria corta](memoria.md#memoria-corta-memoryrecentrs-agentrs), lo que ya vio baja al final y la página empieza con `-- N files already shown …` (o avisa que no hay otros resultados).

## Strikes (`run/strikes.rs`)

- `strikes.json` en `~/.unicorn/tmp/`, por proyecto (`stats::project_root`). `[strikes] empty = 2`, `weak = 3`; vuelve a cero con un resultado bueno o tras 10 minutos sin llamadas.
- Solo suman entre consultas parecidas (`stats::similar`: comparte al menos la mitad de la huella con la anterior), así dos agentes que buscan cosas distintas no se suman.
- Débil = nada con relación o la mejor cobertura de `--words` de los 3 primeros < 0,5. Un error o una ejecución directa no cuentan.
- Nunca bloquean y no se muestra el contador: solo `STOP:` al llegar al tope (sin `STOP:`, un modelo chico repite la misma búsqueda decenas de veces).

## `unicorn.toml` (`config/`: tipos en `mod.rs`, capas en `layer.rs`, rangos y catálogo en `catalog.rs`)

`~/.unicorn/unicorn.toml` y `.unicorn/unicorn.toml` del proyecto (el más cercano hacia arriba; `~/.unicorn` nunca cuenta como proyecto, ni con `UNICORN_HOME` redirigido), campo a campo (se fusionan las tablas antes de leerlas; una lista del proyecto reemplaza entera la del usuario; cada archivo se valida por separado y el error lo nombra): `[output]` (`min_tokens` 600, `max_tokens` 5000, `search_high_percent` 40, `search_rest_percent` 20, `list_percent` 40, `max_candidates` 10, `related_tokens` 120, `related_max` 3 y `often_used_max` 3), `[search]` (`max_files` 300, `test_weight` 0.6, `noise_weight` 0.5, `docs_weight` 0.75, `omit_unrelated_from` 2 y `exclude`, ver [busqueda.md](busqueda.md)), `[recall]` (`points` 16, `extracts` 8), `[semantic]` (`candidates` 30, `timeout_secs` 15, `idle_minutes` 2; solo en el archivo del usuario, [semantica.md](semantica.md)), `[run]`, `[strikes]`, `[web]` ([fuentes.md](fuentes.md); el modelo y la URL de cada API van aparte, en `apis.toml`), `[memory] relations_mb` (300 por defecto, entre 300 y 1024) y `recent_secs` (120, entre 30 y 900: [memoria corta](memoria.md#memoria-corta-memoryrecentrs-agentrs)), `[sessions]` (`enabled`, `server`, `model`, `args`, `budget_mb` 300–3072, `max_blocks` 20 por tanda, `max_minutes` 30 de la tanda base, `while_away` `true`: más tandas con la PC inactiva, ver [memoria.md](memoria.md#corrida-unicorn-memory-sessions-la-lanza-la-tarea-programada); solo en el archivo del usuario, en uno de proyecto es un error) y `[ui] language` (`es` o `en`, solo para `stats`; sin la clave, el del sistema: `es*` → `es`, si no `en`). Cada clave numérica tiene su rango en `config::BOUNDS` (lo usa también el Manager); un valor fuera de rango es un error. Los pesos internos calibrados con `admin eval` no se configuran. Dónde se busca: [estado.md](estado.md).

Todas las claves son opcionales; estos son los valores por defecto, salvo `[sessions]` y `[sessions_cloud]`, que muestran una configuración de ejemplo:

```toml
[output]
min_tokens = 600          # hasta este tamaño no se recorta por porcentaje
max_tokens = 5000         # techo de seguridad de cualquier salida
search_high_percent = 40  # % del original para los mejores resultados
search_rest_percent = 20  # % del original para el resto
list_percent = 40         # % del original para listados filtrados
max_candidates = 10       # resultados con contenido
related_tokens = 120      # anexo `-- related:` (0 = sin anexo)
related_max = 3
often_used_max = 3        # archivos de `-- often used with:` (0 = sin sugerencias)

[search]
exclude = ["*.min.js", ".git/", ".unicorn/"]
max_files = 300
test_weight = 0.6
noise_weight = 0.5
docs_weight = 0.75
omit_unrelated_from = 2

[recall]
points = 16               # puntos principales
extracts = 8              # temas secundarios (0 = ninguno)

[semantic]                # solo en el archivo del usuario
candidates = 30
timeout_secs = 15
idle_minutes = 2          # cuánto quedan los modelos en memoria (0 = sin daemon)

[run]
max_lines = 15000         # líneas de la herramienta que se analizan antes de ordenar
timeout_secs = 20

[strikes]
empty = 2
weak = 3

[memory]
relations_mb = 300        # tope de la memoria de archivos
recent_secs = 120         # memoria corta

[web]
language = "es"           # sin la clave, el idioma del sistema
candidates = 10           # por motor de búsqueda
timeout_secs = 5
page_bytes = 4194304
footer_tokens = 50        # lo omitido y los enlaces relacionados
top = 3                   # sin API: páginas resumidas
suggestions = 5           # sin API: enlaces en una línea
answer_tokens = 1500      # techo de la respuesta de una API inteligente
answer_top = 1            # con respuesta: páginas resumidas
answer_suggestions = 4
answer_content_tokens = 300
api_penalty_minutes = 20  # pausa de una API tras un fallo ocasional
api_quota_hours = 24      # pausa sin cupo o con la clave rechazada

[sessions]                # solo en el archivo del usuario; lo escribe el Manager
enabled = true
server = "/ruta/a/llama-server"
model = "/ruta/a/gemma-4-E4B-it-Q5_K_M.gguf"
args = ["-ngl", "99", "-ub", "256"]   # los elige la calibración
budget_mb = 500           # tope de sessions.db
max_blocks = 20           # por tanda
max_minutes = 30          # la tanda base
while_away = true         # con la PC inactiva y enchufada, sigue con más tandas

[sessions_cloud]          # solo en el archivo del usuario
enabled = true
providers = ["groq", "google"]        # en orden de uso
response_secs = 10
penalty_minutes = 60
quota_hours = 24

[ui]
language = "es"           # solo para `unicorn stats`
```

## Estadísticas (`stats/`, `unicorn-cli/src/stats_view/`)

- Módulos de `stats/`:
  - `mod.rs`: API y `apply`;
  - `project.rs`: acumulado, intentos y crudo de la búsqueda en curso;
  - `usage.rs`: `Kind` y `Usage`, la única cuenta de ahorro;
  - `measure.rs`: la anotación por hilo;
  - `fingerprint.rs`: la huella;
  - `store.rs`: el archivo.
- `run::execute_in_measured` mide cada consulta sin cambiar la salida: tiempo, archivos y fragmentos (`stats::note_page`), caracteres entregados, tipo y crudo (`stats::note_raw`) y aciertos de caché (`stats::note_cache`).
- **Crudo:** lo que habría dado la herramienta sola, con lo que ya está en memoria.
  - Salidas locales: `Found::raw_chars`, anotado una vez en `run::note_found`, que decide el tipo: `search`, `list`, `read`, o `document` si la ruta es `content::is_opaque`.
  - Web: el texto entero de la página leída, o de las páginas con extracto (`Wsm.raw_chars`), más la respuesta de la API.
  - Sin anotación (errores, descargas): `other`, con crudo = entregado.
  - Tope por llamada: `RAW_CAP_TOKENS` (25 000).
- **Una búsqueda** (consulta parecida dentro de 10 minutos) suma el crudo de su intento mayor (`Project::track_search`) y el entregado de todos sus intentos. Si hace falta reintentar, el ahorro baja. En una lectura, la huella son los archivos leídos (`stats::Sample::search_key`): pedir el resto de un archivo cortado es otro intento y no vuelve a sumar su crudo. Por eso releer un archivo cuenta como intento, y una búsqueda seguida de la lectura de un resultado son dos búsquedas.
- **Hook:** `stats::record_reduced(root, before, after)` anota `hook` con los tokens exactos.
- **Escritura:** `stats::record` bloquea `stats.lock` (`try_lock`; si está ocupado, descarta la muestra sin esperar), lee `stats.json`, suma y escribe a un temporal que renombra. Si falla, descarta esa actualización (nunca lo acumulado). Un archivo de otra `v` o con contenido que no se entiende se descarta y se empieza de cero; solo un error al leer del disco deja el archivo como está.
- **Por proyecto se guarda:**
  - consultas, ms e histograma de 16 rangos, archivos y fragmentos;
  - búsquedas e intentos, y la huella de 8 hashes de raíces (nunca texto);
  - caché e índice (`admin index` → `stats::record_index`);
  - `kinds`: llamadas, crudo y entregado por tipo. Es la única fuente de los tokens; ahorro = crudo − entregado.
- `UNICORN_STATS=0` lo desactiva.
- **Vista** (`unicorn stats` y `admin stats [--reset]`): "Tokens entregados" son los de las consultas (sin el hook). "Tokens ahorrados" da el total y una línea por tipo con llamadas. Secciones a la izquierda y links de donación; a la derecha, la mascota en medios bloques de 24 bits con una frase al azar del idioma de `[ui]`. Nunca corta texto: si no entra va arriba, y con menos de 30 columnas no se muestra. Anima ~2,5 s si entra en la pantalla. Con salida redirigida o `NO_COLOR`: texto plano.

## Tests

`UNICORN_HOME` (oculta) redirige `~/.unicorn`; ningún test toca el estado real.
