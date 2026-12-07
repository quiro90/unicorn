# Memoria corta por agente · lo ya entregado no se repite

Estado del cambio: **done** (2026-12-07). Explore en la charla del 2026-12-07. Implementación autorizada el 2026-12-07, los cinco pasos («Sí, implementá»). Archivo autorizado el 2026-12-07 («demos por archivado el spec»); la prueba en uso real queda a cargo del usuario.

## Objetivo

Cuando la IA repite una búsqueda de archivos en poco tiempo, casi siempre es porque lo entregado no le alcanzó. Unicorn recuerda qué le mostró a **ese agente** en **ese proyecto** durante una ventana corta y configurable. Si dentro de esa ventana llega otra búsqueda, lo que ya vio baja al final y queda nombrado en una línea compacta, así ve primero lo que no vio.

- Identidad del agente sin depender de un cliente: la variable de sesión que exporta el agente, si existe; si no, **el proceso del agente**, que se encuentra subiendo por el árbol de procesos (PID + hora de inicio). Reemplaza la clave por carpeta de hoy.
- Una sola memoria corta para `unicorn rg/find/ls/…` directos, para el `post-tool` y para no repetir `-- often used with:`.
- Ventana `[memory] recent_secs`: 120 s por defecto, de 30 a 900, en Avanzado → Memoria con un texto claro.

Fuera de alcance: las lecturas (`cat`, `head`, `sed -n`…): releer un archivo es legítimo. Los strikes (`run/strikes.rs`) ya separan agentes por la huella de palabras; quedan como están. Las mediciones largas.

## Acuerdo (Explore)

Charla del 2026-12-07:

- Problema: «si le pasamos ese ranking a la IA y no está lo que busca y vuelve a buscar… si en 1 minuto se piden varios rank de archivos, descartar lo entregado hace poquito (en la misma sesión)… distinguir en la memoria de corto plazo la sesión».
- Hallazgos aceptados:
  - La memoria corta actual (`run/after/recent.rs`, 15 min) solo actúa en el `post-tool` y sale apenas el comando es de Unicorn (`after::runs_unicorn`). Con el `pre-tool` reescribiendo `rg`/`find`, casi nunca actúa; `unicorn rg/find` directos no recuerdan nada.
  - Hay un segundo recuerdo corto aparte: `memory/suggest.rs` `REPEAT_SECS` (10 min, `memory-shown.json`), por proyecto.
  - Ninguno distingue al agente: dos sesiones en la misma carpeta se pisan.
- «Parecido» = por tiempo, no por comando: «si vos entregaste X archivos… y fue hace menos de un minuto lo más probable es que esté repitiendo porque quiere otros resultados… puede ser configurable».
- Bajar al final en vez de sacar, con `-- already shown`: aceptado («me parece bien tu planteo EN TODO»).
- Identidad: variables de sesión verificadas (`CLAUDE_CODE_SESSION_ID` en Claude Code; `OPENCODE_SESSION_ID` y `GEMINI_SESSION_ID` según documentación, sin comprobar; Codex no exporta ninguna, openai/codex#8923). Para el resto, el proceso del agente: «tu propuesta de captar el inicio de proceso captando por raíz de proceso… puede funcionar, podemos probar». Se descarta inyectar la sesión desde el hook (cambia comandos que hoy no toca y no cubre agentes sin `pre-tool`).
- Tiempos: «perfectos», configurables «con indicación clara en avanzado».
- Sin retrocompatibilidad: «unicorn solo lo uso yo… borraré todo lo que existe para que arranque de 0».
- Medición: «son ms de ejecución… si necesitas medir lo haces una vez completado o aparte». Solo Windows disponible para probar.

## Decisiones compartidas

- **Clave = raíz del proyecto (`stats::project_root`) + identidad del agente.** Las rutas se guardan relativas a la raíz, así una búsqueda desde una subcarpeta reconoce lo entregado desde otra.
- **Identidad (`agent::identity`, nuevo):** primero la variable de sesión del agente; si no, el primer ancestro que no es un shell, un envoltorio ni el propio `unicorn`, como `nombre:pid:inicio`. Si no se puede (error, permisos, árbol raro), `None`: la clave queda solo con el proyecto. Nunca falla la búsqueda.
- **Una ventana para todo:** `memory.recent_secs` rige la memoria corta de las búsquedas, la del `post-tool` y la de las sugerencias. Desaparecen `recent::KEEP` (15 min), `suggest::REPEAT_SECS` (10 min) y `recent::AS_IS_FROM`.
- **Bajar, no sacar:** lo ya entregado va al final del ranking y la página lo resume en una línea en inglés: `-- already shown 40 s ago: a.rs, b.rs (+3)`. Si no queda nada nuevo, se entrega lo de siempre con un aviso de que no hay otros resultados.
- **Estado:** un archivo chico en `index::temp_state_dir()` (como `strikes.json`); se lee y escribe en cada búsqueda, sin base ni daemon; ante un error, sin recuerdo.
- **Costo:** leer el entorno es gratis; subir por el árbol en Windows saca una foto de los procesos (`CreateToolhelp32Snapshot`), unos pocos ms. Se mide una vez en el paso 01.

## Continuidad

- `new` `crates/unicorn-core/src/agent.rs` (identidad) y `crates/unicorn-core/src/memory/recent.rs` (memoria corta compartida).
- `replace` `run/after/recent.rs` (clave por comando y carpeta, 15 min, tercera vez tal cual) y el estado de `suggest.rs` (`REPEAT_SECS`, `memory-shown.json` por proyecto) por la memoria nueva. Se borran los archivos viejos `~/.unicorn/after/recent.json` y `memory-shown.json` del código; no se migran.
- `extend` `run/mod.rs` (`Paging::files`, `Paging::lines`, `Paging::counts`), `run/page.rs` (línea `already shown`), `config.rs` (`[memory] recent_secs` en `BOUNDS`), `Advanced.svelte` (texto es/en).
- `preserve` las lecturas, los strikes, la salida completa guardada del `post-tool` y el resto de `[memory]`.
- Compatibilidad: `breaking-approved` (formatos de estado nuevos; el usuario arranca de cero).

## Aceptación general

- En la misma sesión y proyecto, `unicorn find . -name "*.rs"` dos veces seguidas: la segunda muestra primero los archivos que la primera no mostró y la línea `-- already shown … ago:` (test con identidad inyectada).
- Con otra identidad, o pasada la ventana, la segunda búsqueda sale igual que la primera (test).
- `unicorn cat` de un archivo ya mostrado no cambia (test).
- `memory.recent_secs` acepta de 30 a 900 y el Manager lo muestra en Avanzado → Memoria con texto en español e inglés.
- En Claude Code real, dos comandos seguidos dan la misma identidad y otra sesión da otra (verificación en el paso 01; el usuario puede repetirla).
- Verificación global de `AGENTS.md` (Rust, frontend y Go). Linux y macOS: compilan por `cfg`; sin máquina para probarlos (pendiente del usuario).

## Pasos

| ID | Resultado | Requiere | Estado |
|---|---|---|---|
| [01](01-identidad-agente.md) | `agent::identity` en Windows, Linux y macOS, medida y probada en Claude Code | — | done |
| [02](02-memoria-corta.md) | Memoria corta compartida con `[memory] recent_secs` | 01 | done |
| [03](03-busquedas.md) | `unicorn rg/find/ls/…` bajan lo ya entregado y lo nombran | 02 | done |
| [04](04-post-tool-sugerencias.md) | `post-tool` y `often used with` sobre la misma memoria; código viejo borrado | 02 | done |
| [05](05-manager-docs.md) | Opción en Avanzado → Memoria y documentación viva al día | 02, 03, 04 | done |

## Verificación global (2026-12-07, Windows)

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`: limpios.
- `cargo test --workspace`: verde (core 508, CLI 13 + 28, resto sin cambios).
- `npm run check` y `npm run build` (sin `npm ci`), `gofmt -l .`, `go vet ./...`, `go test ./...`: verdes.
- Diferencias con lo propuesto: la línea va arriba de la página con 3 nombres y el total; el `post-tool` deja de contar veces (tal cual solo cuando no queda nada sin ver); solo `CLAUDE_CODE_SESSION_ID` como variable (las de OpenCode y Gemini no se comprobaron).
- Pendiente: Linux y macOS sin compilar ni probar acá; Codex u otro agente sin variable, sin probar; la opción en el Manager, a mirar por el usuario.

- Ajuste posterior: solo se exige la hora de inicio del agente; un shell intermedio sin acceso se saltea (paso 01).

Cierre: `done` — archivado con autorización del usuario; Linux, macOS y Codex quedan sin probar (pendiente en `index.md`).
