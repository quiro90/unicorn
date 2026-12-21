<script lang="ts">
  // Abre el Manager instalado al terminar de instalar o actualizar; si no se pudo, reintenta.
  import { app } from '../lib/app.svelte'
  import Icon from './Icon.svelte'
</script>

<button type="button" class="btn primary" disabled={app.opening} onclick={() => app.openInstalled()}>
  {app.openError ? app.t('Volver a abrir el administrador', 'Retry opening the manager') : app.t('Abrir administrador', 'Open manager')}<Icon name="arrow" />
</button>
