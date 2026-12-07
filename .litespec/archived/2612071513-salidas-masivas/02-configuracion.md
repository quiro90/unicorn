# 02 · Dos multiplicadores en la configuración

Requiere: —

## Resultado

Dos opciones nuevas en `[output]` de `unicorn.toml`, con rangos en `config::BOUNDS` (el Manager las muestra en opciones avanzadas con esos rangos):

```toml
[output]
massive_trigger = 9    # salida «masiva» desde 9 × el tope normal (4 a 12)
massive_factor = 2.5   # techo en ese caso: 2,5 × el tope normal (2 a 4, pasos de 0,5)
```

## Decisiones locales

- Son multiplicadores, no tokens: si el usuario baja `total_tokens` a 300, el disparador queda en 2700 y el techo en 750.
- Fuera de rango, se usa el límite más cercano, como el resto de `BOUNDS`.
- `massive_factor` acepta solo pasos de 0,5; otro valor se redondea al paso más cercano.

## Tareas

- [ ] Campos en `OutputLimits`, valores por defecto y entradas en `BOUNDS`.
- [ ] `fn massive_budget(base, raw_tokens, limits) -> usize` con la rampa del spec (en el núcleo, para que la usen `after` y la web).
- [ ] Si el Manager necesita el paso de 0,5 en su control, ajustarlo.
- [ ] Tests: valores por defecto, rangos, redondeo y la rampa (bajo 2×, en el medio, desde el disparador).

## Aceptación

- `cargo test -p unicorn-core config` pasa; el Manager muestra las dos opciones.

Docs: pendiente (paso 06).
