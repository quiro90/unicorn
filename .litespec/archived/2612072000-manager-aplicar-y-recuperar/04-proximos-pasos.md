# 04 · Próximos pasos por agente en un solo lugar

**Resultado.** Lo que la persona tiene que hacer para activar cada agente aparece en su tarjeta y, al terminar Instalar o Aplicar, en una lista «Próximos pasos» del resultado. Incluye los hooks que no se pudieron fusionar, con el bloque para copiar.

**Punto de partida.**
- La nota de cada cliente está en la tabla ([clients.go:63, 72, 78](../../../installer/clients.go): Codex `/hooks`, Copilot y Qoder reinicio) y solo sale como `ui.Warn` dentro del registro ([hooks.go:255](../../../installer/hooks.go)), en cada Apply aunque el hook ya estuviera.
- Agentes repite a mano los avisos de Codex y Qoder y omite Copilot ([Agents.svelte:19](../../../installer/frontend/src/views/Agents.svelte)).
- Un archivo JSONC o con estructura inesperada se informa como `Warn` con el bloque ([hooks.go:235-241](../../../installer/hooks.go)) y la pantalla final dice «¡Tu unicornio está listo!» ([Wizard.svelte:139-142](../../../installer/frontend/src/views/Wizard.svelte)).

**Tareas**

- [x] `ClientState.note` en `State`, desde `client.hookNote`. `AgentCards.svelte` la muestra en la tarjeta del agente marcado. Borrar el `Note` fijo de `Agents.svelte` (si queda algo general, solo «sin carpeta de skills documentada, se omite la skill»).
- [x] `Install` y `Apply` devuelven `ApplyResult{ next []NextStep }`, con `NextStep{ client, kind: "note" | "manual", text, file, snippet }`:
  - `note`: la nota del cliente cuando su hook se escribió en esta operación (no si ya estaba);
  - `manual`: archivo no fusionado, con ruta y bloque.
  `installHooks` los devuelve en vez de llamar a `ui.Warn` (el registro conserva una línea breve).
- [x] Pantalla final del asistente y `OperationModal` al terminar bien: sección «Próximos pasos» con la lista y botón **Copiar** en los bloques. Con alguna `manual`, el título final no dice «listo» sin más: «Instalado: falta un paso en …».
- [x] Docs: `instalador.md` §Clientes (dónde se ven los avisos) y `hook.md` si menciona dónde aparece el bloque manual.

**Comprobaciones.** Test Go: Apply con Codex nuevo devuelve su `note`; un segundo Apply sin cambios no la repite; un `settings.json` con comentarios devuelve `manual` con el bloque y no modifica el archivo. `TestClientTargets` sin cambios. `npm run check`.
