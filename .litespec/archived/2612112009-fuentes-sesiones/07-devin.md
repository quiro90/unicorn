# 07 · Leer conversaciones de Devin Local

**Resultado.** Las conversaciones locales verificables de Devin Local se consultan por proyecto. Requiere de 02 el origen «sesión dentro de una base».

**Bloqueo.** No está comprobado que la variante que integra el Manager use el almacén descrito para la CLI. Se necesita un ejemplo verificable del cliente objetivo o documentación oficial. Si solo se confirma otra variante, registrar la diferencia y mantener pendiente la cobertura.

## Hipótesis por verificar

- Almacenes `sessions.db` y `transcripts/<id>.json` bajo `devin/cli/`.
- Raíces `%APPDATA%/devin/cli/`, `~/.local/share/devin/cli/` y `~/Library/Application Support/devin/cli/`.
- Referencia de terceros: [diferencias entre almacenes](https://github.com/Icaro0310/devin-internals-spec). Solo se comprobó que el repositorio existe; falta contrastar su contenido. El lector de referencia citado antes devolvió 404 el 11 de diciembre de 2026 y se retiró.

## Tareas

- [ ] Confirmar cliente, versión, rutas y esquema con la evidencia obtenida. No extrapolar de la CLI a la interfaz Desktop.
- [ ] Validar directorio, sesión, cadena de mensajes y qué cambia al terminar la transcripción. Si el mismo turno existe en la base y en la transcripción final, entregar su ID o vínculo común.
- [ ] Omitir ramas de reintento descartadas solo cuando el cliente las identifique.
- [ ] Documentar formato confirmado, plataformas probadas y límites en `.litespec/docs/memoria.md` e `index.md`.

## Verificación requerida

- [ ] Aplicar la matriz del índice. Pasar de sesión en curso a transcripción terminada con un turno nuevo: el tramo común se extrae una vez y el turno posterior se conserva.
- [ ] Sin el cliente instalado, los demás lectores y la exploración de archivos no cambian.

**Hallazgo** (12 de diciembre de 2026). El [relevamiento de terceros](https://github.com/Icaro0310/devin-internals-spec) describe dos almacenes: la CLI usa `cli/sessions.db` y la aplicación de escritorio `User/acp-messages/<id>.db`. La hipótesis de este paso solo cubre la CLI. No se implementó nada.

**Cierre.** Excluido al archivar el spec; las tareas quedan sin hacer. Para retomarlo en un spec nuevo: conseguir una muestra con autorización del usuario o documentación oficial.
