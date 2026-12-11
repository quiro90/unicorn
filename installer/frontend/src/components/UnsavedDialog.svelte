<script lang="ts">
  // Aviso de cambios sin aplicar: al cerrar la app (cruz, Alt+F4, barra de tareas) o al salir de
  // una página con borrador propio (Avanzado). Aplicar solo sigue si salió bien; si falla, queda
  // el error de la operación y la app abierta.
  import { app, type Leaving } from '../lib/app.svelte'
  import { applyDraft, draftPage } from '../lib/actions'
  import Modal from './Modal.svelte'
  import Icon from './Icon.svelte'

  const leaving = $derived(app.leaving)
  // las secciones con cambios, para que se sepa qué se aplica o se descarta
  const sections = $derived([
    app.agentsDirty && app.t('Agentes', 'Agents'),
    app.apiDirty && app.t('Servicios API', 'API services'),
    app.guard?.dirty() && app.t('Avanzado', 'Advanced'),
  ].filter(Boolean).join(', '))

  function proceed(l: Leaving) {
    if (l.close) {
      if (l.release) void app.release.open()
      else void app.closeNow()
      return
    }
    app.leaving = null
    app.go(l.page, l.tab)
  }

  function discard() {
    const l = app.leaving
    if (!l) return
    app.guard?.discard()
    if (l.close) app.resetDraft()
    proceed(l)
  }

  // el aviso se cierra mientras aplica y la ventana va a la página de los cambios, donde se ve
  // el progreso; si algo falla, la app queda abierta con el error y nada se pierde
  async function apply() {
    const l = app.leaving
    if (!l) return
    app.leaving = null
    if (app.guard?.dirty() && !(await app.guard.save())) return
    // el borrador de Agentes y API solo importa al cerrar: entre páginas se conserva
    if (l.close && app.draftDirty) {
      const place = draftPage()
      app.go(place)
      if (!(await applyDraft(place))) return
    }
    proceed(l)
  }
</script>

{#if leaving}
  <Modal title={leaving.close ? app.t('La app se va a cerrar', 'The app is about to close') : app.t('Hay cambios sin guardar', 'There are unsaved changes')}
    onclose={() => (app.leaving = null)}>
    <p>{leaving.close
      ? app.t('Hay cambios sin aplicar. Si cerrás sin aplicarlos, se pierden.', 'There are unapplied changes. If you close without applying them, they are lost.')
      : app.t('Si salís sin guardar, los cambios de esta página se pierden.', 'If you leave without saving, the changes on this page are lost.')}</p>
    {#if sections}<p><b>{app.t('Con cambios:', 'Changed:')}</b> {sections}</p>{/if}
    {#snippet actions()}
      <button type="button" class="btn" onclick={() => (app.leaving = null)}>{app.t('Cancelar', 'Cancel')}</button>
      <button type="button" class="btn danger" onclick={discard}>{app.t('Descartar', 'Discard')}</button>
      <button type="button" class="btn primary" onclick={apply}><Icon name="check" />{leaving.close ? app.t('Aplicar y cerrar', 'Apply and close') : app.t('Guardar y seguir', 'Save and continue')}</button>
    {/snippet}
  </Modal>
{/if}
