# Motor semántico: Blink (obligatorio)

Desde `unicorn-blink` el motor son dos modelos estáticos **Blink** (`model2vec-rs`, dimensión 256, f32), elegidos por el tipo de cada candidato:

| Modelo | Para | Carpeta en `~/.unicorn/models/` | Umbral alto |
|---|---|---|---|
| `blink-code-16M` | código y configuración (`run::is_code`) | `blink-code-16m` | 0,5 |
| `blink-multilingual-64M` | prosa, docs y web, en más de 100 idiomas | `blink-multilingual-64m` | 0,45 |

Los instala siempre el instalador (~318 MB). Si falta uno, su grupo sigue léxico con un aviso `SEMANTIC:`. potion (`potion-code-16M-v2`) fue el motor hasta v0.3.1 y se borró; Qwen y el reranker, antes.

## Compilación

`cargo build --release`. No hace falta compilador C/C++, CMake ni libclang.

## Cómo funciona

No hay indexación de vectores; la decisión fue que una búsqueda debe tardar segundos.

- **Por qué no hay índice de vectores:** se probó vectorizar todo un repo mediano (puchiapp) con Qwen: ~2.9 M tokens a ~1.35 s por fragmento en CPU, ~90 min estimados. Se canceló a los 19 min. Con Blink no se midió (punto 8 de [index.md](index.md)).
- **Límite que esto deja:** la vía semántica solo reordena lo que el léxico ya encontró. En el cambio `unicorn-context-eval`, en 5 de 13 preguntas el archivo decisivo quedaba fuera de los 30 primeros candidatos léxicos con la consulta en lenguaje natural; el agente lo compensaba reformulando con palabras del código (más búsquedas).

En la superficie de herramientas (`run/analyze.rs::engine`, `unicorn-salida-por-etapas` paso 03):

1. **Solo con palabras conceptuales:** corre si `--words` trae al menos 2 palabras que no son identificadores (sin `_`, sin CamelCase, solo letras, 3+ letras). Con nombres de código o regex el léxico ya acierta y el modelo solo sumaba espera (`NeuralOptions::lexical_only`).
2. **Consulta:** las palabras de `--words` en el orden en que las escribió la IA (`NeuralOptions::semantic_query`), no la bolsa de términos del léxico.
3. **Ventanas** (`apply_embeddings`): se vectorizan los 30 mejores candidatos léxicos, cada grupo con su modelo; si no hay suficientes de similitud alta (sobre el umbral de su modelo) para llenar la etapa alta (`max_candidates`), los 30 siguientes, hasta 3 ventanas (`MAX_WINDOWS`, 90 candidatos). Corta antes si vence el plazo. `admin eval` sigue con una sola ventana (`fill: None`).
4. **Texto de cada candidato** (`semantic::candidate_text`): ruta, símbolo, firma y la primera línea más las líneas alrededor de los términos que coincidieron (±1, hasta 320 caracteres); sin coincidencias en el cuerpo, las 2 primeras líneas. Hasta 256 tokens con code y 512 con multilingual (`Model::max_tokens`).
5. **Dos modelos, una lista:** los candidatos se ordenan por **similitud / umbral alto de su modelo** (`by_similarity`), nunca por coseno crudo (cada modelo tiene su escala). Se probó RRF entre los dos y se descartó: un README flojo quedaba a la par del mejor código. Esa lista se combina con el léxico por RRF. Los fragmentos sobre el umbral alto (`Retrieved::similar`) cuentan como relación: no se omiten aunque no compartan palabras.
6. **Web:** con 2+ palabras en la pregunta, el multilingüe da la similitud de los bloques al reducir una página (`distill::pick_with`) y el WSM ordena y descarta resultados ajenos con ella (`online.rs::by_relevance`, `UNRELATED_SIMILARITY` 0,2; ver [fuentes.md](fuentes.md)). Una pregunta en español encuentra párrafos en inglés.
7. **Relaciones de código** (`run/related.rs`): code decide si una definición llamada por lo mostrado entra al anexo `-- related:` sin compartir palabras con la consulta (ver [cli.md](cli.md)).

- **Calibración** (juego `bench/blink`, [bench-dev/blink.md](bench-dev/blink.md)): con Blink la evidencia sigue primera en las 10 preguntas de código y prosa, incluidas 2 en español sobre código; la web pasó de 5/9 a 7/9 hechos.
- **Carga del multilingüe:** 4,4 s → ~0,7 s quitando del tokenizador los ~30.000 tokens agregados no especiales (CJK y kana, `neural::without_added_words`); en texto latino las similitudes son idénticas.
- **Caché:** `semantic.db` junto al índice o, sin índice, en `~/.unicorn/tmp/` (`index::temp_state_dir`), con clave xxh3 del texto + modelo + dimensión. Es del cliente: el daemon solo calcula vectores.
- **Tope:** 15 s. Si se alcanza en la primera ventana, la búsqueda cae a léxico y avisa `SEMANTIC: timeout`.

## Daemon de embeddings

Cargar los modelos cuesta ~0,2 s (code) y ~0,7 s (multilingual) por proceso. El mismo binario, como `unicorn engine` (oculto), queda vivo unos minutos con los modelos cargados y las consultas le piden vectores (`engine.rs`).

- **Solo vectores:** recibe `(modelo, textos)` y devuelve vectores. No busca ni lee archivos: la búsqueda depende de la carpeta, el entorno y los permisos de quien llama.
- **Canal local, por usuario:** named pipe `unicorn-engine-<hash del home>` en Windows (`FIRST_PIPE_INSTANCE`, sin clientes remotos); `<home>/run/engine.sock` en Unix, en una carpeta 0700 (un socket huérfano se borra si nadie responde). Protocolo: `u32` + JSON, vectores en `f32` LE. Crate `interprocess`.
- **Instancia única:** el canal es el candado. El cliente se conecta; si no hay nadie, lanza el daemon (sin ventana en Windows, con las manijas estándar no heredables para no colgar a quien lee la salida) y lo espera hasta 8 s; si no llega, carga en su proceso.
- **Vida:** `engine_idle_minutes` en `config.toml`: por defecto 2, máximo 10, `0` = sin daemon. Cada pedido renueva el plazo.
- **Versión:** cada pedido lleva la del binario (versión + tamaño y fecha del ejecutable); si no coincide, el daemon termina y el cliente sigue solo.
- **Respaldo:** cualquier falla (canal, sandbox que bloquea procesos de fondo, daemon caído o lento; los named pipes no tienen tiempos de espera, así que cada pedido corre en un hilo con tope de 20 s) → el cliente calcula en su proceso. La salida es idéntica con y sin daemon (medido).
- **Medido:** prosa y web de ~0,85 s a ~0,1 s; la primera consulta cuesta como sin daemon.
- El instalador lo cierra (`unicorn engine --stop`) antes de reemplazar el binario y al desinstalar.

El código está en `neural.rs` (configuración, `Model`, `Blink`, `Engines`, `similarities`, `embed`, `retrieve`), `engine.rs` (daemon) y `semantic.rs`.

## Configuración

- `<home>/config.toml` (opcional; el instalador no lo escribe): `semantic_candidates` (30), `semantic_timeout_s` (15) y `engine_idle_minutes` (2; 0–10). Una clave desconocida o un valor fuera de rango es un error.
- `unicorn admin status` muestra `SEMANTIC: blink …` (los dos modelos o por qué falta uno) y `ENGINE: running (pid, models, closes in N s)`, `stopped` u `off`.
- `unicorn admin similar QUERY [PATH] [--page] [--candidates]` muestra la similitud, el modelo y el texto de cada candidato (calibración); `admin page FILE [Q] --url` reduce una página guardada.
- `admin eval --mode text` es la línea de base sin motor.
- Cada modelo tiene un `manifest.json` (repo, revisión, tamaños y sha256).

Detalle histórico: pasos [11](../archived/2611282000-unicorn-mvp/11-embeddings-reranker.md) y [12b](../archived/2611282000-unicorn-mvp/12b-potion.md) (potion), spec [unicorn-blink](../archived/2612031917-unicorn-blink/spec.md).
