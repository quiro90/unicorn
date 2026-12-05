# 07 · Medición y documentación

## Medición (liviana; lo largo solo si el usuario lo pide)

- [ ] `unicorn admin sessions-eval` (el prototipo del paso 00, ya sobre el código final): mismas sesiones y planilla, con el modelo elegido. Tiene que repetir los umbrales de la puerta.
- [ ] Tiempos: corrida sin cambios (< 1 s), por bloque, por lote; RAM máxima de `llama-server`; `recall` (< 100 ms con Blink cargado).
- [ ] Ajustar con datos: umbrales de segmentación, coincidencia y unión; pesos y vida media del interés; tamaño de lote.
- [ ] Una semana de uso real del usuario: temas creados, rechazos por cita, tamaño de la base, cuántas veces salió la línea de inicio.
- [ ] Resultados en `bench/dev/sesiones.md`.

## Documentación (en el mismo cambio, lo mínimo)

- [x] `AGENTS.md`: "Sin LLM propios" pasa a "sin LLM en caliente; la memoria de sesiones, opcional, usa un modelo local en segundo plano"; mapa con `memory/` ampliado.
- [x] `.litespec/docs/memoria.md`: sección Memoria de sesiones (flujo, base, interés, `recall`, Manager).
- [x] `.litespec/docs/index.md`: punto 28 actualizado y principio del documento.
- [x] `.litespec/docs/instalador.md`: activación, `llama-server`, modelos y tarea programada.
- [x] `.litespec/docs/cli.md`: `recall` y `[sessions]` en `unicorn.toml`.
- [x] `skills/unicorn/SKILL.md` (paso 05).

## Verificación

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd installer/frontend && npm ci && npm run check && npm run build
cd installer && gofmt -l . && go vet ./... && go test ./...
```

**Aceptación.** Los umbrales de la puerta se repiten con el código final, los tiempos están dentro de lo pedido y los docs describen lo que hay.
