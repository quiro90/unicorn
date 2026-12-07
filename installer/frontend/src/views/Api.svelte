<script lang="ts">
  import { app } from '../lib/app.svelte'
  import { applyDraft } from '../lib/actions'
  import Heading from './Heading.svelte'
  import ProviderRows from '../components/ProviderRows.svelte'
  import Note from '../components/Note.svelte'
  import Icon from '../components/Icon.svelte'
</script>

<Heading eyebrow={app.t('Conexiones', 'Connections')} title={app.t('Servicios API', 'API services')}
  text={app.t('Gestioná los proveedores web sin exponer tus credenciales: las claves viven solo en el almacén seguro del sistema.', 'Manage web providers without exposing your credentials: keys live only in the system secure store.')}>
  {#snippet action()}
    <div class="top-actions">
      {#if app.draftDirty}<small role="status">{app.t('Cambios pendientes de aplicar', 'Unapplied changes')}</small>{/if}
      <button type="button" class="btn primary" onclick={applyDraft}><Icon name="check" />{app.t('Aplicar cambios', 'Apply changes')}</button>
    </div>
  {/snippet}
</Heading>
<Note>{app.t('Los precios y cupos dependen de cada proveedor. El motor local no necesita estas claves.', 'Prices and quotas depend on each provider. The local engine does not need these keys.')}</Note>
<ProviderRows />
