# 06 Ranking: words, weight y fallas contra grep

**Estado:** pending.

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

- [ ] `--words` y `--weight` comunes a todos los frentes, con la normalización (también acentos).
- [ ] Clasificación código/texto y reorden por tipo de consulta.
- [ ] Constantes del encabezado como símbolos (en el indexador y en la búsqueda directa).
- [ ] Tokens alfanuméricos y partes de identificadores compuestos.
- [ ] Proximidad, con su propio interruptor para medirla sola.
- [ ] Tests en el fixture y medición sin agentes de cada cambio (que ninguno empeore el primer acierto).

## Aceptación

- Repo desconocido, con las consultas sin sesgo del paso 00: primer acierto mejor que la línea base y más cerca de grep.
- llama.cpp: no peor que la línea base.
