<script lang="ts">
  // Enlace a Avanzado › Memoria, donde se ajustan los topes e intervalos de las memorias.
  import { app } from '../lib/app.svelte'
</script>

<button type="button" class="link" onclick={() => app.requestPage('advanced', 'memory')}>{app.t('Ajustar en Avanzado', 'Adjust in Advanced')}</button>
