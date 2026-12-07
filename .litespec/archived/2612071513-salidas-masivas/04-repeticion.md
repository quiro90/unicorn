# 04 · Un comando repetido recibe lo no mostrado

Requiere: 03

## Resultado

Una tabla de corto plazo recuerda las salidas recortadas de los últimos 15 minutos. Si llega un comando muy parecido con una salida parecida, Unicorn entrega lo que no mostró la vez anterior, empezando por lo más relevante, con una línea de aviso:

```
-- same output as 3 min ago; showing the 180 paths not shown before
```

## Decisiones locales

- Una fila por salida recortada: fecha y hora, comando normalizado, cwd, ruta de la salida completa e **índices** de lo entregado (no el texto). Los descartados son todo lo demás de la salida completa: no se guardan aparte.
- «Muy parecido»: el mismo cwd y el mismo comando normalizado (espacios y comillas), o los mismos patrones (`command_patterns`) y las mismas carpetas nombradas. «Salida parecida»: tamaño dentro de ±10 %.
- Si ya se mostró todo lo relevante, la tercera vez se entrega la salida tal cual hasta el techo masivo, con su aviso.
- Las filas de más de 15 minutos se borran al escribir. El archivo va en `tmp/` (ver [estado.md](../../docs/estado.md)); sin texto de la salida.
- Solo para el `post-tool`.

## Tareas

- [ ] `after/recent.rs`: leer, comparar, guardar y limpiar (con `Store` inyectado, para testear).
- [ ] `reduce` consulta la tabla antes de armar la página y la actualiza después.
- [ ] Tests: repetido dentro de 15 min (lo no mostrado); pasados 15 min (salida normal); comando distinto (salida normal); tercera vez (tal cual hasta el techo).

## Aceptación

- `cargo test -p unicorn-core after` pasa.

Docs: pendiente (paso 06).
