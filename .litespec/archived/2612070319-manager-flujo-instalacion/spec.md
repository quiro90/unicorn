# Unicorn Manager · Instalación desde un binario local y mensajes de resultado

Estado del cambio: **done** (2026-12-07). Explore confirmado el 2026-12-07. Implementación de los pasos 01–05 en el árbol de trabajo. Ajuste del 2026-12-07 («Permitir reinstalar»): una versión instalada ilegible ofrece Reinstalar. Archivo autorizado el 2026-12-07 («archiva el spec porfa si hay problemas te aviso»).

## Objetivo y acuerdo

Una persona que abre Unicorn Manager debe poder anticipar qué hará su botón principal, saber cuándo quedó guardada su clave y recuperarse de un error sin repetir una operación ya terminada. El pedido del 7 de diciembre prioriza ajustes puntuales sobre el flujo existente y autoriza preparar este LiteSpec detallado («ok hagamos un litespec detallado»).

- Sin instalación, el ejecutable abre el asistente de instalación limpia. Con instalación detectada, un ejecutable externo ofrece **Reinstalar** si trae la misma versión y **Actualizar** si trae una superior. Si trae una inferior, informa la versión instalada y bloquea el reemplazo. Al terminar la primera instalación, **Abrir administrador** abre el Manager instalado.
- Tanto al actualizar como al reinstalar, se conservan las preferencias personalizadas si su configuración sigue usando un formato válido. Si el formato cambió y la configuración afectada resulta incompatible, se recrea con los predeterminados de la versión entrante. Las claves API guardadas en el almacén del sistema se conservan en ambos casos.
- El texto vacío o compuesto por espacios conserva el secreto existente. Para agregar o reemplazar una clave hay que ingresar un valor. El mismo diálogo permite editar modelo o URL con la credencial existente y reutilizar explícitamente una de la misma cuenta.
- Un error de instalación tiene un mensaje, un indicador de progreso y una acción coherentes. El Manager se actualiza desde el binario local. Las acciones de releer información se nombran según los datos que recargan.

**Continuidad:** `extend` los recorridos de primera instalación, reinstalación y edición de proveedores. `replace` el destino del botón final, los mensajes ambiguos y la limpieza indiscriminada de claves pendientes.
**Compatibilidad:** `breaking-approved` para los formatos y contratos internos que estos pasos necesiten reemplazar. «Sin retrocompatibilidad» es un criterio de desarrollo: hay un único contrato vigente. El instalador puede recrear la configuración cuyo formato cambió sin recuperar campos históricos. Las claves API, las integraciones vigentes y los datos ajenos a esa configuración conservan su tratamiento actual.

## Criterios de implementación y revisión

- Si cambia un contrato entre Go y Svelte, actualizar su definición, los bindings generados, todos sus consumidores locales y las pruebas en el mismo paso. Eliminar el contrato sustituido y sus ramas muertas. Quedan fuera los alias de compatibilidad, migraciones, lectores dobles y defaults de deserialización introducidos para aceptar archivos antiguos.
- Rust define el catálogo, valida las preferencias y establece sus predeterminados. El Manager en Go coordina la instalación, el almacén seguro y la apertura del proceso mediante las dependencias existentes. Svelte gestiona el borrador, la navegación y la presentación del resultado. Cada regla tiene una fuente de verdad.
- Mantener el cambio local al comportamiento pedido. Reutilizar las operaciones y representaciones que encajen, extraer una responsabilidad cuando simplifique el flujo y usar nombres que describan la acción. Cada paso retira los flags, helpers, comentarios y pruebas que su propio cambio vuelva obsoletos.
- Para dar por verificado un paso, revisar su diff además de ejecutar sus comprobaciones. Los tests deben demostrar el contrato vigente desde sus puntos de entrada, con estado aislado. Si se sustituyó un símbolo, comprobar sus referencias y que cada llamada vigente use el reemplazo.

## Antecedentes y límites

El [spec de actualización y ventana](../2612070235-manager-actualizar/spec.md) ya entregó el reemplazo de ambos binarios, el uso del Manager instalado, los accesos directos y el aviso de cambios sin aplicar. El [spec de modelos de API](../2612070514-unicorn-modelos-api/spec.md) define el catálogo, los modelos personalizados y el restablecimiento manual de un archivo ilegible. Este cambio toma esos comportamientos como base. Sus autorizaciones de implementación pertenecen a esos specs.

Se conservan el asistente, su disposición general, la navegación, el mecanismo local de instalación y los idiomas ES/EN. Quedan fuera el actualizador remoto, la maqueta de diseño, el rediseño general y otras sugerencias de la revisión inicial. La guía de hooks es un tema independiente.

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| 01 | [Abrir el Manager correcto y distinguir instalar de abrir](01-entrada-y-apertura.md) | — | done |
| 02 | [Conservar la configuración vigente o recrear la de formato incompatible](02-ajustes-al-reinstalar.md) | 01 | done |
| 03 | [Validar, conservar y aplicar claves](03-claves-y-borrador.md) | — | done |
| 04 | [Comunicar progreso, interrupción y recuperación](04-resultado-y-recuperacion.md) | 01 | done |
| 05 | [Distinguir recargar datos de instalar software](05-recargar-datos.md) | — | done |

## Aceptación de conjunto

1. Desde una instalación limpia, instalar y pulsar **Abrir administrador** termina en Resumen de la copia instalada. Con la versión 1.2.0 instalada, abrir el binario 1.2.0 ofrece **Reinstalar**, el 1.3.0 ofrece **Actualizar** y el 1.1.0 muestra el bloqueo antes de modificar archivos. El acceso directo sigue abriendo Resumen.
2. Una actualización o reinstalación conserva una personalización en formato vigente. Ante un cambio de formato incompatible, el usuario ve qué configuración se recreó con los predeterminados y puede seguir usando su clave API. El resto de los datos queda fuera del restablecimiento.
3. Agregar una clave, cambiar de pantalla, revisar modelos y volver a aplicar conserva la clave hasta el guardado efectivo. Cancelar, descartar y quitar mantienen sus efectos diferenciados.
4. Un fallo de instalación permite revisar y volver a instalar. Un fallo de apertura posterior permite reintentar solo la apertura. El estado, el progreso y el texto del botón concuerdan en ambos idiomas.
5. Las acciones que refrescan estadísticas, memorias o programas se reconocen como lecturas de datos. Ninguna promete buscar releases de Unicorn.

**Verificación para Apply.** Usar pruebas Go con entorno temporal, servicios simulados y keyring de prueba. Cubrir las transiciones nuevas del frontend, además de `npm run check` y `npm run build` en `installer/frontend`; la comprobación de tipos sola no demuestra la navegación. Reutilizar las verificaciones del repositorio para los componentes tocados y documentar los recorridos en ventana real que queden pendientes. Pedir autorización antes de descargar o ejecutar una verificación de más de un minuto. El spec está listo para implementar cuando se autorice Apply.

## Verificación global (2026-12-07)

- `installer`: `gofmt -l .` vacío; `go vet ./...` y `go test ./...` ok. `installer/frontend`: `npm run check` (0 errores, 0 avisos).
- No se corrieron `cargo test --workspace` ni `npm run build` en esta verificación.
- Tests Go nuevos: `TestReplacementRefusesChangedVersionBeforeWriting` (tabla de versiones, bloqueo sin escritura y reinstalación con versión ilegible), `TestReplacementValidatesWithIncomingCLIAndKeepsKeys` (reset de formato incompatible, aviso, segundo intento y error de acceso), `TestForeignManagerOnlyUpdatesAndCopiesBothBinaries` (reemplazo sin lanzar y `OpenInstalled`), `TestResolveProvidersOrderAndReuse` (`ReuseFrom`) y `TestMissingStoreFailsAndWritesNoKey`.
- Ventana real: pendiente; el usuario avisa si encuentra problemas.

## Cierre

- Docs: `instalador.md` (Flujo, reemplazo y restablecimiento, claves y borrador, recuperación y recargas).
- Pendientes conocidos, fuera de este archivo:
  - Sin test runner de frontend: las transiciones del asistente, el reemplazo, el borrador de claves y las recargas solo tienen comprobación de tipos.
  - `settings --check --compatible` y `apis --check --compatible` en Rust no tienen test propio.
  - Sin test Go de doble activación, de transición a `Foreign` tras el primer Apply ni de fallo de lanzamiento seguido de apertura exitosa.
  - Detalles menores: la etiqueta «Reutiliza» de `ProviderRows` depende de que exista un servicio hermano y no de `draft.reuse`; cada evento de log pone el avance en indeterminado; `applyDraft` informa error si falla la relectura posterior a un Apply exitoso.
