# 05 — Documentación, verificación y prueba manual

## Documentación (en el mismo cambio)

- `.litespec/docs/hook.md`: Hermes y OpenClaw en «Qué responde» (formato de cada uno) y en «Qué escribe el Manager». Límites:
  - Backends o hosts remotos no se reescriben.
  - Hermes necesita aprobar el hook (D1).
  - OpenClaw sin post-tool si D4 lo confirma.
- `.litespec/docs/instalador.md`: los dos agentes, sus perfiles (dónde se buscan y con qué variables), la skill por perfil, el YAML de Hermes, el plugin de OpenClaw y los avisos.
- `.litespec/docs/estado.md`: los archivos que escribe el Manager fuera de `~/.unicorn`: `<perfil>/config.yaml` (solo entradas de Unicorn), `<perfil>/skills/unicorn/` y `<perfil>/extensions/unicorn/`.
- `.litespec/docs/index.md`, «Pendientes abiertos»:
  - Prueba manual en Hermes y OpenClaw reales.
  - Hermes en Windows.
  - Memoria de sesiones de ambos (spec aparte).
  - Identidad de sesión con gateway, si el paso 00 no encontró variable.
  - Mediciones de costo del hook.
- Se quita lo que quede viejo, por ejemplo listas de agentes soportados que no los nombren.

## Verificación

Lo de «Verificación» en `spec.md`, todo en verde. Se informa el resultado real, también si algo falla.

## Prueba manual

Requiere instalar Hermes y OpenClaw. **Se pregunta antes**: nombre, origen y tamaño.

1. Elegir el agente y dos perfiles en la ventana, e instalar.
2. Revisar los archivos escritos.
3. Abrir una sesión y probar:
   - Un `grep` por terminal sale reescrito.
   - Una búsqueda nativa se niega con su comando de Unicorn.
   - Una salida grande se achica, si aplica.
   - La guía llega una sola vez.
4. Desmarcar un perfil: no queda ningún residuo.
5. Desinstalar: la vista previa lista todo y no queda ningún residuo.

Estado: documentación y verificación done; prueba manual pendiente (requiere instalar Hermes y OpenClaw, con permiso).
