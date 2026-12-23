# Unicorn: documentación viva

Unicorn es un **motor de búsqueda y contexto para agentes de IA**: le da al agente lo que importa del código y de los documentos, con menos tokens y menos turnos. La CLI en Rust entrega los resultados de las herramientas del agente dentro de un presupuesto de tokens. Unicorn Manager instala la CLI y los modelos a nivel usuario, agrega la skill a cada cliente seleccionado, configura los hooks disponibles y permite ajustar desde Avanzado cuánto devuelve cada búsqueda. [Instalador](instalador.md) · [Hook](hook.md)

- **Explorar el proyecto.** Lee también documentos de Office/ODF (como Markdown) y comprimidos (como carpetas). Unicorn ejecuta la herramienta, selecciona candidatos con el ranking léxico y usa Blink para ordenar por significado. Una búsqueda puede sugerir archivos que cambian o se usan juntos en `-- often used with:`. [Búsqueda](busqueda.md) · [Semántica](semantica.md) · [CLI](cli.md)
- **Relación de archivos.** Unicorn aprende de Git y del uso qué archivos se usan juntos, sin LLM. [Relación de archivos](memoria.md)

**Qué usa LLM:** nada. La búsqueda, el ranking y la relación de archivos usan léxico, tree-sitter y Blink.

**Recorrido:** el Manager instala binario, modelos, skill y hooks ([instalador](instalador.md)) → al iniciar la sesión, el hook da la guía; antes de cada comando, lo reescribe a `unicorn <comando>` ([hook](hook.md), [cli](cli.md)) → Unicorn corre la herramienta, ordena ([busqueda](busqueda.md), [semantica](semantica.md)), suma `-- often used with:` de la relación de archivos y entrega por etapas.

| Nota | Para qué sirve |
|---|---|
| [architecture.md](architecture.md) | Code ownership, dependency boundaries, shared rules, and when to introduce abstractions. |
| [cli.md](cli.md) | Superficie `unicorn <herramienta>`, ejecución, documentos y comprimidos (`content/`), `--words`/`--weight`, salida por etapas, strikes, `unicorn.toml` (rangos y exclusiones), estadísticas. |
| [hook.md](hook.md) | Qué responde `unicorn hook` a cada agente y qué escribe el Manager en cada cliente. |
| [busqueda.md](busqueda.md) | Cómo se ordena: ruteo, fragmentos, ranking de la salida de la herramienta, tokens, escrituras sin espacios, scoring, definición protegida, índice. |
| [semantica.md](semantica.md) | Blink: cuándo corre, dos modelos, daemon `unicorn engine`, caché y `[semantic]`. |
| [memoria.md](memoria.md) | Relación de archivos (exploración, eventos, línea `often used with`, memoria corta). |
| [instalador.md](instalador.md) | Unicorn Manager: flujo de instalación, servicio, clientes y hooks, registro, desinstalación, opciones avanzadas. |
| [estado.md](estado.md) | Cada archivo que deja Unicorn (en `~/.unicorn`, el proyecto y los clientes), quién lo escribe y quién lo lee. |
| [benchmarks.md](benchmarks.md) | Compilaciones de diagnóstico, reglas para medir y resultados antiguos, de versiones anteriores. |

Lo hecho y por qué está en `../archived/` (un spec por cambio) y en git.

## Pendientes abiertos

- **Medición con agentes:** replantearla desde cero. La suite anterior se quitó y los resultados que hay son de antes de los cambios grandes de v0.5.x ([benchmarks.md](benchmarks.md)). Los pendientes de medir con agentes dependen de esto.
- **Salida adaptativa:** medir (documentos y un repo grande) la reducción de turnos y el balance total de tokens frente a los topes fijos anteriores ([cli.md](cli.md#salida-por-etapas-runpage-budgetrs)).

- **Documentos y comprimidos:** probarlos con archivos reales y el hook reinstalado, medir en release el recorrido rápido que junta documentos y comprimidos para las herramientas reales ([cli.md](cli.md#documentos-y-comprimidos-content)), y confirmar los tests en Ubuntu y macOS con la CI de la próxima release.
- **Estructura de código en todos los lenguajes:** medir con agentes cómo rinde en proyectos reales fuera de Rust, Dart y C# (68 con gramática, 24 por heurística), el tamaño del binario en release y las búsquedas; ajustar consultas y heurística según lo que salga ([busqueda.md](busqueda.md), [spec](../archived/2612061715-unicorn-lenguajes/spec.md)).
- **Memoria corta por agente:** probar en Linux y macOS (solo se probó en Windows con Claude Code) y con Codex u otro agente sin variable de sesión ([memoria.md](memoria.md#memoria-corta-memoryrecentrs-agentrs)).
- **Medición semántica:** `admin eval` con Blink y la prueba con opencode y un modelo chico.
- **Índice semántico:** índice de vectores incremental con Blink para lo que el léxico no trae en el top 30 ([semantica.md](semantica.md)); medir antes el tiempo de indexar un repo mediano.
- **Línea `often used with`:** verificar los candidatos también con Blink, no solo por palabras ([memoria.md](memoria.md)).
- **Trazas:** feature de Cargo `trace` (solo a pedido) con tiempos por etapa en JSONL; ahí entra lo no medido de la relación de archivos y del Manager.
- **Primer acierto, ideas:** vocabulario del repo, intención, centralidad, pesos calibrados, aprendizaje por proyecto ([detalle](../archived/2612010934-unicorn-first-hit/spec.md#mejoras-futuras-a-evaluar-charla-del-2026-12-01)). Pendiente chico: "TPU Google backend ggml" debería salir débil.
- **Sugerencias `TRY:` con flags** (`--exclude` al llegar al límite, patrón repetido en muchas carpetas), solo desde señales objetivas.
- **`defs` para docs:** dónde se define cada identificador que nombra un doc entregado (para código lo cubre `-- related:`).
- **Binarios y documentos** (en espera de medir el ahorro real): extensiones como sinónimos, metadatos en `find`/`ls`, aviso de binarios en texto, PDF con `pdftotext`/`rga`.
- **Prueba a mano en Windows** del Manager y de los hooks en cada cliente (ver "Sin verificar" en cada nota). Incluye activar y desmarcar Zed, DAEX y Pi en la ventana, que comparten `~/.agents/skills`, y los perfiles de Hermes Agent y OpenClaw ([instalador.md](instalador.md), [spec](../archived/2612081400-agentes-zed-daex-pi/spec.md)).
- **Hook de Claude con la ruta del binario:** después de reinstalar, ver `"…/unicorn.exe" hook …` en `~/.claude/settings.json` y que una sesión abierta sin `unicorn` en el PATH no muestre «command not found» ([hook.md](hook.md), [spec archivado](../archived/2612101355-recall-y-ruta-del-hook/spec.md)).
- **Versión nueva desde la barra del Manager:** el relevo nativo de dos ventanas en Windows, macOS y Linux con paquetes locales, y el tiempo de la consulta al abrir ([instalador.md](instalador.md), [spec archivado](../archived/2612111400-manager-release-updates/spec.md)).
- **Hook de Pi:** probarlo en un Pi instalado ([hook.md](hook.md), [spec archivado](../archived/2612081530-hook-pi/spec.md)).
- **Hermes Agent y OpenClaw:** probar en instalaciones reales la reescritura, las negaciones, la guía (Hermes en el primer turno; OpenClaw con el permiso de conversación) y la activación y desactivación del plugin con la CLI de OpenClaw (también sin la CLI en el PATH del Manager); Hermes en Windows nativo; medir el costo por llamada de los dos hooks. Pendiente aparte: la identidad de sesión cuando OpenClaw corre los comandos desde un gateway compartido ([hook.md](hook.md), [spec](../archived/2612111533-agentes-hermes-openclaw/spec.md)).
- **Distribución por `npx` (`@unicornhub/unicorn`):** prueba real de `npx @unicornhub/unicorn@latest` en Windows, macOS y Linux ([instalador.md](instalador.md), [spec archivado](../archived/2612211631-distribucion-npx/spec.md)).
- **Topes y motor interno:** medir con Blink activo, con un `rg` real y en Linux y macOS; la primera lectura de un árbol enorme todavía llega a los 20 s (se sospecha del antivirus, sin comprobar). Falta también compilar con Rust 1.93, el mínimo que piden las dependencias ([relevancia](../archived/2612231221-relevancia-antes-de-los-topes/spec.md), [lectura en paralelo](../archived/2612231221-lectura-en-paralelo/spec.md), [revisión general](../archived/2612231221-revision-general/spec.md)).
