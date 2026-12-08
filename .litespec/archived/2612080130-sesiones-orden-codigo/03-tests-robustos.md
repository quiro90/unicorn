# 03 · Tests que prueban propiedades, no cantidades de lecturas

## Resultado

- **Recursos con valores:** `no_resources(cfg, free_ram, power)` recibe la alimentación ya leída. `run` lee `(deps.signals)()` una sola vez para eso; las tandas leen las suyas en el momento. Así el test de batería baja no depende de cuándo se llama a `signals`.
- **Regreso a mitad**, sin contar lecturas: las señales dicen «ausente» hasta que el servidor falso recibió N pedidos (`fake_server` ya devuelve los cuerpos recibidos), y «presente» desde ahí. Se comprueba que se guardan exactamente los bloques pedidos hasta ese momento (el que estaba en curso termina) y que no empieza otro.
- **Tope de minutos**, sin contar lecturas: dos casos de borde con reloj fijo.
  - Reloj fijo en `max_minutes`: la tanda base no empieza ningún bloque; todo queda pendiente y el modelo igual se levantó una vez.
  - Reloj fijo en 0: procesa hasta `max_blocks`.
- `load_ms` y `blocks_ms` se prueban con un reloj que avanza **una cantidad fija por pedido recibido** (leyendo el `fake_server`), y no por lectura.

## Tareas

- [ ] `no_resources` con parámetros; `run` lee las señales una vez.
- [ ] Reescribir `when_the_person_returns_the_run_stops_between_blocks` y `the_base_round_stops_at_its_minutes` como arriba. Un helper `fake_signals_after(requests, n)` en `test_support.rs` si se repite.
- [ ] Prueba de robustez: agregar a mano una lectura extra de `signals` y otra de `clock` en `process`, comprobar que los tests siguen pasando y quitarlas.

## Aceptación

- Ningún test de `sessions` cuenta lecturas de `clock` o `signals`.
