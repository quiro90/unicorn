# 02 · Ruido conocido y agrupación

Requiere: 01

## Resultado

Para `Paths` y `Hits` grandes, sin tema, una salida reducida que conserva el orden original:

1. **Ruido conocido:** las rutas bajo carpetas excluidas (las de `run/exclude.rs`: `node_modules/`, `target/`, `.git/`, `dist/`…) se colapsan en una línea: `-- 3400 paths in node_modules/ (omitted)`.
2. **Agrupación:** si quedan más rutas que el presupuesto, se muestran por carpeta con su conteo y las primeras N de cada una, en el orden en que aparecieron.
3. Al final, el marcador de la salida completa (paso 04).

## Decisiones locales

- Sin tema no se reordena: el orden es el del comando, porque el script pudo haberlo elegido.
- Si después de reducir la salida no baja al menos un tercio, se devuelve la original (no vale la pena cambiarla).
- Los mensajes van en inglés y con el mismo estilo que `page.rs` (`-- …`).

## Tareas

- [ ] `after::reduce(shape, lines, budget) -> Option<String>` reutilizando `exclude` y el formato de `page`.
- [ ] Tests: 5.000 rutas con `node_modules/` colapsan; 300 rutas en 4 carpetas se agrupan; 60 rutas sin ruido no cambian (devuelve `None`).

## Aceptación

- `cargo test -p unicorn-core after` pasa con los tres casos.

Docs: pendiente (paso 07).
