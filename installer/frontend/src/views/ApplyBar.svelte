<script lang="ts">
  // Descartar o aplicar lo marcado en Agentes y Servicios API.
  import { app } from '../lib/app.svelte'
  import { applyDraft } from '../lib/actions'
  import Icon from '../components/Icon.svelte'
</script>

<div class="foot right">
  <button type="button" class="btn" onclick={() => app.resetDraft()}>{app.t('Descartar cambios', 'Discard changes')}</button>
  <button type="button" class="btn primary" onclick={applyDraft}><Icon name="check" />{app.t('Aplicar cambios', 'Apply changes')}</button>
</div>
