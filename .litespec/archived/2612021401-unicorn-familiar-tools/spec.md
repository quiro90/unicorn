# unicorn-familiar-tools

**Estado:** done (definido 2026-12-01, cerrado 2026-12-02). Versión de salida: **0.2.1**.

## Reglas para quien implemente (leer antes de empezar)

> **Sin retrocompatibilidad.** Unicorn todavía no está integrado en ningún lado: todo se aplica **de cero**.
> - Nada de capas de compatibilidad, adaptadores, alias, flags ocultos, migraciones de configuración ni código legacy.
> - Nada de código para limpiar versiones anteriores (por ejemplo, "eliminar instalaciones de Qwen anteriores" o "leer `sources.toml` si existe").
> - Lo que se va, **se borra** (código, tests, docs). Lo que cambia, **se reescribe**.
> - El instalador ya funciona: solo se adapta a la superficie nueva (Qwen y potion siguen como motores opcionales).
>
> **La superficie es `unicorn <comando que la IA ya conoce> [--words "…"] [--weight "…"]`.** Unicorn ejecuta la herramienta real y solo cambia qué devuelve. No se agregan flags ni comandos propios fuera de los de este spec.

## Objetivo

Que Unicorn se use **igual que las herramientas que la IA ya conoce** (`rg`, `grep`, `find`, `cat`, `head`, `tail`, `sed`, y en Windows `Get-ChildItem`, `Select-String`, `Get-Content`), con su misma sintaxis, y que la diferencia esté solo en **qué devuelve**: ordenado por relevancia, recortado a un gasto normal, con lo importante primero y señales para cortar a tiempo. Es "un `rg` con proteína".

**Cómo funciona: Unicorn no simula las herramientas, las ejecuta.**

1. La IA escribe `unicorn <comando de siempre> [--words "…"] [--weight "…"]`, por ejemplo `unicorn rg -i decode src/ --words "batch"`.
2. Unicorn reconoce el comando en su lista, **saca sus palabras reservadas** (`--words`, `--weight`) y **ejecuta la herramienta real** con el resto, tal cual lo escribió la IA. La IA conoce la herramienta mejor que Unicorn: si se equivoca, se equivocaría igual ejecutándola sola, y el error de la herramienta le llega como siempre.
3. Unicorn **lee la salida** y, sobre esos resultados (no sobre todo el directorio), hace lo de hoy: entiende qué busca la IA, rankea, descarta o avisa lo inútil, agrega el fragmento o la definición a los primeros y sugiere cómo seguir.
4. Devuelve la **salida de 2 niveles**: lo mejor con contenido hasta un tope; el resto en el formato de la herramienta; una línea final con lo que quedó afuera.

La herramienta real genera los candidatos; Unicorn pone el orden y el contexto. Si la herramienta no está instalada (en Windows no hay `grep` y `rg` no viene de fábrica), Unicorn usa su motor interno, transparente para la IA.

Se suman dos comodines propios y nada más:
- `--words "…"`: las palabras clave de lo que se busca; Unicorn suma sinónimos y ordena con ellas.
- `--weight "…"`: más peso a palabras o carpetas esperadas, sin excluir el resto.
- Son palabras reservadas: se sacan antes de ejecutar. Ninguna herramienta de la lista tiene flags con esos nombres, así que no hacen falta alias (se descartó `--uwords`/`--uweight`).

Todo lo demás (topes, candidatos, strikes) lo decide Unicorn por dentro, con la configuración en `unicorn.toml`. La IA no lo toca.

La ventaja: la IA muchas veces sabe qué busca y llega en 2 a 4 iteraciones. Con Unicorn, la primera ya le ahorra búsquedas y lecturas, y la segunda posiblemente le dé la respuesta.

Es un cambio radical de la cara de Unicorn. El motor de búsqueda y ranking, y el lector web, se reutilizan; no hay que programar la simulación de cada herramienta.

## Por qué (datos del bench, 2026-12-01)

- **Los agentes usan lo que conocen de `rg`** y casi nada de lo propio de Unicorn. En 1.821 llamadas de todas las corridas: `--regex` 442, `--path` 321, `--include` 275, `--exclude` 115; en cambio `--prefer` 2, `--near` 0, `--not` 0, `--must` 17, `--kind` 31, `--offset` 3. `search --help` muestra 37 opciones.
- **Lo que manda la IA ya dice qué busca:** de 846 búsquedas, 43 % son regex y 31 % llevan un identificador. Los agentes agregan `--exclude *.md` a mano una y otra vez.
- **La memoria de "misma búsqueda"** casi no se usa: la IA cambia palabras en vez de repetir.
- **Web:** `read <url>` devuelve ~6.000 caracteres aunque lleve `--query` (corta por sección y el tope por defecto es 6.000). WebFetch devuelve ~600, porque un modelo chico (Haiku) lee la página y responde. Unicorn web costó $0,169 contra $0,092 de native en las 3 preguntas, con el mismo acierto. Además, el agente gasta una llamada en `unicorn sources` antes de leer.
- **Contra grep en un repo desconocido** (56 % contra 72 %): las constantes del inicio del archivo quedan dentro de un fragmento "(header)" sin nombre; `bm25_k1` se parte en `bm` + `25` y se pierde `k1`; las docs les ganan a preguntas de código. Parte de la ventaja de grep es sesgo: sus patrones los escribió alguien que conocía el repo.

Detalle en [bench-dev/first-hit](../../docs/bench-dev/first-hit.md) y en el índice (puntos 11 y 12).

## Acuerdo (usuario, 2026-12-01)

- "Que se respeten cosas que usa la IA con su sintaxis tal cual, nosotros hacemos la diferencia al leer y devolver información, no en cómo interactúa."
- "Si sed, grep, rg, cat, head, tail ya andan bien y la IA los conoce, va por ahí… nosotros sumamos solo en cómo pesamos."
- Opciones raras **afuera**, no ocultas: "si la IA hace un `--help` le clavaste igual 300 comandos ocultos".
- Sumar todas las herramientas (`rg`, `grep`, `find`, `cat`, `head`, `tail`, `sed`, `web`) y las de PowerShell (`Get-ChildItem`, `Select-String`, `Get-Content`), que la IA usa en Windows.
- **Ejecutar la herramienta real** en lugar de simularla: "no tener que programar la simulación de cada herramienta… leer un output, revisar y reconocer comandos". `--words`/`--weight` son palabras reservadas de Unicorn que se sacan antes de ejecutar.
- El análisis se hace **sobre lo que devolvió la herramienta** (puede incluir algún archivo vecino), con cuidado del volumen: una salida puede tener miles de líneas.
- Si la herramienta no existe, el motor interno la reemplaza.
- `--words` y `--weight` **no distinguen mayúsculas** (y tampoco acentos); el patrón sigue la regla de su herramienta.
- Salida en **2 niveles**: lo más relevante con contenido hasta ~800 tokens; el resto como líneas tipo `rg` hasta ~1.000–1.100 tokens en total. Rutas relativas. Sin marcas de relevancia por línea: el orden es la relevancia.
- Topes, candidatos y strikes en un archivo de configuración.
- Strikes: **2 vacíos**, **3 débiles** (antes 4), con un consejo corto en cada débil.
- La memoria de búsquedas **se saca**.
- Primero **limpiar** el código viejo, dejando el motor útil.
- **Sin retrocompatibilidad** (usuario, 2026-12-01): Unicorn todavía no está integrado en ningún lado. Todo se aplica de cero: nada de capas de compatibilidad, adaptadores, alias, migraciones ni código legacy (por ejemplo, nada de "leer `sources.toml` si existe" ni "eliminar instalaciones de Qwen anteriores"). Lo que se va, se borra; lo que cambia, se reescribe. El instalador ya funciona: solo se adapta a la superficie nueva. **Qwen se mantiene** como motor opcional junto a potion (usuario, 2026-12-01: máquinas potentes lo mueven sin problema).
- Decisiones de la charla (preguntas del 2026-12-01):
  - `index`, `status` y `eval` se agrupan en `unicorn admin`; `map` se saca; `unicorn mcp` queda para el cliente.
  - El MCP expone **una sola herramienta** `unicorn` que recibe la línea de comando.
  - Se saca **MCP como fuente** (`mcp:<servidor>:<id>`).
  - Configuración en **`unicorn.toml`** (usuario y proyecto), que reemplaza a `sources.toml`.

## Superficie final

| Comando | Qué ejecuta | Lo que suma Unicorn sobre la salida |
|---|---|---|
| `unicorn rg …` · `unicorn grep …` · `unicorn Select-String …` | La herramienta real, con todos sus flags (respaldo: motor interno) | Orden por relevancia, definición primero, código antes que docs, fragmento a los primeros, 2 niveles |
| `unicorn find …` · `unicorn Get-ChildItem …` · `unicorn ls …` | La herramienta real | Con `--words`/`--weight`, orden por relevancia del nombre y la ruta; tope y conteo de lo que quedó afuera |
| `unicorn cat/head/tail/sed -n …` · `unicorn Get-Content …` | La herramienta real | Tope; con `--words`, solo las partes que responden. Atajos propios: `ARCHIVO:A-B`, `ARCHIVO#nombre` |
| `unicorn web "consulta"` · `web FUENTE "consulta"` · `web URL ["pregunta"]` | El lector web de Unicorn (no hay herramienta real). Se ofrece como competencia de WebFetch/WebSearch | Fuente automática, extractos sin LLM, búsqueda que ya trae masticadas las mejores páginas |
| `unicorn curl …` · `unicorn Invoke-WebRequest …` · `unicorn iwr …` | No se ejecutan: captura aparte que pasa la URL al proceso de `web URL` (solo GET) | Lo mismo que `web URL` |
| `--words "…"` · `--weight "…"` | Se sacan antes de ejecutar | Palabras clave con sinónimos; peso a palabras o carpetas. Sin mayúsculas ni acentos |
| `unicorn admin index\|status\|eval` · `unicorn mcp` | Mantenimiento | No están en la skill |

## Fuera de alcance

- Un LLM dentro de Unicorn (local o en la nube) para resumir. Se usa extracción con algoritmos (y potion si está). Delegar a un subagente ligero queda como idea futura.
- `sed` con edición (`-i`, `s///`): Unicorn es de solo lectura.
- Vectores nuevos (`unicorn-semantic-recall`).

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Línea base](00-linea-base.md) | none | done |
| [01 Limpieza](01-limpieza.md) | 00 | done |
| [02 Análisis de salida y formato de 2 niveles](02-motor-salida.md) | 01 | done |
| [03 Ejecutar la herramienta real: búsqueda y archivos](03-rg-grep-find.md) | 02 | done |
| [04 Ejecutar la herramienta real: lectura](04-lectura.md) | 03 | done |
| [05 web](05-web.md) | 02 | done |
| [06 Ranking: words, weight y fallas contra grep](06-ranking.md) | 03 | done |
| [07 Skill, MCP, instalador y docs](07-skill-mcp.md) | 03, 04, 05, 06 | done |
| [08 Medición](08-medicion.md) | 07 | done |

## Verificación global

- Cada comando de la lista ejecuta la herramienta real con los argumentos de la IA (sin las palabras reservadas), sin pasar por una shell, y solo comandos de lectura. Si la herramienta no está, responde el motor interno.
- Primer acierto sin agentes, en llama.cpp y en el repo desconocido, **no peor que la línea base** y, en el repo desconocido, más cerca de grep con consultas sin sesgo.
- Salida dentro de los topes de `unicorn.toml` (por defecto ~1.100 tokens en total).
- Web: w01–w03 con el mismo acierto y menos costo que hoy; idealmente no más caro que native.
- Skill y MCP describen exactamente la superficie final, en pocas líneas.
- fmt, clippy (también `--no-default-features`), `cargo test --workspace` y `go test` del instalador, en verde.

## Cierre (2026-12-02)

- **Superado después por [unicorn-salida-por-etapas](../2612021402-unicorn-salida-por-etapas/spec.md):** "solo lectura" y la captura de curl/iwr sin ejecutar (ahora lo que no es lectura pasa tal cual a la herramienta real, salvo `tail -f`), y la salida en 2 niveles con `STATUS:` (ahora etapas). Este spec queda como historia; lo vigente está en `.litespec/docs/`.
- **Verificación:** fmt, clippy `-D warnings` con y sin `--no-default-features`, `cargo test --workspace` (también `--no-default-features`), `go vet` y `go test` del instalador en verde (corrida final junto con `unicorn-salida-por-etapas`). Primer acierto sin agentes no peor que la línea base: llama.cpp 44/58, repo desconocido 12/18, consultas ciegas 5/9 y 5/9 (detalle en [bench-dev/v0.2.1.md](../../docs/bench-dev/v0.2.1.md)). Salida dentro de los topes.
- **Excluido** (usuario, 2026-12-02: "en spec no queden pruebas pendientes de benchmark porque debo ajustar y hacerlas de 0 con la nueva versión... si no queda nada pendiente archivamos"): corridas con agentes del paso 08 y la meta web (w01–w03 con menos costo). No se midieron; van al bench nuevo.
- **Docs:** `cli.md`, `busqueda.md`, `fuentes.md`, `semantica.md`, `instalador.md`, `index.md` (punto 13), `bench-dev/v0.2.1.md`, README.
- **Archivo:** autorizado por el usuario el 2026-12-02 ("si no queda nada pendiente archivamos").
