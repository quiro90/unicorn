<script lang="ts">
  // Operación del administrador (aplicar, reaplicar, revisar modelos) en un diálogo con su
  // registro; se cierra cuando terminó.
  import { app } from '../lib/app.svelte'
  import Modal from './Modal.svelte'
  import OperationLog from './OperationLog.svelte'
  const op = $derived(app.op)
  function close() {
    if (!op?.running) app.op = null
  }
</script>

{#if op}
  <Modal title={op.title} wide onclose={close}>
    <OperationLog />
    {#snippet actions()}
      <button type="button" class="btn primary" disabled={op.running} onclick={close}>{op.running ? app.t('Trabajando…', 'Working…') : app.t('Cerrar', 'Close')}</button>
    {/snippet}
  </Modal>
{/if}
