# unicorn-blink

**Estado:** archived (2026-12-04), **v0.4.1**. Falta la prueba a mano del usuario en Windows.

- **Explore:** confirmado por el usuario el 2026-12-03 (charla: "todo lo hablado y acordado lo hacemos litespec, no te olvides nada, detalla todo").
- **Implementación:** autorizada, todos los pasos, con las mediciones en cada uno (usuario, 2026-12-03: "si aplica todas las tareas y anda haciendo las mediciones cuando correspondan"). **Archivo:** sin autorizar. **Commit:** no (lo hace el usuario).
- **Relación:** parte de [unicorn-web](../2612031700-unicorn-web/spec.md) (v0.3.1, implementado, falta la prueba a mano). Este cambio lo extiende; no hace falta archivarlo antes.

## Objetivo

Que Unicorn interprete mejor lo que entrega (web, prosa y código), posicione mejor y ahorre más, sin LLM generativos:

1. **Blink en todo:** reemplazar potion por Blink, con dos modelos: `blink-code-16M` para código y `blink-multilingual-64M` para texto general, docs y web. Unicorn elige el modelo solo y los combina si una búsqueda mezcla código y documentación.
2. **Daemon de embeddings:** el mismo `unicorn` queda vivo unos minutos con los modelos cargados, para no recargarlos en cada comando.
3. **Reducción web de calidad:** una versión reducida, limpia, relevante y **fiel** del contenido original (no un resumen tradicional), que no omite lo necesario para entender aunque no nombre la pregunta.
4. **Arquitectura reutilizable:** la extracción de cada formato se separa del procesamiento semántico y la reducción, para reutilizarlos después en Word, PDF, Markdown, documentación técnica y texto (eso va en otro cambio).
5. **Relaciones de código:** en búsquedas de código, sumar las relaciones (definiciones, llamadas, dependencias) cuando aporten, sin ruido.

## Acuerdo (usuario, 2026-12-03)

### Criterios generales (pedido original)

- Sin LLM generativos ni servicios externos de IA; se permiten embeddings, algoritmos y modelos neuronales livianos.
- Ejecución rápida en CPU, bajo consumo.
- Conservar la información original: no inventar ni alterar datos. Mantener referencias y trazabilidad cuando se pueda.
- No sobrecomplejizar la arquitectura. Reutilizar lo que existe antes que sumar modelos o dependencias.
- Calidad y utilidad del contexto antes que una reducción arbitraria de tokens. La reducción **no** debe ser agresiva solo por ahorrar.
- Candidatos del pedido: TextRank, BM25, MMR, similitud semántica, agrupación temática, reranking, heurísticas estructurales, RRF. Son candidatos, no requisitos: van los que sumen.

### Decisiones

- **Blink en todo, también code** (usuario: "si me interesa cambiar a BLINK en todo (code también)"). Potion se borra.
- **XProvence v2 descartado** (usuario: "olvidemos el XProvence v2"). Motivo de fondo: ~568M parámetros sobre `bge-reranker-v2-m3`, segundos por búsqueda en CPU y un runtime ONNX/candle; además, la licencia de Provence v1 no era comercial.
- **Mediciones livianas:** antes de Blink, la línea de base; después, reajustar ("si hay que medir lo hacemos ligero pre blink luego, reajustamos"). Mismas preguntas, mirando respuestas, tiempos y la "calibración" de umbrales. Sin benchmarks largos ni corridas con agentes.
- **Daemon incluido directamente, no condicional** (usuario: "yo optaría entonces por incluirlo directo si está confirmado"):
  - es el **mismo binario** `unicorn`, no un segundo programa ("el deamon no podría ser el mismo unicorn que quede vivo unos minutos");
  - **solo calcula vectores** (recibe textos y devuelve vectores). La búsqueda sigue en el proceso que llamó la IA, porque depende de su contexto (carpeta, entorno, herramienta real, permisos y hooks). Así el daemon no puede cambiar ningún resultado;
  - **instancia única** ("si está vivo y se ejecuta sobre el abierto se ejecuta, si se cerró se vuelve a lanzar");
  - **vida:** por defecto 2 minutos sin uso; configurable en minutos; **máximo 10**; `0` = sin daemon (carga en el proceso, como hoy); cada uso renueva el plazo ("si se usa en ese tiempo se vuelve a renovar el tiempo");
  - **actualización:** el instalador cierra el daemon antes de pisar la versión nueva y al desinstalar ("instalador busca, finaliza todo, pisa versión nueva");
  - **medición:** 2 o 3 consultas (código, prosa, web) con y sin daemon, para ver cuánto ahorra no recargar los embeddings.
- **Todo desde cero, sin retrocompatibilidad** (usuario: "eso SÍ todo de 0 sin retrocompatibilidad"): sin migrar la caché de vectores, `config.toml`, el catálogo de modelos ni carpetas viejas. Lo de potion que quede en disco lo borra el usuario a mano.
- **El costo de los cambios no importa** (usuario: "no importa el costo de los cambios me interesa mucho esta evolución").

### Fuera de este cambio

- Leer docx, xlsx, pptx y PDF: punto 18 de [index.md](../../docs/index.md). Se apoya en el `Doc` del paso 03.
- `alt`/`figcaption`, `/llms.txt` y PDF/docx por URL: siguen en el punto 18 (acá solo `charset`, JSON embebido y `og:description`).
- Índice de vectores para recuperar lo que el léxico no trae: punto 8.
- XProvence y cualquier modelo que redacte (punto 22).

## Datos de Blink (búsqueda del 2026-12-03, a confirmar en el paso 01)

- `minishlab/blink-multilingual-64M`: tabla de 250.000 × 256 (64M parámetros), promedio de tokens, más de 100 idiomas, MIT.
- `minishlab/blink-code-16M`: 16M parámetros, 256 dimensiones, basado en CodeRankEmbed.
- El runtime `thepiglab/blinkfast` dice dar salida idéntica bit a bit a `model2vec-rs`. **Supuesto:** el formato es el de model2vec y `model2vec-rs` 0.2 los carga sin cambios.
- **Memoria estimada:** ~64 MB code + ~256 MB multilingual en f32 (la mitad si el archivo es f16). Tipo exacto, revisión y sha256 por confirmar.

## Continuidad

- `remove`: potion (`POTION_DIR`, `Potion`, `modelPotion`, la entrada de `installer/models.json`, menciones en docs, skill y mensajes); el umbral único `HIGH_SIMILARITY`; `run/extract.rs` como módulo (pasa a `distill/`).
- `replace`: `neural.rs` con un modelo → dos modelos Blink con elección por tipo de candidato; HTML → Markdown en texto (`sources/extract.rs::convert`) como formato intermedio → `Doc` tipado; MMR por solapamiento de tokens → MMR por vectores; tope de tokens fijo de la web → corte por caída del puntaje dentro del tope.
- `new`: `unicorn engine` (daemon interno), `engine_idle_minutes` en `config.toml`, módulo `distill/`, `Doc`, anexo de relaciones de código.
- `extend`: instalador (dos modelos, cierre del daemon), `admin status`/`admin eval`, `config.toml`, salida web (rutas de títulos, anclas), skill y docs.
- `preserve`: superficie de la CLI y del hook, salida por etapas de la búsqueda local, WSM y API inteligentes, protección de red, `stats.json` y strikes, `unicorn.toml`. Sin modelo (no instalado o roto), la búsqueda sigue léxica con el aviso `SEMANTIC:`, como hoy.
- **Compatibilidad:** `breaking-approved` (usuario, 2026-12-03): cambian la carpeta y el catálogo de modelos, `config.toml`, `semantic.db` (se regenera) y la salida web. Sin migradores.

## Aceptación general

- Unicorn usa `blink-code-16M` para fragmentos de código y `blink-multilingual-64M` para prosa, docs y web, sin que la IA elija nada; potion no aparece en el código, el instalador, los docs ni la skill.
- En las mediciones livianas (paso 00 contra pasos 01, 04 y 05), el primer acierto en código no baja y la web trae los hechos esperados con igual o menos tokens; los umbrales quedan calibrados con datos anotados.
- Con daemon: la segunda consulta no recarga los modelos, nunca hay dos daemons vivos, se cierra solo al vencer el plazo, `engine_idle_minutes = 0` lo apaga, y con daemon o sin él la salida es idéntica. La medición con y sin daemon queda anotada.
- La web entrega una versión reducida y fiel: texto original, en su orden, con títulos y contexto necesario; sin menús, publicidad ni repetidos.
- La extracción por formato produce `Doc` y la reducción no conoce el formato.
- En búsquedas de código, el anexo de relaciones aparece solo cuando aporta y dentro de su tope.
- Docs vivas y skill al día; la skill sigue en LF, inglés y menos de 450 tokens.

## Pasos

| Paso | Prerrequisitos | Estado |
|---|---|---|
| [00 Medición base con potion](00-medicion-base.md) | none | done |
| [01 Blink: dos modelos y calibración](01-blink.md) | 00 | done |
| [02 Daemon de embeddings](02-daemon.md) | 01 | done |
| [03 Doc y distill (separar formato de reducción)](03-doc-distill.md) | none | done |
| [04 Reducción web](04-reduccion-web.md) | 01, 03 | done |
| [05 Relaciones de código](05-relaciones-codigo.md) | 01 | done |
| [06 Verificación y docs](06-verificacion-docs.md) | 00–05 | done (falta la prueba a mano del usuario) |

03 no depende de Blink: puede hacerse en paralelo con 01 y 02. 05 no toca la web y es independiente de 03 y 04.

## Verificación global

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`; `gofmt -l .`, `go vet ./...`, `go test ./...` en `installer/`.
- Los tests no tocan el estado real (`UNICORN_HOME`, endpoint del daemon derivado de él) ni la red (servidores en 127.0.0.1); los tests con modelos reales se saltean si el modelo no está, como `real_models_embed_when_installed`.
- Mediciones: el juego de `bench/blink/` (paso 00), repetido en 01, 02, 04 y 05, con resultados en `.litespec/docs/bench-dev/blink.md`.
- Prueba a mano en Windows (usuario): instalar, consulta de código, de prosa y web, ver el daemon vivo y cerrado, actualizar con el daemon vivo, desinstalar.
- **Antes de actuar:** preguntar antes de descargar los modelos, páginas para fixtures o crates nuevos (nombre, origen y tamaño), y antes de correr algo de más de ~1 minuto.
