# 04 · Salida completa a pedido

Requiere: 02

## Resultado

Cuando Unicorn reduce una salida, guarda la original y termina con un marcador que dice cómo leerla:

```
-- full output (12,400 lines): unicorn cat <ruta>:1-200
```

La IA la pide con un `unicorn cat` común, que ya admite rangos de líneas y `--words`.

## Decisiones locales

- Se guarda en una carpeta temporal de Unicorn (`UNICORN_HOME/after/`, ver [estado.md](../../docs/estado.md)), un archivo por salida. Los que tienen más de 24 h se borran al escribir uno nuevo.
- La salida puede traer datos sensibles, igual que el historial del agente. Los archivos quedan en el perfil del usuario y se borran a las 24 h. *A decidir con el usuario:* si esto alcanza o si conviene no guardar y que el marcador sugiera volver a correr el comando.

## Tareas

- [ ] `after::store(output) -> PathBuf` con la limpieza por antigüedad (con `Store` inyectado, para testear).
- [ ] Marcador al final de toda salida reducida.
- [ ] Tests: guardar, leer con el rango del marcador y borrar los viejos (home temporal).

## Aceptación

- `cargo test -p unicorn-core after` pasa; `unicorn cat` sobre la ruta del marcador devuelve las líneas originales.

Docs: pendiente (paso 07).
