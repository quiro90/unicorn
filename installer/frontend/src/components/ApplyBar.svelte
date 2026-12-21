<script lang="ts">
  // Aplicar cambios de Agentes. Sin cambios no se aplica.
  import { app } from '../lib/app.svelte'
  import { applyDraft } from '../lib/actions'
  import Icon from './Icon.svelte'
</script>

<div class="top-actions">
  {#if app.agentsDirty}<small role="status">{app.t('Cambios sin aplicar', 'Unapplied changes')}</small>{/if}
  <button type="button" class="btn primary" disabled={!app.agentsDirty || app.busy} onclick={applyDraft}>
    <Icon name="check" />{app.t('Aplicar cambios', 'Apply changes')}
  </button>
</div>
