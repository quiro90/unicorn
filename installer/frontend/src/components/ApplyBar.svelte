<script lang="ts">
  // Aplicar cambios de Agentes y Servicios API: un solo botón guarda las dos secciones, así que
  // cada página avisa también si la otra tiene cambios. Sin cambios, o con el almacén seguro sin
  // responder, no se aplica.
  import { app } from '../lib/app.svelte'
  import { applyDraft } from '../lib/actions'
  import Icon from './Icon.svelte'

  let { section }: { section: 'agents' | 'api' } = $props()

  const own = $derived(section === 'agents' ? app.agentsDirty : app.apiDirty)
  const other = $derived(section === 'agents' ? app.apiDirty : app.agentsDirty)
  const otherPage = $derived(section === 'agents' ? 'api' : 'agents')
  const otherName = $derived(section === 'agents' ? app.t('Servicios API', 'API services') : app.t('Agentes', 'Agents'))
  const blocked = $derived(!!app.state?.keysError)
</script>

<div class="top-actions">
  {#if own}<small role="status">{app.t('Cambios sin aplicar', 'Unapplied changes')}</small>{/if}
  {#if other}
    <button type="button" class="mutedlink" onclick={() => app.requestPage(otherPage)}>
      {app.t('También hay cambios en', 'There are also changes in')} {otherName}
    </button>
  {/if}
  <button type="button" class="btn primary" disabled={!app.draftDirty || blocked || app.busy} onclick={() => applyDraft(section)}
    title={blocked ? app.t('El almacén seguro no responde', 'The secure store is not responding') : ''}>
    <Icon name="check" />{app.t('Aplicar cambios', 'Apply changes')}
  </button>
</div>
