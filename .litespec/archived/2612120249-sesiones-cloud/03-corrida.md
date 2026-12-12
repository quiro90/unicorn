# 03 · Corrida con cloud y local a demanda

**Resultado.** La tarea programada y «Procesar ahora» usan la cadena cloud y levantan `llama-server` solo si hace falta.

**Requiere del 02:** `cloud::Chain` (`Outcome::Reply` o `Unavailable`), `pipeline::prepare` y `finish`.

## Contexto

`run::work` crea `model::Model` antes de las tandas; `round::process` lo recibe y llama a `model.extract`. Las pruebas de `run/tests.rs` inyectan el arranque con `Deps.start`, así que se puede contar si el modelo se levantó.

## Diseño

Módulo nuevo `memory/sessions/engine.rs`. `Engine` tiene la cadena cloud (opcional) y el modelo local (todavía sin levantar):

1. `prepare` una sola vez por bloque.
2. Cadena cloud, si está activa.
3. Si no pudo: local. La primera vez revisa batería y RAM con valores del momento y levanta el modelo; después lo reutiliza hasta el final de la corrida.
4. `finish` y las notas siguen el guardado de siempre (`round::commit`).

**Cambio de regla de recursos.** Hoy `no_resources` frena la corrida entera. Pasa a frenar solo al local: con cloud disponible se procesa aunque falte RAM o haya poca batería. Sin cloud, el resultado es idéntico al actual (`skipped` con el mismo motivo).

**El local no puede arrancar a mitad de la corrida:** la tanda termina, lo guardado queda y el bloque espera a la próxima. No cuenta como bloque fallido, porque nadie lo intentó procesar. `last_run` queda `done` con el motivo en `reason`.

**Un cloud que vuelve:** en cada bloque se empieza otra vez por la cadena. Si el local ya está levantado se conserva, porque recargarlo cuesta más que dejarlo hasta el final.

**Requisito local.** `run::missing` no cambia: sin `llama-server` o sin modelo la memoria no corre, aunque haya cloud. Es lo que garantiza la última opción.

**Ritmo.** `max_blocks`, `max_minutes`, `while_away` y el orden de bloques no cambian. Entre bloques se sigue consultando `pace::may_start`.

**Resumen.** `Summary` suma `engines`: cuántos bloques resolvió cada proveedor y cuántos `local`. `load_ms` es 0 si el modelo no se levantó.

## Tareas

- [x] `Engine` con arranque diferido; `work`, `rounds` y `round` pasan a usarlo. `Model` conserva la escalera de calibración y las caídas.
- [x] `Deps`: la cadena cloud y `free_ram` como función, leída al momento de levantar el modelo.
- [x] Distinguir «no se pudo levantar el local» de «falló el bloque» en el resultado de la tanda.
- [x] `unicorn-cli/src/memory.rs::run_sessions` arma la cadena con el almacén seguro y `sources::Client`, solo si `[sessions_cloud]` está activo. Apagado, no abre `sources.db` ni lee claves.
- [x] Documentar el flujo, los recursos y `engines` en `memoria.md`; actualizar la frase «todo queda en el equipo».

## Aceptación

Ampliar `run/tests.rs`:

- Cloud apagado: las pruebas actuales pasan igual y no hay pedidos a la red.
- Cloud sano, tres bloques: tres notas guardadas, `start` llamado cero veces, `engines` con 3 para ese proveedor.
- Todos los cloud fallan en el segundo bloque: el primero queda como cloud, el segundo y el tercero como local, con un solo arranque.
- Sin RAM y cloud sano: procesa. Sin RAM y cloud agotado a mitad: conserva lo hecho, deja el resto pendiente y no avanza su historial.
- Un bloque contestado por cloud y cortado antes de guardar se vuelve a procesar una sola vez en la corrida siguiente.
- Memoria desactivada con cloud activo: estado `off`, cero pedidos.
- Un bloque con todos sus mensajes conocidos no llega a ningún motor.

## Resultado

Estado `done` (12 de diciembre de 2026).

Cambio visible sin nube: el modelo se levanta al necesitarlo, y un `llama-server` que no arranca deja la corrida `skipped` con el motivo en vez de terminar con error.
