# 07 Verificación en vivo con y sin API inteligentes

Estado: excluido del alcance (2026-12-10) · decisión del usuario: «Pasarlo y archivar». Queda en «Pendientes abiertos» de `docs/index.md` (Modelos de las API).

## Resultado

Una tabla con los mismos comandos `unicorn web` corridos con las API inteligentes y los motores de pago activos, y sin ellos. Muestra qué aporta cada camino, cuánto tarda y si la cadena de respaldo funciona. Cierra el «Sin verificar» de `fuentes.md` («las API inteligentes y los motores de pago se probaron con servidores en 127.0.0.1…»).

## Hallazgos

- El 2026-12-10 no había claves `unicorn` en el Administrador de credenciales ni en variables `UNICORN_KEY_*`: la desinstalación las borró junto con `~/.unicorn`. Por eso no se pudo probar.
- Las claves viven en el almacén del sistema (`keys::resolve`: variable de entorno y después `keyring`). Son globales y no dependen de `UNICORN_HOME`.

## Decisiones

- **Cómo se compara:**
  - con claves: la instalación normal;
  - sin API: una `UNICORN_HOME` cuyo `apis.toml` no se puede leer (una carpeta con ese nombre). Según `fuentes.md`, eso apaga todas las API y los motores de pago, y la búsqueda integrada sigue. No hace falta borrar claves.
- **Batería** (la misma en las dos variantes):
  - búsquedas: las 6 de la tabla del paso 05, más `qué formatos admite el header Retry-After` y `Godot 4.3 headless audio driver dummy`;
  - páginas: `web https://www.rfc-editor.org/rfc/rfc9110.html#section-10.2.3` y `web https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Retry-After "formats"`.
- **Qué se anota por comando:**
  - tiempo;
  - proveedor que respondió (`-- answer (proveedor)`) o motores;
  - si las citas son primarias (RFC, documentación oficial);
  - caracteres;
  - si responde la pregunta (sí, parcial o no, con una línea de motivo).
- **Fallas de la cadena:** si un proveedor da error o se pasa de tiempo, se anota cuál y si el siguiente tomó el relevo. No se fuerzan fallas con claves inválidas en la instalación del usuario.
- **Costo:** cada búsqueda con API consume crédito del usuario. Antes de correr la batería se le pide confirmación con la cantidad de búsquedas (8 con API, más las páginas, que no usan API).

## Tareas

- [ ] Confirmar con el usuario la reinstalación, las claves cargadas y el costo de la batería.
- [ ] Correr la batería con y sin API; anotar la tabla.
- [ ] Si algo falla en Unicorn (formato de respuesta, cadena, citas), anotarlo como hallazgo. Se arregla en un paso nuevo de este spec o en otro spec, según el tamaño, decidiendo con el usuario.
- [ ] Docs:
  - `fuentes.md`, «Sin verificar»: quitar o acotar la línea de las API según lo probado, con fecha;
  - `index.md`, «Pendientes abiertos»: cerrar o acotar «Modelos de las API» (probar `gpt-6-luna` y Perplexity `effort: "fast"` con claves reales), que esta batería cubre si esas claves están cargadas.

## Aceptación

- La tabla completa en «Resultado de checks», con el proveedor que respondió en cada búsqueda con API.
- Sin API, al menos la mitad de las búsquedas trae resultados (efecto de 04 y 05).

## Resultado de checks

No se corrió. `fuentes.md` sigue con «Sin verificar» sobre las API, que es lo correcto.

Docs: none (el pendiente va a `index.md`).
