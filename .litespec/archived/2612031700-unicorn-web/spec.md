# unicorn-web

**Estado:** archived (2026-12-04; archivo autorizado por el usuario: «Sí, archivá los tres»). Versión: **0.3.1**, que incluye también [unicorn-hooks](../../archived/2612031030-unicorn-hooks/spec.md): la 0.3.0 no se publica.

- **Explore:** confirmado por el usuario el 2026-12-03 (charla: SearXNG descartado, WSM propio, potion obligatorio, sin Copilot, hook y skill siempre, todo a nivel usuario, Brave en dos etapas).
- Reemplaza al spec `2612031125-unicorn-web-sistema` (instalación de sistema y SearXNG), borrado (usuario, 2026-12-03: "borra el spec viejo, queda un spec nuevo definido a detalle").
- **Implementación:** autorizada, todos los pasos (usuario, 2026-12-03: "si aplica el spec"). **Archivo:** autorizado el 2026-12-04. **Commit:** no (lo hace el usuario).

## Rumbo del proyecto (usuario, 2026-12-03)

Unicorn deja de ser solo "ahorrar contexto". **Siempre** ordena por relevancia, quita ruido y resume (por extractos), con potion; no es opcional. Cubre:

1. búsqueda local (archivos y texto), como hasta ahora;
2. búsqueda web, con API inteligentes (respuesta con citas) y web directa (WSM);
3. a futuro, documentos (docx, xlsx…; punto 18 de `docs/index.md`).

Unicorn no corre LLM propios. Las API inteligentes son de terceros y solo se usan si el usuario las configura. Un modelo local que resuma (BART, T5…) queda para evaluar después: hoy pesa cientos de MB, es lento en CPU y puede inventar.

## Acuerdo (usuario, 2026-12-03)

### Instalación

- **Todo a nivel usuario, siempre** (usuario, 2026-12-03: "funciona todo 100% a nivel usuario"): binario en `~/.unicorn/bin/` (como hoy), potion en `~/.unicorn/models/`, la copia del instalador, configuración, `unicorn.toml`, estadísticas, caché, hooks, skill y claves. Sin elevación ni instalación de sistema: otro usuario del equipo ejecuta el instalador y tiene la suya. Se descartó la instalación de sistema (pedía permisos de administrador).
- **Perfiles:** si hay varios perfiles de Claude Code o de Codex, se elige en cuáles van hooks y skill, como hoy con Claude Code (`clients.go::claudeProfiles`, `wizard.go::chooseProfiles`). Codex es nuevo en esto.
- **Se quita la instalación por proyecto** entera: `--scope`, `--project`, hooks y skills dentro de un repositorio y el bloque de `AGENTS.md`.
- **Hook y skill, los dos siempre:** hook donde el cliente lo permite y la skill en todos los clientes. La skill sirve de refuerzo (si un hook no se dispara o el cliente no tiene) y para usarla a mano (`/unicorn`). Cambia la regla de `unicorn-hooks` ("con hook no se instala la skill").
- **Potion obligatorio:** se baja siempre. Se quitan Qwen, el reranker y la opción sin modelo. El binario siempre se compila con embeddings.
- **WSM siempre activo:** no se pregunta.
- **Proveedores:** el usuario elige qué API configurar, en dos etapas separadas del instalador (inteligentes y de búsqueda). Ninguno es obligatorio.
- **Claves:** solo en el almacén seguro del usuario. En archivos, registro, argumentos y logs van solo identificadores.
- **Todo desde cero, sin retrocompatibilidad** (usuario, 2026-12-03: "hacé de cuenta que se instala todo de 0"; el repo no es público ni está en producción): ni el código ni el instalador leen, detectan, migran o limpian formatos, archivos, claves o configuraciones anteriores. Lo que exista en el destino se pisa o se lee como si fuera del formato nuevo. Nada de ramas, avisos ni tests de compatibilidad. El usuario borra lo viejo a mano.
- **Brave en dos etapas:** primero se pide la clave de Answers (etapa inteligente) y después la de Search (etapa de búsqueda). Si ya hay una clave de Brave, Enter la reutiliza; si no, se puede poner otra. Lo mismo vale para Perplexity (respuesta y Search; su doc confirma una sola clave).

### Web

- **WSM** (web search motor): el motor propio en Rust. Brave Search y Perplexity Search si tienen clave, y siempre DuckDuckGo, Wikipedia, Stack Overflow y Hacker News. Se borran las búsquedas por `github`, `crates`, `npm`, `pypi` y `arxiv`. La lectura de URLs (incluida la de GitHub por su API: releases, issues, PRs) se queda. Más fuentes útiles se agregan después.
- **Sin SearXNG:** suma peso (Python empaquetado, unos 40 MB comprimidos en Windows) y mantenimiento. Se borra el borrador (`installer/searxng/` y el job `searxng` de `release.yml`).
- **API inteligentes**, en este orden: Brave Answers → Google Gemini → Perplexity → OpenAI → Grok. Se prueba **una por vez**; si falla, no responde o viene vacía, se pasa a la siguiente. Se les pide una respuesta "resumida y concreta". **Sin Microsoft 365 Copilot** (necesita una aplicación de Entra, el consentimiento del administrador y una licencia).
- **El WSM corre en paralelo** con la cadena de API, siempre que haga falta buscar. Si una rama falla, se entrega lo que trajo la otra.
- **Medición:** no ahora. Solo pruebas básicas. La prioridad definitiva entre proveedores se decide después.

### Qué decide Unicorn (no la IA)

- Texto libre o pregunta, sin flags raros → búsqueda (API + WSM).
- URL, `curl`, `wget`, `iwr` → lectura de la página con contexto y relevancia, como hoy.
- La IA no sabe qué API hay: la skill y la guía no las nombran.

### Salida

- **Con respuesta de API:** la respuesta (tope propio, unos 1.000 tokens a evaluar) con sus citas; después, el top 1 del WSM con un extracto corto y 4 sugerencias (URL y una línea), de mayor a menor relevancia.
- **Sin API, o si todas fallan:** el top 3 del WSM con extracto y 5 sugerencias.
- Lo que potion juzga ajeno a la pregunta se descarta. Una coincidencia exacta (versión, nombre, mensaje de error) no se descarta solo por una similitud baja.
- Una URL ya citada por la API no se repite en las sugerencias.
- Con menos resultados útiles se devuelven menos.
- Todo configurable en `unicorn.toml`.

## Continuidad

- `remove`:
  - Rust: fuentes `github` (como búsqueda), `crates`, `npm`, `pypi` y `arxiv`; `auto_sources`; `web FUENTE "consulta"`; `[web] sources`; Qwen (`llama-cpp-2`, el reranker, `config.toml` de Qwen); el feature `embeddings` como opcional y los caminos `--no-default-features` sin motor.
  - Instalador: `--scope`, `--project`, `scopeProject`, `--agents-md` y `agents.go`; la elección de motor (`engineQwen`, `engineNone`), `--rerank`; la regla "con hook no hay skill".
  - Borrador SearXNG: `installer/searxng/`, el job `searxng` y la dependencia de `release` en `.github/workflows/release.yml`, y `installer/dist/searxng-*`.
- `replace`:
  - `sources::keys` (solo Brave) → claves por proveedor y por etapa.
  - Instalador por alcance (proyecto o usuario) → solo usuario.
  - Salida de `unicorn web "consulta"` → respuesta de API + anexo del WSM.
- `add`: cadena de API inteligentes; Brave Search y Perplexity Search como motores del WSM; resumen por extractos mejorado; hooks para la web nativa de los agentes; copia del instalador en `~/.unicorn/bin/` con modificar y desinstalar; perfiles de Codex.
- `extend`: `unicorn hook` (herramientas web nativas), `SKILL.md` y `run::guide()`, `unicorn.toml` (topes de la salida web), docs.
- **Compatibilidad:** `breaking-approved` (usuario, 2026-12-03): cambian la superficie `web`, `unicorn.toml` (`[web]`, `[web.keys]`, sin `config.toml` de Qwen), los flags y el registro del instalador, y los archivos de hooks y skill. Sin migradores.
- `preserve`: búsqueda local y su salida, lectura de URL y captura de `curl`/`iwr` (información, descarga, envíos), protección de red (`guard.rs`, `robots.rs`, redirects), caché de `sources.db`, `stats.json` y strikes, hooks de terminal ya hechos.

## Aceptación general

- En Windows, sin permisos de administrador: el instalador deja todo en `~/.unicorn/` y la configuración del usuario; con dos perfiles de Claude Code, se instala solo en los elegidos.
- `unicorn web "pregunta"` sin ninguna API: top 3 con extracto + hasta 5 sugerencias, del WSM.
- Con una API inteligente que responde: su respuesta con citas + top 1 + hasta 4 sugerencias; una sola llamada a la cadena.
- Con la primera API caída: se usa la segunda y la tercera no se consulta.
- `unicorn web URL "pregunta"` y `curl URL` siguen funcionando sin proveedores.
- En Claude Code, un `WebSearch` del agente termina en `unicorn web …`; en un cliente sin hook, la skill lo indica.
- Ningún secreto en disco fuera del almacén seguro.
- `unicorn --version` dice 0.3.1 y los docs describen el rumbo nuevo.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Formatos de proveedores y herramientas web de los agentes](00-formatos.md) | none | done |
| [01 Limpieza](01-limpieza.md) | none | done |
| [02 WSM](02-wsm.md) | 01 | done |
| [03 API inteligentes](03-api.md) | 00, 02 | done |
| [04 Resumen por extractos](04-resumen.md) | 02 | done |
| [05 Hook y skill](05-hook-skill.md) | 00, 03 | done |
| [06 Instalador](06-instalador.md) | 00, 01, 05 | done |
| [07 Verificación, docs y v0.3.1](07-verificacion-docs.md) | 01–06 | done (prueba a mano excluida del cierre) |

03 y 04 no se tocan entre sí. 06 puede empezar con 01 hecho y sumar las etapas de proveedores al cerrar 00.

## Verificación global

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Ya no hay variante `--no-default-features`.
- `go vet ./...` y `go test ./...` en `installer/`.
- Las pruebas de proveedores usan respuestas controladas (servidor en 127.0.0.1). Las reales, solo con cuentas con cuota, a mano y anotadas como tales.
- Prueba a mano en Windows: instalar, una búsqueda con y sin API, una URL, el hook web en Claude Code y desinstalar.
- El aviso del linker "Creando biblioteca unicorn.lib" es previo y se ignora.

## Cierre (2026-12-04)

- **Resultado:** publicado en v0.3.1. Después lo continuaron `unicorn-blink` (potion → Blink, v0.4.1) y `unicorn-manager` (instalador gráfico, v0.4.2); los docs vivos describen el estado actual.
- **Docs:** las del paso 07 (index, fuentes, semantica, instalador, cli, README).
- **Excluido por el usuario:** la prueba a mano en Windows de la aceptación general. Un problema que aparezca va a un spec nuevo.
