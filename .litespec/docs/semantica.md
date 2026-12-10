# Motor semántico: Blink (obligatorio)

El motor son dos modelos estáticos **Blink** (`model2vec-rs`, dimensión 256, f32), elegidos por el tipo de cada candidato:

| Modelo | Para | Carpeta en `~/.unicorn/models/` | Umbral alto |
|---|---|---|---|
| `blink-code-16M` | código y configuración (`chunk::is_code`, de la tabla `syntax/langs.rs`) | `blink-code-16m` | 0,5 |
| `blink-multilingual-64M` | prosa, docs y web, en más de 100 idiomas | `blink-multilingual-64m` | 0,45 |

Los instala siempre el Manager: ~63 MB y ~255 MB, ~318 MB en total (MB de 1.048.576 bytes, como los muestra el Manager). Si falta uno, su grupo sigue léxico con un aviso `SEMANTIC:`.

## Flujo

En la superficie de herramientas (`run/analyze.rs::engine`):

1. **Solo con palabras conceptuales:** corre si `--words` trae al menos 2 palabras que no son identificadores (sin `_`, sin CamelCase, solo letras, 3+ letras). Con nombres de código o regex el léxico ya acierta y el modelo solo suma espera (`NeuralOptions::lexical_only`).
2. **Consulta:** las palabras de `--words` en el orden en que las escribió la IA (`NeuralOptions::semantic_query`), no la bolsa de términos del léxico.
3. **Ventanas** (`apply_embeddings`): se vectorizan los 30 mejores candidatos léxicos, cada grupo con su modelo; si no hay suficientes de similitud alta (sobre el umbral de su modelo) para llenar la etapa alta (`max_candidates`), los 30 siguientes, hasta 3 ventanas (`MAX_WINDOWS`, 90 candidatos). Corta antes si vence el plazo. `admin eval` sigue con una sola ventana (`fill: None`).
4. **Texto de cada candidato** (`semantic::candidate_text`): ruta, símbolo, firma y la primera línea más las líneas alrededor de los términos que coincidieron (±1, hasta 320 caracteres); sin coincidencias en el cuerpo, las 2 primeras líneas. Hasta 256 tokens con code y 512 con multilingual (`Model::max_tokens`).
5. **Dos modelos, una lista:** los candidatos se ordenan por **similitud / umbral alto de su modelo** (`by_similarity`), nunca por coseno crudo (cada modelo tiene su escala). No se usa RRF entre los dos: deja un README flojo a la par del mejor código. Esa lista se combina con el léxico por RRF. Los fragmentos sobre el umbral alto (`Retrieved::similar`) cuentan como relación: no se omiten aunque no compartan palabras.
6. **Web:** con 2+ palabras en la pregunta, el multilingüe da la similitud de los bloques al reducir una página (`distill::pick_with`) y el WSM ordena y descarta resultados ajenos con ella (`online.rs::by_relevance`, `UNRELATED_SIMILARITY` 0,2; ver [fuentes.md](fuentes.md)). Una pregunta en español encuentra párrafos en inglés.
7. **Relaciones de código** (`run/related.rs`): code decide si una definición llamada por lo mostrado entra al anexo `-- related:` sin compartir palabras con la consulta (ver [cli.md](cli.md)).

## Reglas y excepciones

- **Sin índice de vectores:** una búsqueda debe tardar segundos. Con Blink no se midió cuánto tarda indexar un repo (pendiente "recall semántico" en [index.md](index.md)).
- **Límite que esto deja:** la vía semántica solo reordena lo que el léxico ya encontró; si el archivo decisivo no está entre los primeros candidatos léxicos, el agente tiene que reformular con palabras del código ([benchmarks.md](benchmarks.md)).
- **Carga del multilingüe:** ~0,7 s, porque el tokenizador se carga sin los ~30.000 tokens agregados no especiales (CJK y kana, `neural::without_added_words`); en texto latino las similitudes son idénticas.
- **Caché:** `semantic.db` junto al índice o, sin índice, en `~/.unicorn/tmp/` (`index::temp_state_dir`), con clave xxh3 del texto + modelo + dimensión. La carpeta se crea si falta (`VectorCache::open`). Es del cliente: el daemon solo calcula vectores.
- **Tope:** 15 s. Si se alcanza en la primera ventana, la búsqueda cae a léxico y avisa `SEMANTIC: timeout`.

## Daemon de embeddings

Cargar los modelos cuesta ~0,2 s (code) y ~0,7 s (multilingual) por proceso. El mismo binario, como `unicorn engine` (oculto), queda vivo unos minutos con los modelos cargados y las consultas le piden vectores (`engine.rs`).

- **Solo vectores:** recibe `(modelo, textos)` y devuelve vectores. No busca ni lee archivos: la búsqueda depende de la carpeta, el entorno y los permisos de quien llama.
- **Canal local, por usuario:** named pipe `unicorn-engine-<hash del home>` en Windows (`FIRST_PIPE_INSTANCE`, sin clientes remotos); `<home>/run/engine.sock` en Unix, en una carpeta 0700 (un socket huérfano se borra si nadie responde). Protocolo: `u32` + JSON, vectores en `f32` LE. Crate `interprocess`.
- **Instancia única:** el canal es el candado. El cliente se conecta; si no hay nadie, lanza el daemon (sin ventana en Windows, con las manijas estándar no heredables para no colgar a quien lee la salida) y lo espera hasta 8 s; si no llega, carga en su proceso.
- **Vida:** `[semantic] idle_minutes` en `unicorn.toml`: por defecto 2, máximo 10, `0` = sin daemon. Cada pedido renueva el plazo. Al cerrarse, integra los eventos pendientes de la [memoria de archivos](memoria.md) (si `[memory] relations_mb` se puede leer).
- **Versión:** cada pedido lleva la del binario (versión + tamaño y fecha del ejecutable); si no coincide, el daemon termina y el cliente sigue solo.
- **Respaldo:** cualquier falla (canal, sandbox que bloquea procesos de fondo, daemon caído o lento; los named pipes no tienen tiempos de espera, así que cada pedido corre en un hilo con tope de 20 s) → el cliente calcula en su proceso. La salida es idéntica con y sin daemon (medido).
- **Medido:** prosa y web de ~0,85 s a ~0,1 s; la primera consulta cuesta como sin daemon.
- El instalador lo cierra (`unicorn engine --stop`) antes de reemplazar el binario y al desinstalar.
- **Diagnóstico** (`dev-log`, [benchmarks.md](benchmarks.md#features-de-compilación-para-medir)): el cliente registra cada pedido (`engine call`: tipo, ms, error), el lanzamiento (`engine spawn`) y la conexión (`engine connect`); el daemon, su inicio y su fin (`serve`, `exit` con el motivo), cada pedido atendido (`handled`), la carga de un modelo (`load`) y otra versión (`other_build`). `neural` registra la carga en el proceso cuando el daemon no respondió (`in_process`) y la búsqueda que siguió solo léxica (`lexical_only`).

El código está en `neural.rs` (configuración, `Model`, `Blink`, `Engines`, `similarities`, `embed`, `retrieve`), `engine.rs` (daemon; el protocolo usa `neural::Model` como `"code"`/`"text"`) y `semantic.rs`.

## Configuración

- `[semantic]` del `unicorn.toml` del usuario (`Config::load_user`; en el de un proyecto es un error, porque el daemon es uno solo): `candidates` (30; 10–90), `timeout_secs` (15; 2–60) e `idle_minutes` (2; 0–10). Lo edita la pantalla Avanzado del Manager.
- `unicorn admin status` muestra `SEMANTIC: blink …` (los dos modelos o por qué falta uno) y `ENGINE: running (pid, models, closes in N s)`, `stopped` u `off`.
- `unicorn admin similar QUERY [PATH] [--page] [--candidates]` muestra la similitud, el modelo y el texto de cada candidato (calibración); `admin page FILE [Q] --url` reduce una página guardada.
- `admin eval --mode text` es la línea de base sin motor.
- Cada modelo tiene un `manifest.json` (repo, revisión, tamaños y sha256).

