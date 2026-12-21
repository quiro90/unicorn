# 06 Verificación y docs

**Estado:** done (2026-12-04), salvo la prueba a mano del usuario en Windows.

**Resultado:** el cambio completo verificado y los docs vivos describen el estado nuevo (Blink, daemon, `Doc`/`distill`, reducción web, relaciones de código).

## Tareas

- [x] Verificación global de `spec.md` (Rust e instalador) en verde.
- [x] `bench-dev/blink.md` completo: base, blink, daemon, web, relaciones; con conclusiones cortas.
- [x] Docs:
  - [semantica.md](../../docs/semantica.md): Blink (dos modelos, elección por tipo, RRF entre modelos, umbrales y su calibración), daemon (`unicorn engine`, instancia única, vida, `engine_idle_minutes`, respaldo), caché;
  - [fuentes.md](../../docs/fuentes.md): `Doc`, extractores, `distill/`, limpieza, estructura, TextRank, MMR por vectores, dependencias de contexto, corte por caída, anclas y `web URL#ancla`, `charset`, JSON embebido;
  - [busqueda.md](../../docs/busqueda.md): anexo de relaciones de código y por qué no toca el ranking;
  - [cli.md](../../docs/cli.md): `config.toml` nuevo y cambios de salida;
  - [instalador.md](../../docs/instalador.md): dos modelos, tamaño, cierre del daemon al actualizar y desinstalar;
  - [index.md](../../docs/index.md): estado del punto de este cambio y lo que queda en los puntos 8 y 18;
  - `AGENTS.md`: "potion" → Blink en "Qué es" y en el mapa (`neural.rs`).
- [x] Skill (`skills/unicorn/SKILL.md`) y `run::guide()` consistentes; test de tokens en verde.
- [ ] Prueba a mano del usuario en Windows (ver `spec.md`), anotada como reportada por el usuario.

## Aceptación

- Todo lo de "Aceptación general" de `spec.md` comprobado o anotado como pendiente con motivo.
- Ningún doc menciona potion salvo como historia.

## Hecho

- **Verificación global:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` limpio, `cargo test --workspace` (300 del núcleo, 42 de la CLI y de integración), `gofmt -l .` vacío, `go vet` y `go test` del instalador en verde.
- **Docs:** `semantica.md` reescrita (dos modelos, comparación por similitud calibrada y por qué no RRF, umbrales, carga sin tokens CJK, daemon, `engine_idle_minutes`, `admin similar`/`page`); `fuentes.md` con la reducción de páginas (`Doc`, `distill/`, limpieza, puntaje, TextRank, temas, contexto, anclas, `web URL#ancla`, repetidos entre resultados, `charset`, JSON embebido); `busqueda.md` y `cli.md` con el anexo `-- related:` y `related_tokens`; `cli.md` sin `--embed-model`, con `unicorn engine` y `admin similar`/`page`; `instalador.md` con los dos modelos y el cierre del daemon; `index.md` (puntos 4, 8, 9, 18 y 23); `AGENTS.md` (Blink, `engine.rs`, `distill/`). potion queda solo como historia.
- **Skill:** ya actualizada en el paso 04 (`(#anchor)` y `web URL#anchor`); el test de tokens (< 450, LF) en verde. `run::guide()` es la skill.
- **Aceptación general:**
  - código: el primer acierto no bajó en ningún paso (6/6 de código y 4/4 de prosa con la evidencia primera);
  - web: 5/9 → 7/9 hechos; **con más caracteres**, no menos (w02 pasó de un aviso a contenido, y cada sección lleva su ruta y su ancla): se aceptó por la regla del paso 04 (calidad antes que tokens, el tope de `[web]` sigue siendo el máximo);
  - daemon: salidas idénticas con y sin él, instancia única, plazo y `0` con tests;
  - anexo de relaciones: aparece en 3 de 6 preguntas de código, nunca con ruido después de los ajustes, dentro de 120 tokens.
- **Pendiente del usuario (prueba a mano en Windows):** instalar con el instalador, una consulta de código, una de prosa y una web, ver `ENGINE: running` en `unicorn admin status` y `stopped` a los 2 minutos, instalar encima con el daemon vivo y desinstalar. Linux y macOS: solo por los tests del CI.
- `~/.unicorn/models/potion-code-16m-v2` sigue en disco (descarga de la medición base): lo borra el usuario.
