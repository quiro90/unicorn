# 06 Ranking: words, weight y fallas contra grep

**Estado:** done (falta la medición con agentes del paso 08).

**Resultado:** los dos comodines funcionan en todos los comandos, y el ranking corrige las fallas que hoy dejan a Unicorn detrás de grep en un repo desconocido.

## Contrato

### `--words "…"` y `--weight "…"`

- Se aceptan **en cualquier comando de la lista** (búsqueda, archivos, lectura, PowerShell y `web`), normalmente al final.
- **No distinguen mayúsculas ni acentos.** Se normalizan como el tokenizador: minúsculas, sin acentos (`busqueda` = `búsqueda`), identificadores partidos (`pageBytes`, `page_bytes` → page, bytes). El patrón de la herramienta, en cambio, sigue su propia regla.
- **`--words`:** palabras clave separadas por espacios, todas con el mismo peso. Unicorn suma sinónimos (`expand.rs`) y las usa para ordenar.
  - Solo, sin patrón: `unicorn rg --words "page bytes default"`. Como la herramienta real necesita un patrón, Unicorn lo arma con las palabras y sus sinónimos (`-i -e page -e bytes -e default -e size…`), ejecuta y rankea.
  - Con un patrón: el patrón encuentra las líneas (lo ejecuta la herramienta) y las palabras las ordenan.
- **`--weight`:** más peso, sin excluir nada.
  - Si el término tiene `/` o caracteres de glob (`*`, `?`), es una **zona** (`src/`, `*.rs`).
  - Si no, es una **palabra** (`decode`).
  - `--weight "src/ decode"` pesa las dos.
- Ninguno de los dos filtra: para filtrar están `-g`, `--include`, `-t`.

### Código antes que docs

- Es **código** lo que Unicorn sabe parsear (lenguajes con tree-sitter) y las configuraciones (TOML, JSON, YAML…); es **texto** todo lo demás. No hace falta listar tipos de documento.
- Si el patrón es un regex o tiene un identificador (`snake_case`, `CamelCase`, `::`, `(`), el código va primero. Con palabras sueltas no se toca. **Reordena, nunca excluye.**

### Fallas contra grep (repo desconocido)

- **Constantes del encabezado como símbolos:** cada `const`/`static`/`#define` de nivel superior es su propio fragmento, con nombre y comentario de documentación. Así entra al campo de nombre de BM25F, recibe el bono de definición y aplica la regla de constantes nombradas con las palabras de la consulta (u02, u03, u04, u05, u09).
- **Tokens con números enteros:** `bm25` y `k1` no se parten en letras y números. Si un identificador compuesto no existe (`bm25_k1`), se buscan sus partes (`bm25`, `k1`).
- **Proximidad:** un bono chico cuando los términos aparecen juntos en el código o en un comentario pegado a una declaración. No en la prosa, para no subir las docs.

## Tareas

- [x] `--words` y `--weight` comunes a todos los frentes, con la normalización (también acentos).
- [x] Clasificación código/texto y reorden por tipo de consulta.
- [x] Constantes del encabezado como símbolos (en el indexador y en la búsqueda directa).
- [x] Tokens alfanuméricos y partes de identificadores compuestos.
- [x] Proximidad, con su propio interruptor para medirla sola (`admin eval --no-proximity`).
- [x] Tests en el fixture y medición sin agentes de cada cambio (que ninguno empeore el primer acierto).

## Medido (sin agentes)

`admin eval --no-index` (primer acierto en el top 3) y `bench/volume.py --blind` (consultas sin sesgo, repo desconocido). Partida: sin grafo, llama 40/62 (MRR 0.591), unicorn 16/27; ciegas `rg` 4/9 y `--words` solo 0/9 (grep 2/9).

| Cambio | llama.cpp | unicorn | ciegas `rg` / `rg --words` / `--words` |
|---|---|---|---|
| Constantes de nivel superior como fragmentos (nombre, doc, bono de definición; cuenta la línea de la constante, su nombre partido o su comentario, no una vecina del bloque). Una línea de `rg` se asigna al fragmento con nombre antes que al encabezado anónimo | 40/62 (6 consultas ya fuera del top 3 bajan 1 puesto) | 16/27 (u04 33→13) | 5/9 · 5/9 · — |
| `--words` sin patrón: `-i -e palabra…` + sinónimos (palabras de 3+ letras o con dígitos; un posicional que existe es ruta, no patrón) | = | = | 5/9 · 5/9 · **4/9** |
| Letras y números juntos en los tokens (`bm25`, `k1`; `bm25_k1` → bm25, k1). Esquema del índice 5 | **43/62** (MRR 0.611) | **17/27** | = |
| Proximidad: +0.05 × fracción de términos juntos en 2 líneas de código o comentario pegado; solo archivos de código | 43/62 (MRR **0.622**) | **18/27** | = |

Las ciegas que fallan no se pueden alcanzar con su patrón: en u04, u07 y u08 la línea de la respuesta no coincide con el `rg` que escribió el modelo (u08 busca en `crates/` y la respuesta está en `installer/`); u02 queda 9.º con una consulta muy amplia (`ttl|expire|cache`, 171 líneas). La latencia no cambia: con la máquina igual de cargada, la referencia 0.1.3 tarda 5.3 s por consulta de llama y la nueva 4.5 s.

## Aceptación

- Repo desconocido, con las consultas sin sesgo del paso 00: primer acierto mejor que la línea base y más cerca de grep.
- llama.cpp: no peor que la línea base.
