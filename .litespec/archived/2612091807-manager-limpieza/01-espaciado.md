# 01 Operación: espaciado y avisos que no se pisan

Estado: done · Requiere: —

## Resultado

Al instalar (asistente) y al actualizar (Manager descargado), la operación se ve ordenada. La barra de progreso se ve completa. Entre progreso, porcentaje, registro, error, notas, próximos pasos y botones queda siempre la misma separación. El registro se lee alineado a la izquierda. El toast no tapa ningún botón. Los márgenes ya no se escriben como estilos en línea: los define una clase.

## Hallazgos (base `fcba23f`)

- **`views/Update.svelte`** usa `.intro` (`app.css`: columna flex con `align-items: center` y `text-align: center`). Dentro de esa columna:
  - `.progress-track` no tiene ancho propio y queda en 0: la barra no se ve.
  - `.log` y el `<pre>` de `NextSteps` heredan `text-align: center`: las líneas del registro y del bloque de hooks aparecen centradas.
  - El `.btn.primary` final no tiene margen: queda pegado al registro o a la última nota.
- **`views/Wizard.svelte`, paso 4 (Instalación):**
  - El `<Note>` de «Abrí una terminal nueva…» sigue directamente a `.log`, que no tiene margen: quedan pegados.
  - El `<p>` de error sigue al `.notice.error` de `OperationLog`, que solo tiene margen arriba: también quedan pegados.
  - Entre `Note`, que tiene `margin-bottom: 16px`, y `NextSteps`, que tiene `margin-top: 16px`, quedan 32px.
- **`components/OperationLog.svelte`:** el `<small>` del porcentaje toca el registro. El error lleva `style="margin:12px 0 0"`.
- **`components/NextSteps.svelte`:** cada `.notice` suma el `margin-bottom: 16px` global. Dentro de `.next` sobra.
- **`.toast`** (`app.css`) está fijo abajo a la derecha (`bottom: 20px; right: 24px`) con `z-index: 30`, por encima de `.modal-bg`, que tiene 20. Tapa:
  - el pie del asistente, «Abrir administrador» y «Reintentar», cuando la página llega al final;
  - el «Cerrar» de `OperationModal` cuando se copia un bloque (`NextSteps.copy` → `app.say`).
- **`.notice`** solo tiene margen abajo, así que cada vista lo compensa con estilos en línea:
  - `margin:…`: `ProviderRows.svelte` 153, 160, 166, 198 y 219; `Wizard.svelte` 106, 113, 122, 123, 125 y 179; `Installed.svelte` 124, 126, 140, 142 y 181.
  - `margin-top:14px` entre tarjetas: `Home.svelte` 43, `Memory.svelte` 153 y 193, `Sessions.svelte` 241, 248 y 281, `Stats.svelte` 72.
  - `Settings.svelte` 82: `color:var(--red)`.
  - Los `style="width:…"` y `height:…%` que dependen de datos (barras, `split`) son legítimos y se quedan.

## Decisiones

- **Una sola columna para la operación.** `OperationLog` envuelve todo en `<div class="operation">` (`display: grid; gap: 12px`), y `NextSteps` y el botón final van dentro o a continuación con el mismo `gap`. Dentro de `.intro`, la clase `.operation` ocupa todo el ancho (`align-self: stretch; width: 100%`) y alinea el texto a la izquierda. El título y las versiones siguen centrados.
- **`.notice` sin margen propio.** El espacio lo da el contenedor:
  - una clase `.stack` (`display: grid; gap: 14px`) para la secuencia de tarjetas de una página;
  - el `gap` de `.operation`;
  - en `.wizard-panel`, `display: grid; gap` para sus hijos directos.
  
  Se revisa cada uso de `.notice` y `<Note>` para que ninguno quede pegado. Si una vista necesita un margen puntual, va en su `<style>`, no en línea.
- **Toast arriba, centrado, debajo de la barra de título** (`top: 56px; left: 50%; transform: translateX(-50%)`). Ahí no tapa ningún pie, ni de página ni de diálogo. Durante 3,5 s puede cubrir el eyebrow de la página, pero eso es preferible a tapar un botón. *Decisión propuesta: si el usuario prefiere otra ubicación, se cambia solo esta regla.*
- Estilos en línea con margen o color fijo → clases. `<small style="margin-top:14px">` del asistente y similares pasan a una regla de su componente.

## Tareas

- [x] **`app.css`:**
  - `.notice` sin `margin-bottom`.
  - Nuevas: `.stack`, `.operation` y `.intro .operation`.
  - `.wizard-panel` con `gap` entre sus hijos.
  - `.toast` arriba al centro.
  - Quitar las reglas que queden sin uso.
- [x] **`OperationLog.svelte`:** envolver en `.operation`. El porcentaje y el error pasan a ser hijos del grid, sin `style`.
- [x] **`NextSteps.svelte`:** usar el `gap` en lugar de los márgenes. El `<pre>` alineado a la izquierda.
- [x] **`Update.svelte`:** el bloque de operación (registro, próximos pasos, error de apertura y botón) dentro de `.operation`. Comprobar los tres estados: antes, durante y después (con y sin archivos restablecidos).
- [x] **`Wizard.svelte`:**
  - Paso 4: la nota, el `<p>` de error y `NextSteps` dentro del grid.
  - Pasos 0–3: reemplazar los `style` de las líneas 106, 113, 122, 123, 125 y 179.
- [x] **`OperationInline.svelte` y `OperationModal.svelte`:** comprobar que siguen bien con `.operation`. `OperationInline` ya tiene `gap`.
- [x] **Vistas del administrador** (`Home`, `Memory`, `Sessions`, `Stats`, `Installed`, `ProviderRows`, `Settings`): reemplazar los `style` con margen o color fijo por `.stack` o una clase local.
- [x] Buscar los estilos en línea que queden (`grep 'style="' src`): solo deben quedar los que dependen de datos.

## Aceptación

- Requerido: `npm run check && npm run build` sin errores ni avisos.
- Requerido: `grep -rn 'style="' installer/frontend/src` devuelve solo anchos y altos calculados.
- Prueba del usuario en la app:
  - **Actualizar** desde un Manager descargado: la barra se ve, el registro se lee a la izquierda y hay separación pareja hasta el botón.
  - **Instalar desde cero** hasta «¡Tu unicornio está listo!»: la nota, los próximos pasos y el pie no se tocan.
  - **Copiar un bloque de hooks:** el toast aparece arriba y no tapa nada.
  - **Aplicar cambios** desde el administrador (diálogo): igual que antes.

## Desvíos del plan (decididos al aplicar)

- **`.notice` conserva su `margin-bottom`.** Más de 25 usos a nivel de página (Agentes, API, Instalados, Avanzado) dependen de él. Por eso no se quitó: lo anulan los contenedores con `gap`, con la regla `.stack > *, .operation > * { margin: 0 }` y `margin: 0` local en `NextSteps` y `OperationInline`.
- **Bloques seguidos de una página:** en lugar de envolver cada vista en `.stack`, una sola regla `.inner > :is(.grid, .card) + :is(.grid, .card) { margin-top: 14px }` reemplaza los `margin-top:14px` de Home, Stats, Memory, Sessions e Installed. `.stack` queda para grupos anidados: `ProviderRows` y el paso 2 del asistente.
- **`OperationLog` recibe `children`.** Lo que la vista suma (error, nota, próximos pasos) va dentro de la misma columna `.operation`. En `Update`, sin registro que mostrar, `NextSteps` va en un `.operation` propio.
- **Márgenes puntuales:** `.section-title:first-child` y `.wizard-panel > p:last-child` sin margen. Los márgenes que quedan son locales (`Installed`, `Settings`, `Wizard`, `ProviderRows`).

## Resultado de checks

- `npm run check`: 0 errores y 0 avisos (181 archivos). `npm run build`: ok (2026-12-09).
- `grep -rn 'style="' src | grep -v 'style="width:\|style="height:'`: sin resultados.
- Prueba visual en la app: pendiente, la hace el usuario (pasos en Aceptación).

Docs: none. Es estilo interno del Manager; no cambia ningún flujo que documenten las notas vivas.
