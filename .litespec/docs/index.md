# Unicorn: documentación viva

Unicorn es un **motor de búsqueda, contexto y memoria para agentes de IA**: le da al agente lo que importa del código, de la web y de lo que ya se habló, con menos tokens y menos turnos. La CLI en Rust entrega los resultados de las herramientas del agente dentro de un presupuesto de tokens. Unicorn Manager instala la CLI y los modelos a nivel usuario, agrega la skill a cada cliente seleccionado, configura los hooks disponibles y permite ajustar desde Avanzado cuánto devuelve cada búsqueda. [Instalador](instalador.md) · [Hook](hook.md)

- **Explorar el proyecto.** Lee también documentos de Office/ODF (como Markdown) y comprimidos (como carpetas). Unicorn ejecuta la herramienta, selecciona candidatos con el ranking léxico y usa Blink para ordenar por significado. Una búsqueda puede sugerir archivos que cambian o se usan juntos en `-- often used with:`. [Búsqueda](busqueda.md) · [Semántica](semantica.md) · [CLI](cli.md)
- **Consultar la web.** El buscador reúne fuentes y el lector selecciona pasajes con su texto y orden originales. Si hay una API de respuestas configurada, recibe la consulta web y aporta una respuesta con fuentes. [Fuentes](fuentes.md) · [Reducción](reduccion.md)
- **Retomar un tema.** La memoria de sesiones opcional procesa las conversaciones de los agentes (Claude Code, Codex y otros [quince](memoria.md#agentes)) en segundo plano con Gemma 4 y `llama-server` local o, si la persona lo activa, con proveedores gratuitos antes. El agente consulta las notas con `unicorn recall "tema"`. Al iniciar una sesión, el hook puede señalar temas pendientes del proyecto. [Memorias](memoria.md)

**Qué usa LLM:** nada en la búsqueda, el ranking, la reducción de páginas ni la memoria de archivos (léxico, tree-sitter, TextRank y Blink); un LLM local solo en la memoria de sesiones (Gemma 4 con `llama-server`, en segundo plano); LLM de terceros solo en las API inteligentes de la web y en Sesiones Cloud, opcionales, apagadas por defecto y con clave.

**Recorrido:** el Manager instala binario, modelos, claves, skill y hooks ([instalador](instalador.md)) → al iniciar la sesión, el hook da la guía y los temas abiertos; antes de cada comando, lo reescribe a `unicorn <comando>` ([hook](hook.md), [cli](cli.md)) → Unicorn corre la herramienta, ordena ([busqueda](busqueda.md), [semantica](semantica.md)), suma `-- often used with:` de la memoria de archivos y entrega por etapas; `unicorn web` hace lo mismo con la red ([fuentes](fuentes.md), [reduccion](reduccion.md)) → en segundo plano, la memoria de sesiones convierte las conversaciones en notas que el agente consulta con `unicorn recall` ([memoria](memoria.md)).

| Nota | Para qué sirve |
|---|---|
| [cli.md](cli.md) | Superficie `unicorn <herramienta>`, ejecución, documentos y comprimidos (`content/`), `--words`/`--weight`, salida por etapas, strikes, `unicorn.toml` (rangos y exclusiones), estadísticas. |
| [hook.md](hook.md) | Qué responde `unicorn hook` a cada agente y qué escribe el Manager en cada cliente. |
| [busqueda.md](busqueda.md) | Cómo se ordena: ruteo, fragmentos, ranking de la salida de la herramienta, tokens, escrituras sin espacios, scoring, definición protegida, índice. |
| [semantica.md](semantica.md) | Blink: cuándo corre, dos modelos, daemon `unicorn engine`, caché y `[semantic]`. |
| [fuentes.md](fuentes.md) | Web: `unicorn web`, motor propio (WSM), API inteligentes, `curl`/`iwr`, claves y seguridad. |
| [reduccion.md](reduccion.md) | `distill/`: cómo se reduce una página (limpieza, puntaje, selección, contexto, presupuesto). |
| [memoria.md](memoria.md) | Memoria de archivos (exploración, eventos, línea `often used with`) y de sesiones (LLM local en segundo plano, Sesiones Cloud, temas, `recall`). |
| [instalador.md](instalador.md) | Unicorn Manager: flujo de instalación, servicio, clientes y hooks, claves, registro, desinstalación, opciones avanzadas. |
| [estado.md](estado.md) | Cada archivo que deja Unicorn (en `~/.unicorn`, el proyecto y los clientes), quién lo escribe y quién lo lee. |
| [benchmarks.md](benchmarks.md) | La suite con y sin Unicorn (`bench/general/`), cómo correrla y qué se concluyó. |

Lo hecho y por qué está en `../archived/` (un spec por cambio) y en git.

## Pendientes abiertos

- **Salida adaptativa:** medir con `bench/general/` (documentos, web y Godot) la reducción de turnos y el balance total de tokens frente a los topes fijos anteriores ([cli.md](cli.md#salida-por-etapas-runpage-budgetrs)).

- **Documentos y comprimidos:** probarlos con archivos reales y el hook reinstalado, medir en release el recorrido rápido que junta documentos y comprimidos para las herramientas reales ([cli.md](cli.md#documentos-y-comprimidos-content)), y confirmar los tests en Ubuntu y macOS con la CI de la próxima release.
- **Estructura de código en todos los lenguajes:** medir con las pruebas automatizadas con agentes cómo rinde en proyectos reales fuera de Rust, Dart y C# (68 con gramática, 24 por heurística), el tamaño del binario en release y las búsquedas con `bench/`; ajustar consultas y heurística según lo que salga ([busqueda.md](busqueda.md), [spec](../archived/2612061715-unicorn-lenguajes/spec.md)).
- **Modelos de las API:** probar con claves reales los modelos por defecto nuevos (OpenAI `gpt-6-luna`, Perplexity `effort: "fast"`) y correr la batería en vivo de `unicorn web` con y sin API: 8 búsquedas que consumen crédito, más 2 páginas ([fuentes.md](fuentes.md), [spec](../archived/2612070514-unicorn-modelos-api/spec.md), [batería](../archived/2612101358-recall-y-web/07-verificacion-apis.md)).
- **Memoria de sesiones:** primera versión cerrada; mejoras posibles y lo que falta verificar (semana de uso real) en [memoria.md](memoria.md#mejoras-posibles). Agentes nuevos: probar «Procesar ahora» con MiniMax y OpenCode en el Manager, y confirmar con sesiones reales Qoder, Qwen, Copilot CLI, Gemini CLI, Cursor, Antigravity, Pi, Cline, Hermes Agent, OpenClaw, Copilot Chat de VS Code, DAEX y Zed; Devin Local, pendiente de una muestra de su almacén y de un spec nuevo ([paso 07](../archived/2612112009-fuentes-sesiones/07-devin.md)) ([memoria.md](memoria.md#sin-verificar), [spec](../archived/2612070550-sesiones-orden-y-agentes/spec.md)).
- **Memoria corta por agente:** probar en Linux y macOS (solo se probó en Windows con Claude Code) y con Codex u otro agente sin variable de sesión ([memoria.md](memoria.md#memoria-corta-memoryrecentrs-agentrs)).
- **Tests que escriben en `~/.unicorn/tmp`:** una corrida de `cargo test` dejó `tmp/strikes.json` en la carpeta real (rutas `unicorn-run-*` de los fixtures de `run/`). Los tests no tienen que tocar el estado real.
- **`bench/general/check_recall.py`:** `seed_memory` crea la base con `user_version=1` y el binario espera 3, así que M1 y M2 fallan siempre; corregirlo junto con el control de M2 ([spec](../archived/2612141703-recall-por-puntos/spec.md#medición)).
- **Medición semántica:** `admin eval` con Blink y la prueba con opencode y un modelo chico; formato histórico en `bench/archive/dev/BENCHMARKS.md` (`a5e8afe`).
- **Recall semántico:** índice de vectores incremental con Blink para lo que el léxico no trae en el top 30 ([semantica.md](semantica.md)); medir antes el tiempo de indexar un repo mediano.
- **Línea `often used with`:** verificar los candidatos también con Blink, no solo por palabras ([memoria.md](memoria.md)).
- **Bench con agentes y trazas:** feature de Cargo `trace` (solo a pedido) con tiempos por etapa en JSONL; ahí entra lo no medido de la memoria de archivos y del Manager.
- **Primer acierto, ideas:** vocabulario del repo, intención, centralidad, pesos calibrados, aprendizaje por proyecto ([detalle](../archived/2612010934-unicorn-first-hit/spec.md#mejoras-futuras-a-evaluar-charla-del-2026-12-01)). Pendiente chico: "TPU Google backend ggml" debería salir débil.
- **Sugerencias `TRY:` con flags** (`--exclude` al llegar al límite, patrón repetido en muchas carpetas), solo desde señales objetivas.
- **`defs` para docs:** dónde se define cada identificador que nombra un doc entregado (para código lo cubre `-- related:`).
- **Binarios, documentos y web** (en espera de medir el ahorro real): extensiones como sinónimos, metadatos en `find`/`ls`, aviso de binarios en texto, PDF con `pdftotext`/`rga`, `alt`/`figcaption` y `/llms.txt` en la web.
- **Gemma para documentos largos:** comparar con el extractor si el LLM local de la memoria de sesiones resume mejor páginas y documentos, y a qué costo de tiempo.
- **Sesiones Cloud y Gemma 4 12B:** una corrida real con cada proveedor y el 12B con la build fijada ([memoria.md](memoria.md#sin-verificar), [spec archivado](../archived/2612120249-sesiones-cloud/spec.md)).
- **Groq en las respuestas web:** falta una respuesta real de `browser_search` para saber dónde vienen las fuentes ([spec](../archived/2612120249-sesiones-cloud/06-groq-web.md)).
- **Prueba a mano en Windows** del Manager y de los hooks en cada cliente (ver "Sin verificar" en cada nota). Incluye activar y desmarcar Zed, DAEX y Pi en la ventana, que comparten `~/.agents/skills`, y los perfiles de Hermes Agent y OpenClaw ([instalador.md](instalador.md), [spec](../archived/2612081400-agentes-zed-daex-pi/spec.md)).
- **Hook de Claude con la ruta del binario:** después de reinstalar, ver `"…/unicorn.exe" hook …` en `~/.claude/settings.json` y que una sesión abierta sin `unicorn` en el PATH no muestre «command not found» ([hook.md](hook.md), [spec archivado](../archived/2612101355-recall-y-ruta-del-hook/spec.md)).
- **Versión nueva desde la barra del Manager:** el relevo nativo de dos ventanas en Windows, macOS y Linux con paquetes locales, y el tiempo de la consulta al abrir ([instalador.md](instalador.md), [spec archivado](../archived/2612111400-manager-release-updates/spec.md)).
- **Hook de Pi:** probarlo en un Pi instalado ([hook.md](hook.md), [spec archivado](../archived/2612081530-hook-pi/spec.md)).
- **Hermes Agent y OpenClaw:** probar en instalaciones reales la reescritura, las negaciones, la guía (Hermes en el primer turno; OpenClaw con el permiso de conversación) y la activación y desactivación del plugin con la CLI de OpenClaw (también sin la CLI en el PATH del Manager); Hermes en Windows nativo; medir el costo por llamada de los dos hooks. Pendiente aparte: la identidad de sesión cuando OpenClaw corre los comandos desde un gateway compartido ([hook.md](hook.md), [spec](../archived/2612111533-agentes-hermes-openclaw/spec.md)).
