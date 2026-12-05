# Unicorn: documentación viva

Unicorn es una CLI en Rust que se pone delante de las herramientas que el agente de IA ya usa (`rg`, `grep`, `find`, `cat`, `curl`…): corre la herramienta real, ordena la salida por relevancia, quita ruido y entrega lo mejor dentro de un tope de tokens, en local y en la web. Sin LLM en caliente: el resumen es extractivo y el motor semántico son dos modelos Blink, con un daemon que los deja cargados unos minutos; la memoria de sesiones, opcional, usa un modelo local en segundo plano. Llega al agente con un hook y una skill que instala Unicorn Manager (Go + Wails), todo a nivel usuario en `~/.unicorn`.

**Recorrido:** el Manager instala binario, modelos, claves, skill y hooks ([instalador](instalador.md)) → al iniciar la sesión, el hook da la guía; antes de cada comando de terminal, lo reescribe a `unicorn <comando>` ([hook](hook.md), [cli](cli.md)) → Unicorn corre la herramienta, ordena ([busqueda](busqueda.md), [semantica](semantica.md)), suma la memoria de archivos y, si está activada, la de sesiones con `unicorn recall` ([memoria](memoria.md)) y entrega por etapas; `unicorn web` hace lo mismo con la red ([fuentes](fuentes.md), [reduccion](reduccion.md)).

| Nota | Para qué sirve |
|---|---|
| [cli.md](cli.md) | Superficie `unicorn <herramienta>`, ejecución, `--words`/`--weight`, salida por etapas, strikes, `unicorn.toml`, estadísticas. |
| [hook.md](hook.md) | Qué responde `unicorn hook` a cada agente y qué escribe el Manager en cada cliente. |
| [busqueda.md](busqueda.md) | Cómo se ordena: ruteo, fragmentos, ranking de la salida de la herramienta, tokens, escrituras sin espacios, scoring, definición protegida, índice. |
| [semantica.md](semantica.md) | Blink: cuándo corre, dos modelos, daemon `unicorn engine`, caché y `config.toml`. |
| [fuentes.md](fuentes.md) | Web: `unicorn web`, motor propio (WSM), API inteligentes, `curl`/`iwr`, claves y seguridad. |
| [reduccion.md](reduccion.md) | `distill/`: cómo se reduce una página (limpieza, puntaje, selección, contexto, presupuesto). |
| [memoria.md](memoria.md) | Memoria de archivos (exploración, eventos, línea `often used with`) y de sesiones (LLM local en segundo plano, temas, `recall`). |
| [instalador.md](instalador.md) | Unicorn Manager: flujo de instalación, servicio, clientes y hooks, claves, registro, desinstalación. |
| [estado.md](estado.md) | Cada archivo que deja Unicorn (en `~/.unicorn`, el proyecto y los clientes), quién lo escribe y quién lo lee. |
| [benchmarks.md](benchmarks.md) | Dónde están las mediciones (`bench/`, `bench/dev/`) y qué se concluyó. |

Lo hecho y por qué está en `../archived/` (un spec por cambio) y en git.

## Pendientes abiertos

- **Memoria de sesiones:** [spec activo](../specs/2612041421-unicorn-memoria-sesiones/spec.md): falta la medición con el código final y una semana de uso real (paso 07).
- **Medición semántica:** `admin eval` con Blink y la prueba con opencode y un modelo chico; formato en [bench/dev/BENCHMARKS.md](../../bench/dev/BENCHMARKS.md).
- **Recall semántico:** índice de vectores incremental con Blink para lo que el léxico no trae en el top 30 ([semantica.md](semantica.md)); medir antes el tiempo de indexar un repo mediano.
- **Línea `often used with`:** verificar los candidatos también con Blink, no solo por palabras ([memoria.md](memoria.md)).
- **Bench con agentes y trazas:** feature de Cargo `trace` (solo a pedido) con tiempos por etapa en JSONL; ahí entra lo no medido de la memoria de archivos y del Manager.
- **Primer acierto, ideas:** vocabulario del repo, intención, centralidad, pesos calibrados, aprendizaje por proyecto ([detalle](../archived/2612010934-unicorn-first-hit/spec.md#mejoras-futuras-a-evaluar-charla-del-2026-12-01)). Pendiente chico: "TPU Google backend ggml" debería salir débil.
- **Sugerencias `TRY:` con flags** (`--exclude` al llegar al límite, patrón repetido en muchas carpetas), solo desde señales objetivas.
- **`defs` para docs:** dónde se define cada identificador que nombra un doc entregado (para código lo cubre `-- related:`).
- **Binarios, documentos y web** (en espera de medir el ahorro real): extensiones como sinónimos, metadatos en `find`/`ls`, aviso de binarios en texto, lectura de docx/xlsx/pptx/zip nombrados, PDF con `pdftotext`/`rga`, `alt`/`figcaption` y `/llms.txt` en la web.
- **Un modelo que resuma** páginas y documentos, si alguno corre local, rápido y sin GPU.
- **Prueba a mano en Windows** del Manager y de los hooks en cada cliente (ver "Sin verificar" en cada nota).
