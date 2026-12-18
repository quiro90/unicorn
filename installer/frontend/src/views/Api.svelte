<script lang="ts">
  import { app } from '../lib/app.svelte'
  import Heading from './Heading.svelte'
  import ProviderRows from '../components/ProviderRows.svelte'
  import WebSearchLogs from '../components/WebSearchLogs.svelte'
  import Note from '../components/Note.svelte'
  import ApplyBar from '../components/ApplyBar.svelte'
  import OperationInline from '../components/OperationInline.svelte'
</script>

<Heading eyebrow={app.t('Conexiones', 'Connections')} title={app.t('Búsquedas Web', 'Web search')}
  text={app.t('Gestioná los proveedores web sin exponer tus credenciales: las claves viven solo en el almacén seguro del sistema.', 'Manage web providers without exposing your credentials: keys live only in the system secure store.')}>
  {#snippet action()}<ApplyBar section="api" />{/snippet}
</Heading>
<OperationInline place="api" />
{#if app.state?.keysError}
  <Note error>{app.state.keysError}. {app.t('Las claves guardadas no se tocan: reintentá cuando responda.', 'Saved keys are left alone: retry when it responds.')}
    <button type="button" class="mutedlink" onclick={() => app.load(true)}>{app.t('Reintentar', 'Retry')}</button></Note>
{/if}
<Note>{app.t('Los precios y cupos dependen de cada proveedor. El motor local no necesita estas claves.', 'Prices and quotas depend on each provider. The local engine does not need these keys.')}</Note>
<ProviderRows />
<WebSearchLogs />
