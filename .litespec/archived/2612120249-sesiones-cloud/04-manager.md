# 04 · Pestaña Sesiones Cloud

**Resultado.** Desde Memorias › Sesiones Cloud la persona activa la nube, carga y prueba claves, ordena proveedores y ve sus pausas y cupos.

**Requiere del 03:** `[sessions_cloud]`, catálogo de `cloud/`, pausas `sessions:<nombre>` y `last_run.engines`.

## Contexto

`Memory.svelte` tiene dos pestañas (`Tabs`, `app.takeTab`). Las acciones de Memorias se guardan en el momento, sin el «Aplicar cambios» de Servicios API: Sesiones Cloud hace lo mismo y no toca el `draft` compartido. `ProviderRows.svelte` mezcla la fila reordenable con las reglas de la web; se extrae la fila, no las reglas. Servicios API no tiene «Probar conexión».

## CLI para el Manager (`unicorn memory …`, JSON)

- `sessions-cloud`: activado, y por proveedor en orden: modelo recomendado, alternativa, modelo elegido, si está activo, qué le falta (`key`, `account` o nada), intervalo y pausa con motivo y vencimiento.
- `sessions-cloud-test --provider NOMBRE`: un pedido real con un **texto fijo de prueba**, nunca una conversación. Devuelve si anduvo, ms y el código del fallo. Si anduvo, levanta la pausa; si falló, no castiga.
- `sessions-cloud-resume --provider NOMBRE`: levanta la pausa.

La clave nunca viaja por argumentos: se guarda en el almacén y la CLI la lee de ahí.

## Manager (Go)

Archivo nuevo `installer/sessions_cloud.go`:

- Fichas visibles (nombre, ayuda en español e inglés, cupo, nota de privacidad, enlace para obtener la clave, id de la clave). Las condiciones pueden cambiar: cada cupo se muestra como referencia y enlaza a la página oficial.
- Operaciones: estado, activar o desactivar la nube, guardar proveedor (clave, cuenta, modelo), activar o desactivar un proveedor, cambiar el orden, borrar la clave, probar.
- Escribe con `updateUnicornConfig`, conservando el resto del archivo. Guardar una clave nueva levanta la pausa de ese proveedor.
- Toda operación de activación verifica en Go que `[sessions] enabled` sea verdadero: no alcanza con deshabilitar el botón.
- `previewUninstall` y `uninstall` incluyen estas claves. `SessionsDisable` no toca la sección ni las claves.

| Proveedor | Obtener clave | Nota propia |
|---|---|---|
| Cloudflare | `https://dash.cloudflare.com/profile/api-tokens` | Pide también el Account ID. Token con permiso de Workers AI |
| Groq | `https://console.groq.com/keys` | — |
| Z.AI | `https://z.ai/manage-apikey/apikey-list` | — |
| Google AI Studio | `https://aistudio.google.com/apikey` | Puede usar el contenido para mejorar sus productos, con revisión humana |
| OpenRouter | `https://openrouter.ai/settings/keys` | El modelo gratuito lo sirve Google |
| NVIDIA | `https://build.nvidia.com/settings/api-keys` | Servicio de prueba: pide no enviar datos personales o confidenciales |

Verificar cada enlace al implementar.

## Interfaz

Componente `SessionsCloud.svelte` y una fila común extraída de `ProviderRows.svelte` (asa de arrastre, flechas del teclado, estado, pausa, «Obtener clave»). Servicios API conserva su comportamiento.

**Sin memoria activa:** la pestaña se ve deshabilitada con «Primero activá la memoria de sesiones» y un acceso a Sesiones. Si ya había proveedores configurados, dice que se conservan.

**Cabecera:** interruptor general, apagado por defecto. Al encenderlo se pide confirmación con el texto completo:

> **Las conversaciones salen de tu equipo.** Los fragmentos se envían al proveedor activo y quedan sujetos a sus condiciones de privacidad, almacenamiento y entrenamiento. Unicorn oculta las claves que reconoce, pero puede no detectar todo. El modelo local es más privado: no envía nada.

Aviso permanente:

> Las API gratuitas dependen de cada proveedor y están sujetas a sus condiciones. Usá una cuenta sin facturación: con una cuenta paga, el proveedor podría cobrarte.

**Proveedores:** activos arriba y reordenables; inactivos debajo, sin asa. Cada fila muestra modelo, cupo de referencia, estado y pausa con motivo. Última fila fija, no movible: **«Modelo local · siempre disponible, última opción»** con el nombre del modelo instalado.

**Editar:** clave oculta, Account ID solo en Cloudflare, modelo solo si hay alternativa, nota de privacidad y los botones Guardar, Probar conexión y Quitar clave. Probar guarda antes lo escrito. El resultado dice qué pasó: «Funciona (1,8 s)», «Clave rechazada», «Sin cupo hasta…», «No respondió en 10 s». Durante la prueba solo se deshabilita lo que no se puede hacer a la vez.

**En Sesiones:** la última corrida muestra cuántos bloques hizo cada motor. Con la nube activa, los textos dejan de afirmar que nada sale del equipo.

Textos en español rioplatense e inglés, con la apariencia actual de la app.

## Tareas

- [x] Comandos de la CLI con pruebas de su JSON.
- [x] `sessions_cloud.go`, regenerar los bindings de Wails y sumar las claves a la desinstalación.
- [x] Extraer la fila común y crear la pestaña, el diálogo y el aviso.
- [x] Textos de `sessions_cloud.*` en Avanzado.
- [x] Documentar en `instalador.md`, `estado.md` (claves y sección), `memoria.md`, `index.md` (cerrar «Otros motores para la memoria de sesiones» e incluir la nube en «Qué usa LLM») y los README.

## Aceptación

- Con la memoria apagada, llamar directo al servicio para activar la nube devuelve un error y no escribe nada.
- Activar, ordenar `groq, cloudflare`, desactivar la memoria y reactivarla conserva orden, claves y modelo.
- Guardar una clave de Groq acá no cambia la de Servicios API, y al revés.
- Desactivar un proveedor conserva su clave; «Quitar clave» la borra solo a él y lo desactiva.
- Cloudflare sin Account ID queda como incompleto y no recibe pedidos.
- Probar con clave rechazada informa el motivo sin castigar; con éxito levanta la pausa.
- Reordenar con arrastre y con teclado guarda el mismo orden que después usa la corrida.
- Si el almacén seguro no responde, muestra el error y no da por borrada ninguna clave.
- `npm run check`, `npm run build` y las pruebas de Go pasan. Revisión visual en claro y oscuro, en ambos idiomas.

## Resultado

Estado `done` (12 de diciembre de 2026). Revisado en la ventana con datos de prueba, en claro y oscuro, en español; en inglés no se miró en pantalla.

- La pausa de un proveedor se muestra en su fila; el resultado de la prueba dice el motivo.
- Agregado: la barra de la ventana deja de decir «Solo local» con la nube activa, y reactivar la memoria avisa si la nube quedó encendida.
- Enlaces: todos responden salvo `z.ai/manage-apikey/apikey-list` (sin respuesta) y el de Cloudflare (403 a un pedido sin navegador). Falta abrirlos a mano.
