# 06 · Avanzado: un solo helper para lo cambiado de sesiones

## Resultado

En `installer/frontend/src/views/Advanced.svelte`, `newInterval`, `newBudget` y `newWhileAway` repiten el mismo patrón: el valor del borrador si existe y es distinto del guardado; si no, `null`. Se reemplazan por:

```ts
type SessionsField = 'interval' | 'budget' | 'whileAway'
// el valor del borrador si cambió respecto de lo guardado; si no, null
function changed<K extends SessionsField>(key: K) { ... }
```

- `changes` cuenta los campos cambiados con `SESSION_FIELDS.filter(...)`.
- `save` recorre una tabla `{campo → método de ManagerService}` en vez de tres `if` iguales: el intervalo reprograma la tarea, el tope y la opción escriben `[sessions]`, y los tres limpian su borrador al guardar.
- La fila del interruptor «Seguir procesando cuando no uso la PC» pasa a un snippet `toggleRow`, como `choice`, para que la tarjeta se lea como una lista de filas parejas.

## Tareas

- [ ] `changed`, la tabla de guardado y `toggleRow`; mismo comportamiento.
- [ ] `npm run check` y `npm run build`.
- [ ] Prueba manual en el Manager (la corre el usuario): cambiar las tres opciones, guardar, descartar.

## Aceptación

- Ninguna de las tres reglas «cambió / guardar / limpiar» aparece escrita más de una vez.
