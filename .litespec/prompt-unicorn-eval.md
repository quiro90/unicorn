# Prompt: nuevo cambio LiteSpec `unicorn-context-eval` (medir y mejorar el contexto que entrega Unicorn)

Usá el flujo LiteSpec del repo (`litespec-explore` → `litespec-propose` → `litespec-apply`) para un cambio nuevo llamado `unicorn-context-eval`. Respondé en español.

**Autorizaciones:**
- Ya autorizo la línea base y las mediciones.
- Los cambios en el funcionamiento de Unicorn se implementan recién después de que te confirme Explore y autorice Apply.

## Estado actual (leer primero)

- `.litespec/docs/index.md` y las notas que hagan falta: `cli.md`, `busqueda.md`, `fuentes.md`, `semantica.md`, `instalador.md` y `benchmarks.md`.
- Último cambio: [unicorn-sources](archived/2611291412-unicorn-sources/spec.md), archivado el 2026-11-29. Sumó fuentes web y MCP, `read`, keys seguras y Brave.
- **Git:** `main` tiene el release `v0.1.0` publicado como punto de restauración, con el CI en verde en las 6 plataformas (windows-arm64 compila llama.cpp con clang-cl). Si después del cambio quiere publicar, va a rehacer `v0.1.0` o sacar `v0.1.1`. No hagas commit ni push.
- Mediciones previas: `bench/BENCHMARKS.md` (formato a seguir), `bench/prompt-agente.md` (protocolo de agente ya usado) y `unicorn eval --queries <json>`, que calcula Recall, Precision, MRR y nDCG con un archivo de consultas (ver `bench/fixtures-basic.json`). Reutilizalos antes de inventar herramientas nuevas.
- Código relevante para las hipótesis: `crates/unicorn-core/src/context.rs` (presupuesto, recorte, `truncated`, `schema`, `show_sig`), `render.rs` (formato compact y `COVERAGE`), `chunk.rs` (ventanas y secciones) y `crates/unicorn-cli/src/mcp.rs` (descripciones de las herramientas, `SEARCH_GUIDE`).

## Objetivo

Que un agente pueda responder correctamente, con evidencia concreta del repo, al menor costo total razonable.
- Se evalúa la tarea completa: desde la pregunta inicial hasta una respuesta verificable.
- Un primer resultado de 700 tokens puede ser mejor que uno de 300 si evita dos lecturas y muestra el dato decisivo. También puede ser peor si agrega texto que distrae.

## Hipótesis de partida

Podés descartar cualquiera, detectar que ya está resuelta o priorizar otra causa si la línea base lo muestra.

1. **Recorte.** Cuando un fragmento no cabe, el recorte puede favorecer el principio del cuerpo y dejar afuera la condición, el valor o la llamada que explica el comportamiento.
   - Probá si conservar la firma más un pasaje breve de líneas originales (las que tienen los términos de la consulta) mejora la respuesta.
   - Revisá primero lo que Unicorn ya hace: `detail`, esquema de contenedores, ventanas.
   - Conservá los números de línea y marcá cualquier discontinuidad entre extractos.
2. **Descripción de la herramienta.** Un modelo que no conoce el vocabulario del repo podría pedir mejor evidencia si la descripción le enseña, con ejemplos breves, a distinguir "dónde se define", "cómo funciona hoy" y "qué se diseñó".
   - Probá primero el cambio más barato: el texto de `SEARCH_GUIDE` y de la skill.
   - Agregá un parámetro de intención solo si hay una dificultad medible que los ejemplos no resuelven.
   - Contabilizá los tokens que suma la descripción al contexto del agente.
3. **COVERAGE.** Puede marcar un término como cubierto aunque la evidencia solo esté en una ref sin contenido o en la parte recortada.
   - Comprobalo.
   - Evaluá si distinguir "visible" de "solo en una referencia" ayuda al agente a decidir si ya puede responder, y cuánto cuesta mostrarlo en cada resultado.
4. **Estimación de tokens.** El presupuesto usa caracteres/4 (`estimate_tokens`, ver `cli.md`), que en código puede quedarse corto (~3 caracteres por token).
   - Con los tokens que mide el proveedor en la línea base, calculá la desviación real por pregunta, separando código y texto.
   - Si supera ~15 %, probá la corrección más barata (otro factor, o uno distinto para código y texto) antes que un tokenizer real, y medí si cambia lo que se entrega.

## Corpus y preguntas

- **Corpus:** `../pixan_art`, si tiene recorridos adecuados (si no, otro repo de la carpeta padre; nunca `puchiapp`, que es privado).
- **Solo lectura:** el corpus no se toca. Nada de índices, cachés, config ni cambios de git en él. Si Unicorn necesita escribir, usá una copia temporal fuera del repo, o bien `--no-index`, `UNICORN_INDEX_DIR` y `UNICORN_HOME` apuntando a una carpeta temporal. Registrá el commit o la fecha del corpus medido.
- **Privacidad:**
  - el código del corpus no va a material publicable;
  - los artefactos con fragmentos del corpus van en `bench/*.local.*` (ya está en `.gitignore`);
  - en `BENCHMARKS.md` y en el LiteSpec quedan solo métricas, descripciones y ejemplos anonimizados o muy breves.
- **Preguntas:** entre 10 y 15 que haría alguien trabajando en ese proyecto. Tienen que incluir:
  - una definición exacta;
  - preguntas en lenguaje natural sin conocer el identificador;
  - una regla con un valor o una condición precisa;
  - un flujo entre archivos;
  - un caso donde se confunda documentación con implementación vigente;
  - al menos un caso donde la evidencia sea insuficiente y el agente deba reconocerlo.
- **Respuestas de referencia:** antes de ajustar Unicorn, fijá para cada pregunta qué hechos hacen correcta la respuesta y qué líneas los sostienen.
  - Si la respuesta encuentra el archivo correcto pero omite la condición decisiva, es **parcial**.
  - Reservá 3 o 4 preguntas para la evaluación final y mantené las respuestas de referencia fuera del contexto del agente evaluado.

## Primera entrega: línea base (antes de editar Unicorn)

Ejecutá Unicorn tal como está, con motor léxico y en un estado fijo:
- el mismo corpus;
- `--no-index` o un índice fijo en una carpeta temporal;
- el presupuesto por defecto;
- `--fresh` o sesiones aisladas, para que la memoria de búsqueda no favorezca a nadie.

Registrá por pregunta:
- si la primera respuesta de Unicorn ya trae evidencia visible suficiente;
- si la respuesta final del agente es correcta, parcial, incorrecta o reconoce justificadamente que falta evidencia;
- los tokens de la primera entrega y los acumulados (resultados más lecturas posteriores);
- la cantidad de búsquedas y lecturas hasta responder, y la latencia;
- en los fallos, qué dato faltó, dónde estaba y qué recibió el agente en cambio.

Distinguí los tokens que mide el proveedor de las estimaciones de Unicorn (caracteres/4). Si solo medís el texto que devuelven las herramientas, llamalo así. Incluí 2 o 3 ejemplos breves de salidas reales; si tienen código del corpus, van en el archivo `.local`.

**Mostrame la línea base y esperá mi OK antes de implementar variantes.**

## Experimentos

**A. Calidad del extracto (reproducible, sin agente).**
- Misma consulta, mismos candidatos en el mismo orden y mismo presupuesto. Solo cambia qué líneas se entregan.
- Así se ve si Unicorn ya había encontrado la respuesta y la perdía al mostrarla.
- Medilo con `unicorn eval` o con un script en `bench/` que compruebe si las líneas decisivas aparecen visibles en la salida.

**B. Costo de resolver la tarea (con agente autónomo).**
- El agente recibe la pregunta del usuario y decide cómo buscar y cuándo leer más.
- Compará la versión original con la variante:
  - en sesiones limpias;
  - con el mismo modelo, el mismo prompt y las mismas herramientas (solo el MCP de Unicorn y lectura de archivos);
  - sin fuentes web ni MCP externos.
- Modelo: preferí uno chico. Opciones: un subagente Haiku lanzado con la herramienta Agent, que reporta su uso de tokens, u opencode con un modelo pequeño, como sugiere `index.md`. Si no hay un agente independiente o métricas del proveedor, hacé solo la parte A y decí qué queda sin validar.
- Nunca presentes una secuencia guiada con conocimiento de la respuesta como si fuera comportamiento autónomo.

**Reglas:**
- Una mejora por vez, medida contra la línea base antes de combinar.
- Compará por pregunta, además de los totales.
- Revisá especialmente:
  - si un extracto más corto pierde una excepción;
  - si uno más largo evita una segunda llamada;
  - si el agente responde con confianza habiendo visto solo una ref.
- Repetí (2 o 3 corridas) solo los casos donde la variación del agente pueda cambiar la conclusión.
- **Costo de la evaluación:** como máximo 2 o 3 variantes en B. Antes de corridas largas, de más de 1 minuto o con muchas llamadas a modelos, avisame cuántas son y pedime OK.

## Entrega final (en el LiteSpec)

- El protocolo reproducible, la línea base, las variantes evaluadas y los resultados por tarea.
- Una conclusión por hipótesis.
- Al menos un ejemplo antes/después con la evidencia que ganó o perdió el agente.
- Qué cambio conservarías, cuál descartarías y qué queda inconcluso.
- Si una variante baja tokens pero empeora la corrección, el intercambio explícito.
- Si el beneficio no aparece en las preguntas reservadas, decilo.
- Actualizá `bench/BENCHMARKS.md` (sin código privado) y `.litespec/docs/benchmarks.md`.
- Un resultado válido también es que el comportamiento actual sea preferible. Priorizá una mejora chica que se pueda demostrar.

## Calidad y forma de trabajo

- Si cambia el código:
  - `cargo fmt --all`;
  - `cargo clippy --workspace --all-targets -- -D warnings`, también con `--no-default-features`;
  - `cargo test --workspace`;
  - `go vet`/`go test` en `installer/` si se toca;
  - si se toca `neural`/`semantic`, también clippy con embeddings. En esta máquina: `LIBCLANG_PATH=<repo>\target\native-tools\clang\native`, el CMake de VS 18 en el PATH y `--target-dir target/emb`.
- Si cambia la salida o la skill: los README (EN/ES), `skills/unicorn/SKILL.md` (≤25 líneas renderizadas) y los tests de salida.
- Código prolijo, sin repetición, sin retrocompatibilidad (todavía no hay nada publicado).
- Antes de descargar algo (nombre, origen y tamaño) o de cualquier operación de más de 1 minuto: avisar y pedir permiso.
- Verificación liviana: compilación y tests; benchmarks solo los de este cambio.
- No hagas commit ni push.

## Pasada de código limpio y arquitectura (paso final, o intermedio entre tareas)

No es parte de la evaluación: hacela al cerrar este cambio o entre tareas, y proponé antes qué vas a tocar para que lo apruebe.
- Revisá el código que toque este cambio y los módulos vecinos (`sources/`, `context.rs`, `render.rs`, `mcp.rs`, `installer/`): duplicación, funciones o archivos demasiado largos, nombres poco claros, responsabilidades mezcladas y dependencias entre módulos que sobren.
- Priorizá cambios chicos que no alteren el comportamiento y que los tests sostengan. Si algo pide un rediseño mayor, anotalo como cambio LiteSpec propio en vez de hacerlo acá.
- Recortá el paso "Compilador clang-cl (Windows ARM)" de `.github/workflows/release.yml` una vez que el CI de windows-arm64 haya pasado:
  - exportar a `GITHUB_ENV` solo las variables necesarias de `vcvarsall` (`PATH`, `INCLUDE`, `LIB`, `LIBPATH`), no todas;
  - sacar `CFLAGS`/`CXXFLAGS` con `--target` si el clang del runner ya es nativo de ARM.
- Verificación: fmt, clippy (también `--no-default-features`) y `cargo test --workspace`; `go vet`/`go test` si se toca `installer/`.

## Fuera de este cambio (anotar como cambio futuro, no implementar)

- **Recall semántico.** Los embeddings solo reordenan los 30 mejores candidatos léxicos (`semantica.md`): si el léxico no trae un fragmento, la vía semántica no puede recuperarlo. Arreglarlo pide un índice de vectores y es un cambio propio. Si la línea base muestra fallos donde el fragmento correcto no estaba entre esos 30, registralos como evidencia para decidirlo.

## Pendientes del release (fuera de este cambio; solo recordalos al final)

- La prueba opcional de keys: guardar con el instalador (Go) y leer con Unicorn (Rust) contra el almacén real. Escribe en el Credential Manager: pedir permiso antes.
