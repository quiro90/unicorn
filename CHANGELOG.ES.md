# Historial de cambios

[English](CHANGELOG.md) | Español

## [0.5.21] - 2026-12-23

### Seguridad

- El hook lee cada línea con las reglas de comillas de su shell y ya no reescribe lo que no puede leer con certeza: `$( )`, comillas invertidas, `{ }`, comentarios, subexpresiones de PowerShell, comillas tipográficas y redirecciones junto a `cd`. Antes, algunas de esas líneas contaban como lecturas simples y en Codex se aprobaban sin preguntar.
- Un patrón de `Select-String` con comillas tipográficas podía ejecutar código de PowerShell. Ahora siempre es literal.
- Las abreviaturas de `git grep --open-files-in-pager` (`--open`) y `tree -R` ya no cuentan como lecturas.
- Se saltan las entradas vacías o relativas del `PATH`, así un proyecto no puede traer su propio `rg`.

### Corregido

- El comando que se sugiere en lugar de una búsqueda nativa conserva sus barras invertidas en bash (`\bword`).
- Una búsqueda que un tope corta antes de encontrar algo ya no dice `no results`: dice que no terminó, y no cuenta para `STOP:`. El aviso además nombra el tope que cortó la salida.
- Los mensajes de error que no son UTF-8 ya no se pierden.
- Los paquetes de npm se pueden preparar con el `tar` de Git para Windows.

### Cambiado

- El motor de búsqueda interno (el que responde si la herramienta no está, y para documentos y cmdlets simples de PowerShell) recorre carpetas y lee varios archivos a la vez, con la misma salida.
- Con `--words` o `--weight`, si una búsqueda encuentra más archivos de los que Unicorn ordena (300), ordena los más relacionados por su ruta y sus líneas encontradas, no los primeros. El motor interno además lee primero los archivos cuya ruta coincide, así los topes de líneas y de tiempo dejan afuera lo menos relacionado. Con la herramienta real instalada, el tope de líneas sigue conservando lo que ella entrega primero.
- El README dice la versión de Rust necesaria (1.93), qué guardan las estadísticas y el hook, y cuándo se usa la red.

## [0.5.20] - 2026-12-21

### Añadido

- Distribución por `npx @unicornhub/unicorn@latest` para abrir Unicorn Manager en Windows, Linux (`glibc`) y macOS (`x64` y `arm64`), mediante paquetes de npm por plataforma (`@unicornhub/unicorn-<os>-<arch>`) publicados con provenance.
- Publicación automática en npm dentro del workflow de release (`publish-npm`) y suite de pruebas de `npm/` (`node --test npm/test/*.test.mjs`) en CI y en los scripts de compilación.

## [0.5.19] - 2026-12-20

### Eliminado

- La memoria de sesiones, Sesiones Cloud, `llama-server` y los modelos Gemma: `unicorn recall`, los comandos `memory sessions-*`, la tarea programada y sus pantallas del Manager.
- La búsqueda y la lectura web: `unicorn web`, `unicorn apis`, `apis.toml`, la caché web y la página Búsquedas Web. El hook ya no reescribe `curl`, `wget` ni `Invoke-WebRequest`, y las herramientas web nativas de los agentes pasan sin cambios.
- Las claves de API: Unicorn ya no pide ni guarda ninguna clave.
- La página Instalados.
- En el Manager: el paso Búsquedas Web del asistente, la fila web de Estadísticas, las filas de sesiones y web del Resumen, y las pestañas Web y Memoria de Avanzado (con las opciones de `recall`, web, Sesiones Cloud y `llama-server`).
- La línea `-- session memory: …` que el hook agregaba al iniciar una sesión.
- Las features de compilación `dev-pace` y `test-loopback`.

### Cambiado

- Memorias pasa a ser **Relación de archivos**, una sola página sin pestañas.
- Unicorn se describe como motor de búsqueda y contexto: conserva la relación de archivos y la memoria corta de lo que cada agente ya vio, sin memoria de sesiones ni web.
- En el Resumen, la fila de Blink abre Avanzado › Modelos.
- Avanzado tiene tres pestañas: Salida, Archivos y búsqueda (prioridad por archivo, exclusiones, búsquedas sin resultado, motor semántico y relación de archivos) y Modelos (los modelos Blink y **Revisar modelos**).
- Un `unicorn.toml` anterior que esta versión no acepta se recrea con los valores por defecto. No se migra nada.
- Instalar y actualizar no tocan los archivos de versiones anteriores. Al desinstalar se ofrece borrarlos con una casilla aparte, desmarcada, que solo aparece si existen. Las claves que guardaron versiones anteriores se borran desde el administrador de credenciales del sistema (servicio `unicorn`).

## [0.5.18] - 2026-12-15

### Añadido

- En Memorias se pueden marcar varios proyectos y excluirlos, incluirlos o eliminarlos juntos, en Relaciones de archivos y en Sesiones. Reemplaza los botones de cada fila.

### Cambiado

- Excluir un proyecto de una memoria pide confirmación, porque borra lo guardado.
- El tope de la memoria de sesiones se valida igual que el resto de Avanzado: si `unicorn.toml` tiene otro valor inválido, no se guarda y el archivo queda como estaba.
- En el código, el Manager se separa en `installer/backend/` (Go) e `installer/frontend/` (Svelte). No cambia la instalación.

### Corregido

- Eliminar un proyecto excluido de la memoria de sesiones lo saca de la lista.
- En Memorias, la lista de temas o archivos de un proyecto ya no puede mostrar los de otro cuando una respuesta llega tarde.
- En Avanzado, restablecer una opción ya no descarta los demás cambios sin guardar.
- En Avanzado, un cambio guardado ya no queda como pendiente si después falla la lectura de las opciones.

## [0.5.17] - 2026-12-14

### Añadido

- `[search] exclude` oculta por defecto `*.min.js`, `.git/` y `.unicorn/`. Las exclusiones solo valen al explorar: un archivo o carpeta que se pide por su nombre siempre se muestra. Una lista propia reemplaza a la de por defecto.
- Opciones de `unicorn recall`, ajustables en Avanzado: puntos principales (16) y temas secundarios (8).

### Cambiado

- Buscar y leer ya no oculta archivos sensibles (`.env`, claves, certificados): lo que el agente pide leer sale tal cual. Los secretos solo se tapan en la memoria de sesiones.
- La memoria de sesiones reconoce más secretos (contraseñas, claves, tarjetas y datos bancarios) y deja de tapar código, enlaces, rutas y hashes que no lo son.
- `unicorn recall` entrega los puntos que mejor responden, completos y de cualquier tema, más una lista breve de otros temas. Hasta 3 temas de otros proyectos van primero en esa lista.
- Las exclusiones valen desde la raíz del proyecto, también al buscar desde una subcarpeta. Se aplican además a las definiciones relacionadas, los archivos sugeridos, el contenido de los comprimidos y la salida de los comandos del propio agente. Ya no aparece el aviso con la cantidad de archivos ocultos.
- En `unicorn recall`, un tema pedido por su título exacto sale primero. La respuesta termina con tags relacionados para buscar con otras palabras.
- `unicorn recall` no repite los puntos que le mostró hace poco al mismo agente.
- La memoria de sesiones guarda las notas completas, sin tope de largo por línea ni de cantidad de líneas.

### Quitado

- Las opciones `topics` y `tokens` de `[recall]`. Un `unicorn.toml` que todavía las tenga no carga.
- La suite de benchmarks `bench/` y sus resultados. Eran de versiones anteriores y parciales; la medición con agentes se va a replantear.

### Corregido

- Las notas de la memoria de sesiones que empiezan en negrita ya no pierden los `**` de apertura.

## [0.5.16] - 2026-12-13

### Añadido

- Opciones de Salida nuevas, ajustables en Avanzado: piso (600 tokens), techo de seguridad (5000) y el porcentaje del original que se da a lo de alta relevancia (40 %), al resto (20 %) y a los listados (40 %).

### Cambiado

- La salida ya no tiene un tope fijo de ~1000 tokens: crece con el tamaño del original, entre el piso y el techo de seguridad. Es un techo, no una meta: si hay poco relevante, sale menos.
- Sin `--words` ni `--weight`, una búsqueda entrega las líneas reordenadas, sin extractos de código, con las definiciones relacionadas y los archivos sugeridos.
- `cat` y los documentos salen enteros hasta el techo de seguridad.
- Las páginas web entregan todo lo que responde, hasta el techo de seguridad. Una página corta sale con su texto limpio.
- La respuesta de una API web puede ocupar hasta 1500 tokens (antes, 900).
- `unicorn recall` usa hasta 1500 tokens (antes, 600). Un tema pedido por su título muestra hasta 25 líneas en lugar de 5.
- La salida de un comando que corrió el propio agente solo se reordena hasta los 600 tokens. Más grande, se achica en proporción a su tamaño.
- Los listados agrupados aprovechan el espacio libre para mostrar más nombres de archivo por carpeta.

### Quitado

- Las opciones `content_tokens`, `total_tokens`, `massive_trigger`, `massive_factor` y `after_trigger` de `[output]`, y `content_tokens` de `[web]`. Un `unicorn.toml` del formato anterior se reemplaza por los valores por defecto al instalar.

## [0.5.15] - 2026-12-12

### Añadido

- **Sesiones Cloud** procesa la memoria de sesiones con API gratuitas de Cloudflare, Groq, Z.AI, Google AI Studio, OpenRouter y NVIDIA, en el orden que elijas. El modelo local queda como última opción. Es opcional y está apagado por defecto: al activarlo, fragmentos de tus conversaciones salen de tu equipo. Usá cuentas sin facturación, porque una paga podría cobrar.
- La memoria de sesiones permite elegir entre Gemma 4 E4B y Gemma 4 12B, más pesado. El Manager recomienda uno según tu equipo.
- La memoria de sesiones lee también las conversaciones de Pi, Cline, Hermes Agent, OpenClaw, Copilot Chat de VS Code, DAEX y Zed, y un segundo formato de historial de Cursor.
- **Analizar duplicados** encuentra temas repetidos en la memoria de sesiones. Nada cambia hasta que aplicás la combinación, que conserva todas las fechas y orígenes.

### Cambiado

- La memoria de sesiones empieza de cero: la nueva versión no lee las notas guardadas por las anteriores.
- Un mensaje ya procesado no se vuelve a procesar, aunque el agente reescriba el historial o lo copie en otra sesión.
- `unicorn recall` muestra también las propuestas y decisiones que después cambiaron. Se quitó el flag `--history`.
- La pausa de una API depende del fallo: 20 minutos por un error ocasional y 24 horas si se quedó sin cupo o rechazó la clave. Las dos se configuran en Avanzado.
- Al desinstalar, todo viene marcado para conservar, y las claves de Sesiones Cloud se eligen aparte de las de Servicios API.
- La memoria de sesiones oculta más secretos antes de procesar una conversación: claves de Groq y NVIDIA, tokens JWT y contraseñas dentro de una URL.

### Corregido

- Guardar una clave nueva levanta enseguida la pausa de esa API.

## [0.5.14] - 2026-12-11

### Añadido

- Hermes Agent y OpenClaw reciben la skill y el hook en cada perfil elegido. Hermes pide aprobar el hook la primera vez que abrís `hermes chat`; OpenClaw necesita reiniciar el gateway, y su guía al empezar, un permiso que das vos.
- MiniMax Code (en cada perfil) y Antigravity reciben la skill y el hook. Se quitan al desmarcarlos o al desinstalar, sin tocar los hooks de otros programas.
- El Manager instalado ofrece versiones nuevas de Unicorn con una flecha en la barra de título. Un clic descarga y verifica el paquete; un segundo clic abre el Manager nuevo para actualizar.
- Al desinstalar podés conservar métricas, claves API, memoria, modelos o configuración. Al reinstalar se reutiliza lo que siga siendo válido.
- El asistente de instalación pregunta si crear los accesos directos del menú y del Escritorio.

### Cambiado

- Las operaciones del Manager muestran su progreso en su propia página en lugar de un diálogo que bloquea la ventana. Mientras una corre, solo se deshabilitan las acciones que no pueden hacerse a la vez.
- Desactivar un agente o perfil quita por completo su skill y sus hooks. Unicorn ya no deja respaldos `.bak-unicorn`.
- La guía para agentes (`SKILL.md`) es más breve y directa.
- La página de Métricas se actualiza cada 15 segundos mientras está abierta.

### Corregido

- Con solo perfiles con nombre (`~/.claude-work`, `~/.codex-work`, `~/.openclaw-work`), el Manager ya no marca ni crea una carpeta principal que no existe.
- El aviso de que `unicorn` no está en el PATH ya no aparece por Claude Code cuando la ruta de instalación tiene espacios: sus hooks usan la ruta completa.
- Actualizar ya no falla si `unicorn` o el Manager instalado están en uso. El ejecutable viejo se aparta sin cerrar nada y se borra solo, sin avisos, cuando se libera.

## [0.5.13] - 2026-12-10

### Añadido

- El Manager permite ordenar las API activas dentro de cada grupo de respuestas inteligentes o de búsqueda. Si un proveedor falla, queda en pausa durante un plazo configurable de 20 minutos por defecto.

## [0.5.12] - 2026-12-10

### Cambiado

- `unicorn recall` encuentra temas por su título y con consultas cortas. Busca en todos los proyectos: primero el actual y después los demás, marcados con `project:`. Se quitó el flag `--all`.
- `unicorn web` trae más resultados sin claves de API. Lee anclas de sección y páginas de texto preformateado, y avisa cuando un ancla no está en la página.

### Corregido

- El hook de Claude Code funciona en sesiones abiertas antes de instalar Unicorn.

## [0.5.11] - 2026-12-09

### Cambiado

- En Estadísticas podés filtrar proyectos por nombre. El selector ocupa todo el ancho y admite rutas largas.

## [0.5.10] - 2026-12-09

### Agregado

- Desde Memorias podés editar el título de un tema y corregir las líneas de una nota. El Manager permite deshacer el cambio antes de guardarlo.

## [0.5.9] - 2026-12-08

### Cambiado

- La CLI y el Manager muestran nuevas métricas de ahorro para las consultas del agente.

## [0.5.8] - 2026-12-08

### Agregado

- Se incorporaron Zed, DAEX y Pi. Los filtros de fecha de `unicorn recall` permiten acotar una búsqueda en las conversaciones guardadas.

## [0.5.6] - 2026-12-08

### Cambiado

- El índice reintenta los archivos que no pudo leer. El Manager puede retomar instalaciones interrumpidas y conserva las claves al ajustar un proveedor.

## [0.5.5] - 2026-12-07

### Agregado

- La memoria corta por agente y proyecto da prioridad a los archivos que el agente todavía no vio. La memoria de sesiones procesa primero las conversaciones recientes y reserva tiempo para las antiguas.

## [0.5.3] - 2026-12-07

### Cambiado

- Se ajustó el diseño de Unicorn Manager.

## [0.5.2] - 2026-12-06

### Agregado

- Unicorn lee documentos de Office y OpenDocument como Markdown. También permite recorrer archivos ZIP, 7z y tar.gz como carpetas.

## [0.5.1] - 2026-12-05

### Agregado

- La memoria de sesiones opcional usa Gemma 4 E4B en segundo plano para guardar notas de las conversaciones del agente.

## [0.4.3] - 2026-12-04

### Agregado

- La memoria de archivos relaciona rutas por su uso y, cuando hay historial de Git, por los cambios que comparten.

## [0.4.2] - 2026-12-04

### Agregado

- Unicorn Manager incorpora una interfaz gráfica para configurar el motor y los agentes.

## [0.4.1] - 2026-12-04

### Cambiado

- Blink afina el orden de los resultados por significado. Un servicio local mantiene cargados los modelos entre consultas.

## [0.3.1] - 2026-12-03

### Agregado

- El motor de búsqueda web combina fuentes y admite proveedores opcionales que responden con citas.

## [0.2.2] - 2026-12-02

### Agregado

- `unicorn admin stats` muestra estadísticas locales. El seguimiento de búsquedas repetidas se organiza por proyecto.

## [0.2.1] - 2026-12-02

### Cambiado

- El agente puede usar comandos conocidos como `rg` y `cat` y recibir la salida por etapas.

## [0.1.3] - 2026-12-01

### Cambiado

- Se acortó la salida de las consultas y se ajustó la búsqueda de definiciones y referencias.

## [0.1.2] - 2026-11-30

### Agregado

- El agente puede listar archivos con `unicorn files` y pedir una lectura por ubicación.

## [0.1.1] - 2026-11-30

### Agregado

- Se incorporó el soporte experimental para fuentes externas.

## [0.1.0] - 2026-11-29

### Agregado

- Primera versión del motor de búsqueda y recuperación de contexto para agentes.
