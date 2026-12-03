# 04 `unicorn admin stats`

**Estado:** done (2026-12-02).

**Resultado:** las stats se ven en una ventana prolija (secciones con título y métrica, y la mascota a la derecha), por proyecto o globales, y se pueden reiniciar.

## Contrato

- `unicorn admin stats [PATH]`: el proyecto de `PATH` (por defecto, el actual).
- `--all`: total global y una línea por proyecto (consultas, último uso).
- `--reset`: borra el proyecto; con `--all`, todo `stats.json`. Sin confirmación interactiva (corre sin terminal); lo dice en la salida.
- Formato: el de "Vista con mascota" (abajo) y el boceto del spec; sin dependencias nuevas, color solo si la salida es una terminal. Números con `k`/`M`. Los tokens evitados siempre con la palabra "estimado" y qué se estima.
- Sin datos: una línea ("sin estadísticas todavía").

### Vista con mascota (acordado con el usuario, 2026-12-02)

- **Disposición:** cabecera (🦄 Unicorn en negrita y verde agua, alcance, desde cuándo y una descripción breve). Debajo, columna izquierda con cada sección como título en color/negrita y su métrica en la línea siguiente, sin línea en blanco entre título y métrica, y con un espacio discreto entre secciones. Columna derecha: el unicornio en pixel art, centrado en vertical respecto de las secciones, y debajo una frase easter egg de 2 líneas alineada con la última sección.
- **Nunca se corta texto:** el ancho de la columna izquierda es el de su línea más larga. El unicornio va a la derecha solo si entra (izquierda + separación + 30 columnas ≤ ancho de la terminal). Si no entra, va arriba como cabecera si hay 30 columnas; si tampoco, se omite. La frase sigue al unicornio.
- **Pixel art:** medio bloque `▀` (letra = píxel de arriba, fondo = píxel de abajo) en truecolor. Guardado en el binario como paleta + índices (<1 KB, sin librerías de imágenes). Grilla sacada del dibujo del usuario: `assets/unicorn.pet.png` (1312×1199, RGBA, ~1 MB). No es un original píxel a píxel: los píxeles miden entre ~26 y ~35 px y los bordes están suavizados (~37 000 colores). La conversión se hace una vez: muestrear el centro de cada celda en una grilla de ~30×28, reducir a una paleta de ~10–12 colores (los del dibujo: crema, sombra, rosa, violeta, celeste, verde agua, amarillo, naranja, marrón, negro) y revisar a ojo los bordes. Resultado ~30 columnas × 14 líneas; el binario lleva solo la grilla, no el PNG.
- **Animación corta:** unos 2–3 s redibujando en el lugar (cursor hacia arriba): un par de "respiraciones" (cuerpo 1 píxel más compacto) y un pestañeo (ojos al color de la cara). Después queda el último cuadro y el comando termina. Sin esperar teclas.
- **Solo en terminal:** colores, mascota y animación solo si la salida es una terminal con color (sin `NO_COLOR`). Sin truecolor, o con la salida redirigida (IA, archivo, pipe), texto plano sin mascota.
- **Donaciones:** al final de la columna izquierda, después de la última sección y una línea en blanco, siempre estas 2 líneas, tal cual (también en texto plano):
  - `☕ https://cafecito.app/juanquiroga`
  - `💌 https://www.paypal.com/ncp/payment/PJXDUSBHSE8DE`
- **Frase easter egg:** las 13 frases de abajo, **solo en el idioma de la vista** (nunca las dos versiones juntas); se elige una al azar en cada ejecución (semilla con la hora, sin crate de azar). Se parte en líneas por palabras al ancho de la columna derecha (sin cortar palabras), así que pueden ser 2 a 4 líneas; el texto es el del usuario, sin cambios.
- **Idioma de esta vista:** solo `admin stats` (títulos y frase). La skill, el MCP y la salida para la IA siguen en inglés. Se lee de `[ui] language = "es" | "en"` en `~/.unicorn/unicorn.toml`, que escribe el instalador con el idioma elegido. Sin la clave: inglés (sin mirar el idioma del sistema: no hay compatibilidad hacia atrás, el instalador siempre la escribe); otro valor que no sea `es` o `en` es un error de configuración. Como `config.rs` rechaza claves desconocidas (`deny_unknown_fields`), el binario tiene que aceptar `[ui]` en la misma versión en que el instalador la escribe.

### Frases (dictadas por el usuario, 2026-12-02)

| # | Español | English |
|---|---|---|
| 01 | Vivo para ahorrar tus tokens. Mi creador vive gastándolos. ¡Ayudalo! | I live to save your tokens. My creator lives to spend them. Help him out! |
| 02 | ¡Hermoso día! Qué lindo es recibir ayuda, ¿no? Mi creador piensa lo mismo. | Beautiful day! Isn't it nice to get some help? My creator thinks so too. |
| 03 | Yo te doy un poquito de magia. Dale a mi creador un poquito de esperanza. | I give you a little magic. Give my creator a little hope. |
| 04 | Yo me alimento de los tokens que te ahorro. Mi creador vive de la esperanza de que alguien le done un dólar. | I feed on the tokens I save you. My creator lives on the hope that someone will donate a dollar. |
| 05 | ¿Sabías que, para ahorrar los tokens de tu agente, mi creador tuvo que gastar los de otro? Irónico, ¿no? | Did you know my creator had to spend another agent's tokens to save yours? Ironic, isn't it? |
| 06 | ¡Mi creador me hizo con mucho cariño para ayudarte! ¡Una donación también es una forma de devolver ese cariño! | My creator made me with lots of love to help you! A donation is a little way to give that love back! |
| 07 | No puedo decirte exactamente cuántos tokens te ahorro, pero sé que con pocos dólares podés ayudar mucho a mi creador. | I can't tell you exactly how many tokens I save you, but I know a few dollars could really help my creator. |
| 08 | ¡Mi creador me enseñó a ser eficiente! Ahora estoy intentando enseñarle a él. | My creator taught me how to be efficient! Now I'm trying to teach him. |
| 09 | Mi creador lleva horas enseñándome a ahorrar tokens. Creo que no entiende cómo funciona el ahorro. | My creator has spent hours teaching me how to save tokens. I don't think he understands how saving works. |
| 10 | Mi creador dice que soy un proyecto de código abierto. Creo que su billetera también. | My creator says I'm an open-source project. I think his wallet is open too. |
| 11 | Hoy aprendí a ahorrar todavía más tokens. Mi creador tuvo que comprar más tokens. ¡Estoy muy orgulloso de él! | Today I learned how to save even more tokens. My creator had to buy more tokens. I'm so proud of him! |
| 12 | Mi creador dice que el tiempo es dinero. Lleva meses trabajando en mí. No entiendo dónde está el dinero. | My creator says time is money. He's been working on me for months. I don't understand where the money is. |
| 13 | Mi creador dice que la felicidad no se compra con dinero.⏎Creo que está intentando justificar algo. | My creator says money can't buy happiness.⏎I think he's trying to justify something. |

`⏎` = salto de línea pedido por el usuario: la frase 13 empieza la segunda oración en una línea nueva (y cada parte se ajusta por palabras si no entra).

## Tareas

- [x] Subcomando en `unicorn-cli/src/admin.rs`.
- [x] Render (promedios, p95 desde el histograma, intentos, caché, índice).
- [x] Vista con mascota: disposición en dos columnas, pixel art en medio bloque, animación corta, frase al azar.
- [x] `[ui] language` en `config.rs` y escrito por el instalador (`installer/unicorn_toml.go`).
- [x] Frases del usuario (tabla de arriba) en el binario, por idioma, con ajuste de línea por palabras.
- [x] Tests: render con datos fijos; `--reset` de un proyecto deja los demás; sin archivo → mensaje; con anchos 60/80/120 ninguna línea de texto se corta y la mascota se mueve u omite; salida redirigida sin códigos de escape; sale una sola frase y en un solo idioma; las 2 líneas de donación al final.

## Aceptación

- `unicorn admin stats` después de unas consultas muestra números coherentes.
- `cargo test -p unicorn-cli` en verde.

## Hecho

- `crates/unicorn-cli/src/stats_view/` (partido en módulos por [unicorn-stats-calidad](../2612030024-unicorn-stats-calidad/spec.md), sin cambiar la salida): `mod.rs` (`StatsArgs`, `run`, `show`), `sections.rs` (tabla `SECTIONS`), `layout.rs`, `pet.rs` (sprite y `ANIMATION`), `term.rs` (código de Windows y Unix) y `text.rs` (idioma, números, frases, links). `StatsArgs` (`PATH`, `--all`, `--reset`), secciones en es/en (coma decimal en español, `k`/`M`, `p95 ≤ X`), disposición en dos columnas que nunca corta texto (el ancho izquierdo cuenta solo las filas que comparten línea con la mascota; los links pueden ser más largos), mascota arriba si no entra y oculta con menos de 30 columnas.
- Mascota: `assets/unicorn.pet.png` llevado a **28×26** píxeles (13 líneas; la grilla del dibujo no es uniforme, así que se muestreó y se limpió), 17 colores; cuadros quieto, respiración (el cuerpo baja 1 píxel sobre las patas) y pestañeo; animación ~2,5 s con `ESC[nF` y termina. Solo si la ventana entra en la pantalla.
- Terminal: tamaño con `GetConsoleScreenBufferInfo` (Windows, `windows-sys`) o `TIOCGWINSZ` (Unix, `libc`), secuencias VT con `anstyle-query`; las tres ya estaban en `Cargo.lock`. Color con `NO_COLOR`/`TERM=dumb` desactivado; 24 bits en Windows con VT, `COLORTERM`, `WT_SESSION`, `TERM_PROGRAM` o `TERM` conocidos. Salida redirigida: texto plano sin mascota ni frase, con los links.
- `[ui] language` en `config.rs` (`es` o `en`, validado; sin clave, inglés). El instalador lo escribe siempre en `unicorn.toml`; ese archivo va al registro solo con Brave, como antes (se borra con `<home>`).
- Tests: `stats_view::{tests, pet::tests, text::tests}` (texto exacto de la vista plana en los dos idiomas, caché sin uso, índice en singular, lista de `--all`, anchos 20/60/80/120 con los links siempre al final, salida plana, cuadros, frases y números), `tests/cli.rs` (`admin stats`, `--all` y `--reset`) y `installer` `TestWithoutBraveOnlyTheLanguageIsWritten`. Probado a mano en Windows Terminal con datos de ejemplo.
