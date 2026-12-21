# 03 · Tema y ranking con confianza

Requiere: 02

## Resultado

Si hay un tema claro, `Paths` y `Hits` se rankean como hoy en `unicorn rg`/`find`: `-- high relevance` arriba y el resto resumido. Sin tema o con poca confianza, queda en el nivel 2.

## De dónde sale el tema (en este orden)

1. **El comando:** patrones literales (`-Pattern`, `grep X`, `-like '*X*'`, `-Filter`) y palabras de las rutas literales del script. Se extraen con `run/words.rs`, sin parsear el script entero.
2. **La conversación:** el último mensaje del usuario en `transcript_path` (si el evento lo trae), leído con el lector de `memory/sessions/transcript.rs`. Solo texto del usuario y de la IA, como en la memoria de sesiones.
3. **La salida no aporta tema:** solo agrupa (paso 02). Lo raro de una lista puede ser justo lo buscado.

## Regla de confianza

- Se rankea solo si el mejor grupo de puntajes se separa del resto (umbral sobre la diferencia, como el corte de `-- high relevance` en `page.rs`). Si los puntajes están parejos, Unicorn no sabe nada: nivel 2.
- Con tema solo de la conversación (sin palabras en el comando), el umbral es más alto.

## Tareas

- [ ] `after::topic(command, transcript) -> Intent` con `words` y el lector de transcript.
- [ ] Ranking con `analyze::rank_paths` (`Paths`) y el análisis de fragmentos de `analyze` (`Hits`), más Blink si el daemon está cargado.
- [ ] Tests: `Select-String -Pattern decode` sobre 300 archivos sube los que más coinciden; sin patrón y con un transcript que pide «opencode», sube las rutas de opencode; puntajes parejos → nivel 2.

## Aceptación

- `cargo test -p unicorn-core after` pasa con los tres casos.

Docs: pendiente (paso 07).
